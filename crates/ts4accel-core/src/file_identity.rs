use anyhow::{Context, Result};
use blake3::Hasher;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// Returns a strong change token. On NTFS this is based on volume/file identity
/// plus the file's current USN, avoiding payload reads on unchanged packages.
/// On filesystems where a reliable USN cannot be queried, it falls back to a
/// complete BLAKE3 content hash rather than trusting size and timestamps alone.
// Retain the standalone entry point for callers without an observed size.
#[allow(dead_code)]
pub fn strong_change_token(path: &Path, force_content_hash: bool) -> Result<String> {
    if !force_content_hash {
        #[cfg(windows)]
        if let Some(token) = windows_usn_token(path)? {
            return Ok(token);
        }
    }
    content_hash_token(path)
}

/// An observed size is only a scratch-buffer hint, never a read limit.
pub fn strong_change_token_with_hint(
    path: &Path,
    force_content_hash: bool,
    length_hint: u64,
) -> Result<String> {
    if !force_content_hash {
        #[cfg(windows)]
        if let Some(token) = windows_usn_token(path)? {
            return Ok(token);
        }
    }
    content_hash_token_with_hint(path, Some(length_hint))
}

#[allow(dead_code)]
pub fn content_hash_token(path: &Path) -> Result<String> {
    content_hash_token_with_hint(path, None)
}

fn content_hash_token_with_hint(path: &Path, length_hint: Option<u64>) -> Result<String> {
    let file = File::open(path)
        .with_context(|| format!("open package for content identity: {}", path.display()))?;
    let length_hint = match length_hint {
        Some(length) => length,
        None => file
            .metadata()
            .with_context(|| format!("inspect package for content identity: {}", path.display()))?
            .len(),
    };
    hash_reader(file, length_hint)
        .with_context(|| format!("hash package content: {}", path.display()))
}

fn hash_reader(reader: impl Read, length_hint: u64) -> Result<String> {
    // This hint selects an implementation, never a read limit. A formerly
    // small file that grows is still read completely through actual EOF.
    if length_hint <= 4096 {
        hash_stream(reader, 4096)
    } else {
        // Preserve the original large-file buffering until representative
        // native measurements justify changing this path.
        hash_stream(BufReader::with_capacity(1024 * 1024, reader), 1024 * 1024)
    }
}

fn hash_stream(mut reader: impl Read, capacity: usize) -> Result<String> {
    let mut hasher = Hasher::new();
    let mut buffer = vec![0u8; capacity];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("blake3:{}", hasher.finalize().to_hex()))
}

#[cfg(any(windows, test))]
fn format_windows_usn_token(volume_serial: u64, file_id: &[u8; 16], usn: i64) -> String {
    fn append_hex(output: &mut String, bytes: &[u8]) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in bytes {
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }

    // Fixed layout: prefix, 16 hex volume digits, ':', 32 file-ID digits,
    // ':', and 16 USN digits. Preserve the original signed-to-u64 cast.
    let mut token = String::with_capacity(75);
    token.push_str("ntfs-usn:");
    append_hex(&mut token, &volume_serial.to_be_bytes());
    token.push(':');
    append_hex(&mut token, file_id);
    token.push(':');
    append_hex(&mut token, &(usn as u64).to_be_bytes());
    token
}

