//! Fail-closed, platform-independent contract for rebasing a system export.
use anyhow::{ensure, Context, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageIdentity {
    pub canonical_path: String,
    pub base: u64,
    pub size: u64,
    pub machine: u16,
    pub timestamp: u32,
}

pub fn next_region(address: u64, base: u64, size: u64) -> Result<u64> {
    let end = base
        .checked_add(size)
        .context("memory region range overflow")?;
    ensure!(
        base <= address && end > address,
        "memory region does not advance the scan"
    );
    Ok(end)
}

pub fn require_span(base: u64, size: u64, address: u64, length: u64) -> Result<()> {
    let end = base.checked_add(size).context("image range overflow")?;
    let span_end = address
        .checked_add(length)
        .context("export span overflow")?;
    ensure!(
        length != 0 && address >= base && span_end <= end,
        "export span exceeds image or executable region"
    );
    Ok(())
}

pub fn resolve_export(local: &ImageIdentity, remote: &ImageIdentity, address: u64) -> Result<u64> {
    ensure!(
        local.base != 0 && remote.base != 0 && local.size != 0,
        "module image is empty"
    );
    ensure!(
        local.machine == 0x8664 && remote.machine == 0x8664,
        "only matching native x64 module images are supported"
    );
    ensure!(
        !local.canonical_path.is_empty()
            && local
                .canonical_path
                .eq_ignore_ascii_case(&remote.canonical_path),
        "local and remote system module paths differ"
    );
    ensure!(
        local.size == remote.size && local.timestamp == remote.timestamp,
        "local and remote module image identity differs"
    );
    let local_end = local
        .base
        .checked_add(local.size)
        .context("local module range overflow")?;
    let remote_end = remote
        .base
        .checked_add(remote.size)
        .context("remote module range overflow")?;
    ensure!(
        address >= local.base && address < local_end,
        "export is outside local module image"
    );
    let offset = address
        .checked_sub(local.base)
        .context("export offset underflow")?;
    let relocated = remote
        .base
        .checked_add(offset)
        .context("remote export address overflow")?;
    ensure!(
        relocated < remote_end,
        "export is outside remote module image"
    );
    Ok(relocated)
}

pub fn parse_image_header(bytes: &[u8]) -> Result<(u16, u32, u32)> {
    let u16_at = |offset: usize| -> Result<u16> {
        let slice = bytes
            .get(offset..offset.checked_add(2).context("header overflow")?)
            .context("truncated PE header")?;
        Ok(u16::from_le_bytes(slice.try_into()?))
    };
    let u32_at = |offset: usize| -> Result<u32> {
        let slice = bytes
            .get(offset..offset.checked_add(4).context("header overflow")?)
            .context("truncated PE header")?;
        Ok(u32::from_le_bytes(slice.try_into()?))
    };
    ensure!(bytes.get(..2) == Some(b"MZ"), "missing DOS image signature");
    let pe = usize::try_from(u32_at(0x3c)?)?;
    let optional = pe.checked_add(24).context("PE header offset overflow")?;
    ensure!(u32_at(pe)? == 0x0000_4550, "missing PE image signature");
    let optional_size = usize::from(u16_at(pe + 20)?);
    ensure!(optional_size >= 64, "PE optional header is truncated");
    let optional_end = optional
        .checked_add(optional_size)
        .context("PE optional header range overflow")?;
    ensure!(
        bytes.get(optional..optional_end).is_some(),
        "declared PE optional header is truncated"
    );
    ensure!(u16_at(optional)? == 0x20b, "module is not a PE32+ image");
    Ok((u16_at(pe + 4)?, u32_at(pe + 8)?, u32_at(optional + 56)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_scan_progress_is_checked() -> Result<()> {
        assert_eq!(next_region(0x1234, 0x1000, 0x1000)?, 0x2000);
        for (address, base, size) in [(1, 0, 0), (2, 0, 1), (0, 1, 1), (u64::MAX, u64::MAX - 1, 2)]
        {
            assert!(next_region(address, base, size).is_err());
        }
        Ok(())
    }

    #[test]
    fn complete_export_span_must_remain_in_executable_image() -> Result<()> {
        require_span(0x1000, 0x100, 0x10f0, 16)?;
        assert!(require_span(0x1000, 0x100, 0x10f1, 16).is_err());
        assert!(require_span(0x1000, 0x100, 0xfff, 16).is_err());
        assert!(require_span(0, u64::MAX, u64::MAX - 1, 16).is_err());
        Ok(())
    }
    fn image(base: u64) -> ImageIdentity {
        ImageIdentity {
            canonical_path: r"C:\Windows\System32\KernelBase.dll".into(),
            base,
            size: 0x3000,
            machine: 0x8664,
            timestamp: 42,
        }
    }
    #[test]
    fn export_is_rebased_against_matching_remote_image() -> Result<()> {
        assert_eq!(
            resolve_export(&image(0x1000), &image(0x9000), 0x1234)?,
            0x9234
        );
        Ok(())
    }
    #[test]
    fn missing_or_mismatched_module_identity_is_rejected() {
        let local = image(0x1000);
        for changed in 0..4 {
            let mut remote = image(0x9000);
            match changed {
                0 => remote.canonical_path.push_str(".other"),
                1 => remote.size += 1,
                2 => remote.timestamp += 1,
                _ => remote.machine = 0x14c,
            }
            assert!(resolve_export(&local, &remote, 0x1234).is_err());
        }
    }
    #[test]
    fn export_bounds_and_overflows_are_rejected() {
        let local = image(0x1000);
        for address in [0, 0xfff, 0x4000, u64::MAX] {
            assert!(resolve_export(&local, &image(0x9000), address).is_err());
        }
        assert!(resolve_export(&local, &image(u64::MAX - 1), 0x1234).is_err());
        assert!(resolve_export(&image(u64::MAX - 1), &image(0x9000), u64::MAX).is_err());
        assert!(resolve_export(&local, &image(0), 0x1234).is_err());
    }
    #[test]
    fn image_header_parser_requires_complete_native_header() -> Result<()> {
        let mut bytes = vec![0; 512];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&64u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes[72..76].copy_from_slice(&42u32.to_le_bytes());
        bytes[84..86].copy_from_slice(&240u16.to_le_bytes());
        bytes[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        bytes[144..148].copy_from_slice(&0x3000u32.to_le_bytes());
        assert_eq!(parse_image_header(&bytes)?, (0x8664, 42, 0x3000));
        for length in [0, 2, 63, 100, 147, 256, 327] {
            assert!(parse_image_header(&bytes[..length]).is_err());
        }
        bytes[0x3c..0x40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_image_header(&bytes).is_err());
        Ok(())
    }
}