#[cfg(windows)]
fn windows_usn_token(path: &Path) -> Result<Option<String>> {
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem::{
        FileIdInfo, GetFileInformationByHandleEx, FILE_ID_INFO,
    };
    use windows_sys::Win32::System::Ioctl::{FSCTL_READ_FILE_USN_DATA, READ_FILE_USN_DATA};
    use windows_sys::Win32::System::IO::DeviceIoControl;

    let file = File::open(path)
        .with_context(|| format!("open package for NTFS identity: {}", path.display()))?;
    let handle = file.as_raw_handle() as HANDLE;

    let mut id: FILE_ID_INFO = unsafe { zeroed() };
    let id_ok = unsafe {
        GetFileInformationByHandleEx(
            handle,
            FileIdInfo,
            &mut id as *mut FILE_ID_INFO as *mut _,
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if id_ok == 0 {
        return Ok(None);
    }

    let request = READ_FILE_USN_DATA {
        MinMajorVersion: 2,
        MaxMajorVersion: 3,
    };
    let mut output = [0u8; 512];
    let mut returned = 0u32;
    let usn_ok = unsafe {
        DeviceIoControl(
            handle,
            FSCTL_READ_FILE_USN_DATA,
            &request as *const READ_FILE_USN_DATA as *const _,
            size_of::<READ_FILE_USN_DATA>() as u32,
            output.as_mut_ptr() as *mut _,
            output.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if usn_ok == 0 || returned < 32 {
        return Ok(None);
    }

    let major = u16::from_le_bytes([output[4], output[5]]);
    let usn_offset = match major {
        2 => 24usize,
        3 => 40usize,
        _ => return Ok(None),
    };
    if (returned as usize) < usn_offset + 8 {
        return Ok(None);
    }
    let usn = i64::from_le_bytes(output[usn_offset..usn_offset + 8].try_into().unwrap());
    Ok(Some(format_windows_usn_token(
        id.VolumeSerialNumber,
        &id.FileId.Identifier,
        usn,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    // The oracle intentionally retains the original formatting expression.
    #[allow(clippy::format_collect)]
    fn legacy_windows_usn_token(volume_serial: u64, file_id: &[u8; 16], usn: i64) -> String {
        let file_id = file_id
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        format!(
            "ntfs-usn:{volume_serial:016x}:{file_id}:{:016x}",
            usn as u64
        )
    }

    #[test]
    fn ntfs_token_layout_zero_padding_and_ascii_are_exact() {
        let token = format_windows_usn_token(0, &[0; 16], 0);
        assert_eq!(
            token,
            "ntfs-usn:0000000000000000:00000000000000000000000000000000:0000000000000000"
        );
        assert_eq!(token.len(), 75);
        assert!(token.is_ascii());
    }

    #[test]
    fn ntfs_token_all_file_id_bytes_match_legacy_format() {
        for byte in u8::MIN..=u8::MAX {
            let file_id = [byte; 16];
            let token = format_windows_usn_token(0x0123_4567_89ab_cdef, &file_id, -42);
            assert_eq!(
                token,
                legacy_windows_usn_token(0x0123_4567_89ab_cdef, &file_id, -42),
                "byte {byte}"
            );
            assert_eq!(token.len(), 75);
        }
    }

    #[test]
    fn ntfs_token_volume_and_signed_usn_edges_match_legacy_format() {
        let file_id = [0, 1, 15, 16, 127, 128, 254, 255, 2, 3, 4, 5, 6, 7, 8, 9];
        for volume in [0, 1, 15, 16, u32::MAX as u64, 1 << 63, u64::MAX] {
            for usn in [i64::MIN, -16, -1, 0, 1, 15, 16, i64::MAX] {
                assert_eq!(
                    format_windows_usn_token(volume, &file_id, usn),
                    legacy_windows_usn_token(volume, &file_id, usn),
                    "volume {volume}, USN {usn}"
                );
            }
        }
    }

    #[test]
    fn ntfs_token_preserves_file_id_byte_order() {
        let file_id = std::array::from_fn(|index| index as u8);
        assert_eq!(
            format_windows_usn_token(u64::MAX, &file_id, -1),
            "ntfs-usn:ffffffffffffffff:000102030405060708090a0b0c0d0e0f:ffffffffffffffff"
        );
    }

    #[test]
    fn hash_tokens_match_exact_bytes_across_buffer_boundaries() -> Result<()> {
        let temp = tempdir()?;
        let path = temp.path().join("sized.package");
        for length in [
            0usize,
            1,
            26,
            4095,
            4096,
            4097,
            1024 * 1024 - 1,
            1024 * 1024,
            1024 * 1024 + 1,
            3 * 1024 * 1024 + 17,
        ] {
            let bytes = (0..length)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>();
            fs::write(&path, &bytes)?;
            assert_eq!(
                strong_change_token(&path, true)?,
                content_hash_token(&path)?
            );
            for hint in [0, length as u64, u64::MAX] {
                assert_eq!(
                    strong_change_token_with_hint(&path, true, hint)?,
                    format!("blake3:{}", blake3::hash(&bytes).to_hex())
                );
            }
            assert_eq!(
                content_hash_token(&path)?,
                format!("blake3:{}", blake3::hash(&bytes).to_hex()),
                "length {length}"
            );
        }
        Ok(())
    }

    #[test]
    fn metadata_hint_never_caps_or_pads_the_hashed_stream() -> Result<()> {
        let bytes = vec![0x5a; 2 * 1024 * 1024 + 17];
        let expected = format!("blake3:{}", blake3::hash(&bytes).to_hex());
        // Small/zero hints model growth after metadata; excessive hints model
        // truncation. Neither may change the complete bytes read until EOF.
        for hint in [0, 1, 4096, bytes.len() as u64, u64::MAX] {
            assert_eq!(hash_reader(std::io::Cursor::new(&bytes), hint)?, expected);
        }
        assert_eq!(
            hash_reader(std::io::Cursor::new([]), u64::MAX)?,
            format!("blake3:{}", blake3::hash(&[]).to_hex())
        );
        Ok(())
    }

    #[test]
    fn short_reads_are_fully_hashed_and_io_failures_never_return_partial_tokens() -> Result<()> {
        struct ShortReads<'a>(&'a [u8]);
        impl Read for ShortReads<'_> {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let count = self.0.len().min(out.len()).min(3);
                out[..count].copy_from_slice(&self.0[..count]);
                self.0 = &self.0[count..];
                Ok(count)
            }
        }
        let bytes = b"every short chunk must contribute to the same complete token";
        assert_eq!(
            hash_reader(ShortReads(bytes), 0)?,
            format!("blake3:{}", blake3::hash(bytes).to_hex())
        );
        struct FailingReader(bool);
        impl Read for FailingReader {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                if self.0 {
                    return Err(std::io::Error::other("injected read failure"));
                }
                self.0 = true;
                out[0] = 42;
                Ok(1)
            }
        }
        assert!(hash_reader(FailingReader(false), 0).is_err());
        Ok(())
    }

    #[test]
    fn content_identity_changes_when_bytes_change_even_if_size_is_equal() -> Result<()> {
        let temp = tempdir()?;
        let path = temp.path().join("same-size.package");
        fs::write(&path, b"aaaa")?;
        let first = content_hash_token(&path)?;
        fs::write(&path, b"bbbb")?;
        let second = content_hash_token(&path)?;
        assert_ne!(first, second);
        Ok(())
    }
}
