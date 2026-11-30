//! Read-only, bounded inspection of declared PE tables, never a hook qualification.
//! Format reference: https://learn.microsoft.com/en-us/windows/win32/debug/pe-format

use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Clone, Copy, Default)]
struct Directory {
    rva: u32,
    size: u32,
}

struct Section {
    va: u64,
    mapped_size: u64,
    raw: u64,
    raw_size: u64,
}

struct Image<R> {
    reader: R,
    len: u64,
    headers: u64,
    image_size: u64,
    image_base: u64,
    sections: Vec<Section>,
    directories: Vec<Directory>,
    metadata: Value,
}

fn extent(start: u64, size: u64, limit: u64) -> Result<u64> {
    let end = start.checked_add(size).context("PE range overflow")?;
    ensure!(end <= limit, "PE range exceeds its declared backing bytes");
    Ok(end)
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

impl<R: Read + Seek> Image<R> {
    fn read<const N: usize>(&mut self, offset: u64) -> Result<[u8; N]> {
        extent(offset, N as u64, self.len)?;
        self.reader.seek(SeekFrom::Start(offset))?;
        let mut bytes = [0; N];
        self.reader.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn new(reader: R, len: u64) -> Result<Self> {
        let mut image = Self {
            reader,
            len,
            headers: 0,
            image_size: 0,
            image_base: 0,
            sections: Vec::new(),
            directories: Vec::new(),
            metadata: Value::Null,
        };
        let dos = image.read::<64>(0).context("read DOS header")?;
        ensure!(&dos[..2] == b"MZ", "not a DOS/PE image");
        let pe = u64::from(u32_at(&dos, 0x3c));
        ensure!(pe >= 64, "PE signature overlaps the DOS header");
        let coff = image.read::<24>(pe).context("read PE/COFF header")?;
        ensure!(&coff[..4] == b"PE\0\0", "invalid PE signature");
        ensure!(
            u16_at(&coff, 4) == 0x8664,
            "only AMD64 PE images are supported"
        );
        let section_count = u16_at(&coff, 6);
        // Microsoft's Windows image loader limit, not a truncation of results.
        ensure!(
            (1..=96).contains(&section_count),
            "invalid PE section count"
        );
        let optional_size = u64::from(u16_at(&coff, 20));
        ensure!(optional_size >= 112, "truncated PE32+ optional header");
        let optional_start = extent(pe, 24, len)?;
        let section_start = extent(optional_start, optional_size, len)?;
        let section_end = extent(section_start, u64::from(section_count) * 40, len)?;
        let optional = image.read::<112>(optional_start)?;
        ensure!(
            u16_at(&optional, 0) == 0x20b,
            "expected a PE32+ optional header"
        );
        image.headers = u64::from(u32_at(&optional, 60));
        image.image_size = u64::from(u32_at(&optional, 56));
        image.image_base = u64::from_le_bytes(
            optional[24..32]
                .try_into()
                .expect("fixed optional-header slice"),
        );
        ensure!(
            image.headers >= section_end && image.headers <= len,
            "invalid PE SizeOfHeaders"
        );
        ensure!(image.image_size >= image.headers, "invalid PE SizeOfImage");
        let directory_count = u64::from(u32_at(&optional, 108));
        ensure!(
            directory_count <= (optional_size - 112) / 8,
            "data directories exceed the optional header"
        );
        for index in 0..directory_count {
            let entry = image.read::<8>(optional_start + 112 + index * 8)?;
            image.directories.push(Directory {
                rva: u32_at(&entry, 0),
                size: u32_at(&entry, 4),
            });
        }
        for index in 0..u64::from(section_count) {
            let entry = image.read::<40>(section_start + index * 40)?;
            let section = Section {
                va: u64::from(u32_at(&entry, 12)),
                mapped_size: u64::from(u32_at(&entry, 8).max(u32_at(&entry, 16))),
                raw: u64::from(u32_at(&entry, 20)),
                raw_size: u64::from(u32_at(&entry, 16)),
            };
            extent(section.va, section.mapped_size, image.image_size)?;
            if section.mapped_size > 0 {
                ensure!(
                    section.va >= image.headers,
                    "section overlaps virtual headers"
                );
            }
            if section.raw_size > 0 {
                ensure!(
                    section.raw >= image.headers,
                    "section overlaps file headers"
                );
                extent(section.raw, section.raw_size, len)?;
            }
            for other in &image.sections {
                let overlaps =
                    |a: u64, n: u64, b: u64, m: u64| n > 0 && m > 0 && a < b + m && b < a + n;
                ensure!(
                    !overlaps(section.va, section.mapped_size, other.va, other.mapped_size)
                        && !overlaps(section.raw, section.raw_size, other.raw, other.raw_size),
                    "ambiguous overlapping PE sections"
                );
            }
            image.sections.push(section);
        }
        let characteristics = u16_at(&coff, 22);
        image.metadata = json!({
            "machine": "AMD64",
            "machine_code": "0x8664",
            "format": "PE32+",
            "section_count": section_count,
            "size_of_image": image.image_size,
            "size_of_headers": image.headers,
            "coff_timestamp_raw": u32_at(&coff, 8),
            "coff_characteristics": format!("0x{characteristics:04x}"),
            "is_dll": characteristics & 0x2000 != 0,
            "subsystem": u16_at(&optional, 68),
            "dll_characteristics": format!("0x{:04x}", u16_at(&optional, 70)),
            "linker_version": [optional[2], optional[3]],
            "image_version": [u16_at(&optional, 44), u16_at(&optional, 46)],
            "declared_data_directory_count": directory_count
        });
        Ok(image)
    }

    // Return only file-backed bytes. Virtual zero-fill must never become file data.
    fn backing(&self, rva: u32) -> Result<(u64, u64)> {
        let rva = u64::from(rva);
        if rva < self.headers {
            return Ok((rva, self.headers - rva));
        }
        for section in &self.sections {
            if rva >= section.va && rva - section.va < section.raw_size {
                let delta = rva - section.va;
                return Ok((section.raw + delta, section.raw_size - delta));
            }
        }
        bail!("PE RVA has no file-backed section")
    }

    fn span(&self, rva: u32, size: u64) -> Result<u64> {
        ensure!(rva != 0 || size == 0, "missing PE table RVA");
        let (offset, available) = self.backing(rva)?;
        ensure!(size <= available, "PE table crosses its backing range");
        extent(offset, size, self.len)?;
        Ok(offset)
    }

    fn directory(&self, index: usize) -> Result<Option<Directory>> {
        let entry = self.directories.get(index).copied().unwrap_or_default();
        if entry.rva == 0 && entry.size == 0 {
            return Ok(None);
        }
        ensure!(
            entry.rva != 0 && entry.size != 0,
            "inconsistent PE data directory"
        );
        self.span(entry.rva, u64::from(entry.size))?;
        Ok(Some(entry))
    }

    fn name(&mut self, rva: u32, max_bytes: Option<u64>) -> Result<String> {
        ensure!(rva != 0, "missing PE name RVA");
        let (mut offset, available) = self.backing(rva)?;
        let mut remaining = max_bytes.map_or(available, |bound| available.min(bound));
        let mut name = String::new();
        let mut buffer = [0; 256];
        while remaining > 0 {
            let count = remaining.min(buffer.len() as u64) as usize;
            extent(offset, count as u64, self.len)?;
            self.reader.seek(SeekFrom::Start(offset))?;
            self.reader.read_exact(&mut buffer[..count])?;
            let end = buffer[..count].iter().position(|byte| *byte == 0);
            let fragment = &buffer[..end.unwrap_or(count)];
            ensure!(fragment.is_ascii(), "PE public name is not ASCII");
            name.try_reserve(fragment.len())
                .context("allocate PE name")?;
            name.push_str(std::str::from_utf8(fragment)?);
            if end.is_some() {
                ensure!(!name.is_empty(), "empty PE public name");
                return Ok(name);
            }
            offset += count as u64;
            remaining -= count as u64;
        }
        bail!("unterminated PE name in its backing range")
    }

    fn thunks(&mut self, rva: u32) -> Result<Vec<Value>> {
        let start = self.span(rva, 8)?;
        let (_, available) = self.backing(rva)?;
        let mut symbols = Vec::new();
        for index in 0..available / 8 {
            let value = u64::from_le_bytes(self.read::<8>(start + index * 8)?);
            if value == 0 {
                return Ok(symbols);
            }
            let symbol = if value & (1 << 63) != 0 {
                ensure!(
                    value & 0x7fff_ffff_ffff_0000 == 0,
                    "invalid import ordinal bits"
                );
                json!({"ordinal": value & 0xffff})
            } else {
                ensure!(value <= 0x7fff_ffff, "invalid import hint/name RVA bits");
                let name_rva = value as u32;
                let offset = self.span(name_rva, 3)?;
                let hint = u16::from_le_bytes(self.read::<2>(offset)?);
                json!({"name": self.name(name_rva + 2, None)?, "hint": hint})
            };
            symbols.try_reserve(1).context("allocate PE import list")?;
            symbols.push(symbol);
        }
        bail!("unterminated PE import lookup table")
    }

    fn imports(&mut self, delayed: bool) -> Result<(Vec<Value>, bool)> {
        let Some(directory) = self.directory(if delayed { 13 } else { 1 })? else {
            return Ok((Vec::new(), true));
        };
        let stride = if delayed { 32 } else { 20 };
        let start = self.span(directory.rva, u64::from(directory.size))?;
        let mut imports = Vec::new();
        let mut complete = true;
        for index in 0..u64::from(directory.size) / stride {
            let offset = start + index * stride;
            let (dll_rva, lookup, unavailable) = if delayed {
                let entry = self.read::<32>(offset)?;
                if entry.iter().all(|byte| *byte == 0) {
                    return Ok((imports, complete));
                }
                let attributes = u32_at(&entry, 0);
                ensure!(attributes & !1 == 0, "unsupported delay-import attributes");
                let to_rva = |value: u32| -> Result<u32> {
                    if attributes & 1 != 0 || value == 0 {
                        return Ok(value);
                    }
                    let relative = u64::from(value)
                        .checked_sub(self.image_base)
                        .context("delay-import VA precedes image base")?;
                    u32::try_from(relative).context("delay-import VA exceeds RVA range")
                };
                let lookup = to_rva(u32_at(&entry, 16))?;
                (to_rva(u32_at(&entry, 4))?, lookup, lookup == 0)
            } else {
                let entry = self.read::<20>(offset)?;
                if entry.iter().all(|byte| *byte == 0) {
                    return Ok((imports, complete));
                }
                let original = u32_at(&entry, 0);
                let bound_without_lookup = original == 0 && u32_at(&entry, 4) != 0;
                (
                    u32_at(&entry, 12),
                    if original != 0 {
                        original
                    } else {
                        u32_at(&entry, 16)
                    },
                    bound_without_lookup,
                )
            };
            let dll = self.name(dll_rva, None)?;
            let symbols = if unavailable {
                complete = false;
                Value::Null
            } else {
                json!(self
                    .thunks(lookup)
                    .with_context(|| format!("read imports for {dll}"))?)
            };
            imports.try_reserve(1).context("allocate PE DLL list")?;
            imports.push(json!({
                "dll": dll,
                "symbols": symbols,
                "symbols_available": !unavailable,
                "limitation": if unavailable {
                    Some("Original name table absent; bound/delay IAT addresses do not establish symbol names")
                } else { None }
            }));
        }
        bail!("unterminated PE import descriptor table")
    }

    fn exports(&mut self) -> Result<Value> {
        let Some(directory) = self.directory(0)? else {
            return Ok(json!({"names": [], "ordinal_only": [], "address_table_entries": 0}));
        };
        ensure!(directory.size >= 40, "truncated PE export directory");
        let offset = self.span(directory.rva, 40)?;
        let entry = self.read::<40>(offset)?;
        let base = u32_at(&entry, 16);
        let functions = u32_at(&entry, 20);
        let name_count = u32_at(&entry, 24);
        let function_table = self.span(u32_at(&entry, 28), u64::from(functions) * 4)?;
        let name_table = self.span(u32_at(&entry, 32), u64::from(name_count) * 4)?;
        let ordinal_table = self.span(u32_at(&entry, 36), u64::from(name_count) * 2)?;
        let export_end = u64::from(directory.rva) + u64::from(directory.size);
        let mut names = Vec::new();
        let mut named = BTreeSet::new();
        for index in 0..u64::from(name_count) {
            let name_rva = u32::from_le_bytes(self.read::<4>(name_table + index * 4)?);
            let ordinal_index = u16::from_le_bytes(self.read::<2>(ordinal_table + index * 2)?);
            ensure!(
                u32::from(ordinal_index) < functions,
                "export ordinal exceeds address table"
            );
            let ordinal = base
                .checked_add(u32::from(ordinal_index))
                .context("export ordinal overflow")?;
            let address =
                u32::from_le_bytes(self.read::<4>(function_table + u64::from(ordinal_index) * 4)?);
            ensure!(address != 0, "named export points to an empty address slot");
            let forwarded_to = self.forwarder(address, directory, export_end)?;
            names.try_reserve(1).context("allocate PE export names")?;
            names.push(json!({
                "name": self.name(name_rva, None)?,
                "ordinal": ordinal,
                "forwarded_to": forwarded_to
            }));
            named.insert(u32::from(ordinal_index));
        }
        let mut ordinal_only = Vec::new();
        for index in 0..functions {
            let address =
                u32::from_le_bytes(self.read::<4>(function_table + u64::from(index) * 4)?);
            if address != 0 && !named.contains(&index) {
                let forwarded_to = self.forwarder(address, directory, export_end)?;
                ordinal_only
                    .try_reserve(1)
                    .context("allocate PE export ordinals")?;
                ordinal_only.push(json!({
                    "ordinal": base.checked_add(index).context("export ordinal overflow")?,
                    "forwarded_to": forwarded_to
                }));
            }
        }
        Ok(json!({
            "names": names,
            "ordinal_only": ordinal_only,
            "address_table_entries": functions,
            "ordinal_base": base
        }))
    }

    fn forwarder(
        &mut self,
        address: u32,
        directory: Directory,
        end: u64,
    ) -> Result<Option<String>> {
        if address >= directory.rva && u64::from(address) < end {
            return Ok(Some(self.name(address, Some(end - u64::from(address)))?));
        }
        ensure!(
            u64::from(address) < self.image_size,
            "export target exceeds image"
        );
        Ok(None)
    }

    fn report(&mut self) -> Result<Value> {
        let (imports, imports_complete) = self.imports(false)?;
        let (delay_imports, delay_complete) = self.imports(true)?;
        let exports = self.exports()?;
        Ok(json!({
            "pe": self.metadata,
            "imports": imports,
            "delay_imports": delay_imports,
            "exports": exports,
            "complete_declared_import_symbols": imports_complete && delay_complete
        }))
    }
}

fn inspect(path: &Path) -> Result<Value> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        // Deny concurrent write/delete handles while this read-only snapshot is inspected.
        options.share_mode(FILE_SHARE_READ);
    }
    let mut file: File = options
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let before = file.metadata()?;
    ensure!(before.is_file(), "PE input is not a regular file");
    let mut digest = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut hashed = 0u64;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hashed = hashed
            .checked_add(count as u64)
            .context("file length overflow")?;
        ensure!(hashed <= before.len(), "PE input grew while hashing");
        digest.update(&buffer[..count]);
    }
    ensure!(hashed == before.len(), "PE input shrank while hashing");
    let mut image = Image::new(file, before.len())?;
    let mut report = image.report()?;
    let after = image.reader.metadata()?;
    ensure!(
        before.len() == after.len() && before.modified().ok() == after.modified().ok(),
        "PE input changed during inspection; retry on a stable game installation"
    );
    report["file_name"] = json!(path
        .file_name()
        .context("missing PE filename")?
        .to_string_lossy());
    report["size_bytes"] = json!(before.len());
    report["sha256"] = json!(format!("{:x}", digest.finalize()));
    Ok(report)
}

/// Inspect the selected game and its exact standard/FPB companion without loading either.
/// Returns an error for missing, malformed or unsupported input and observed file changes.
/// Public names and identities are reported; executable bytes and private hook offsets are not.
pub fn run(game: &Path) -> Result<Value> {
    let name = game
        .file_name()
        .and_then(|name| name.to_str())
        .context("invalid executable filename")?;
    let companion = if name.eq_ignore_ascii_case("TS4_x64.exe") {
        "Simulation_x64.dll"
    } else if name.eq_ignore_ascii_case("TS4_x64_fpb.exe") {
        "Simulation_x64_fpb.dll"
    } else {
        bail!("select TS4_x64.exe or TS4_x64_fpb.exe");
    };
    let simulation = game
        .parent()
        .context("game executable has no parent directory")?
        .join(companion);
    Ok(json!({
        "schema": "ts4accel.static-pe-report.v1",
        "analysis_kind": "read_only_declared_pe_tables",
        "game_qualified": false,
        "hook_qualification": "not_assessed",
        "limitations": [
            "Declared imports are not a runtime API trace; dynamically resolved or unpacked imports are not observed.",
            "Public export names do not establish private function signatures, hook offsets or replacement compatibility.",
            "File identities are individual observations, not an atomic installation snapshot; inspect a stable installation or copy. Non-Windows change checks compare length and modification time.",
            "A successful static report does not prove loading speed, mod parity, native Windows launch or game stability."
        ],
        "executable": inspect(game).context("inspect selected game executable")?,
        "simulation": inspect(&simulation).context("inspect matching Simulation DLL")?
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn put16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put64(bytes: &mut [u8], offset: usize, value: u64) {
        bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }
    fn text(bytes: &mut [u8], offset: usize, value: &[u8]) {
        bytes[offset..offset + value.len()].copy_from_slice(value);
    }
    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 0xa00];
        text(&mut bytes, 0, b"MZ");
        put32(&mut bytes, 0x3c, 0x80);
        text(&mut bytes, 0x80, b"PE\0\0");
        put16(&mut bytes, 0x84, 0x8664);
        put16(&mut bytes, 0x86, 1);
        put16(&mut bytes, 0x94, 240);
        put16(&mut bytes, 0x96, 0x2022);
        put16(&mut bytes, 0x98, 0x20b);
        put64(&mut bytes, 0xb0, 0x1_4000_0000);
        put32(&mut bytes, 0xd0, 0x2000);
        put32(&mut bytes, 0xd4, 0x200);
        put32(&mut bytes, 0x104, 16);
        // Export and regular import directories.
        put32(&mut bytes, 0x108, 0x1100);
        put32(&mut bytes, 0x10c, 0x200);
        put32(&mut bytes, 0x110, 0x1000);
        put32(&mut bytes, 0x114, 40);
        // A single file-backed section.
        put32(&mut bytes, 0x190, 0x800);
        put32(&mut bytes, 0x194, 0x1000);
        put32(&mut bytes, 0x198, 0x800);
        put32(&mut bytes, 0x19c, 0x200);
        // One named and one ordinal import.
        put32(&mut bytes, 0x200, 0x1050);
        put32(&mut bytes, 0x20c, 0x1080);
        put32(&mut bytes, 0x210, 0x1050);
        put64(&mut bytes, 0x250, 0x1090);
        put64(&mut bytes, 0x258, (1 << 63) | 101);
        text(&mut bytes, 0x280, b"KERNEL32.dll\0");
        put16(&mut bytes, 0x290, 7);
        text(&mut bytes, 0x292, b"CreateFileW\0");
        // Two named exports, one forwarded, plus an empty address slot.
        put32(&mut bytes, 0x310, 100);
        put32(&mut bytes, 0x314, 3);
        put32(&mut bytes, 0x318, 2);
        put32(&mut bytes, 0x31c, 0x1160);
        put32(&mut bytes, 0x320, 0x1170);
        put32(&mut bytes, 0x324, 0x1178);
        put32(&mut bytes, 0x360, 0x1500);
        put32(&mut bytes, 0x364, 0x1180);
        put32(&mut bytes, 0x370, 0x11a0);
        put32(&mut bytes, 0x374, 0x11b0);
        put16(&mut bytes, 0x378, 1);
        put16(&mut bytes, 0x37a, 0);
        text(&mut bytes, 0x380, b"KERNEL32.Sleep\0");
        text(&mut bytes, 0x3a0, b"Forwarded\0");
        text(&mut bytes, 0x3b0, b"PyInit_test\0");
        bytes
    }
    fn parse(bytes: Vec<u8>) -> Result<Value> {
        Image::new(Cursor::new(&bytes), bytes.len() as u64)?.report()
    }

    #[test]
    fn complete_declared_names_ordinals_and_forwarders() -> Result<()> {
        let report = parse(fixture())?;
        assert_eq!(report["imports"][0]["dll"], "KERNEL32.dll");
        assert_eq!(report["imports"][0]["symbols"][0]["name"], "CreateFileW");
        assert_eq!(report["imports"][0]["symbols"][1]["ordinal"], 101);
        assert_eq!(
            report["exports"]["names"][0]["forwarded_to"],
            "KERNEL32.Sleep"
        );
        assert_eq!(report["exports"]["names"][1]["name"], "PyInit_test");
        assert_eq!(report["exports"]["names"][1]["ordinal"], 100);
        assert_eq!(report["exports"]["address_table_entries"], 3);
        assert_eq!(report["complete_declared_import_symbols"], true);
        Ok(())
    }

    #[test]
    fn every_truncated_prefix_fails_without_panicking() {
        let bytes = fixture();
        for end in 0..bytes.len() {
            assert!(
                parse(bytes[..end].to_vec()).is_err(),
                "accepted prefix {end}"
            );
        }
    }

    #[test]
    fn rejects_malformed_ranges_and_unterminated_tables() {
        let mutations: &[(usize, u32)] = &[
            (0x3c, u32::MAX),  // PE header outside file.
            (0x104, 17),       // Directory count exceeds optional header.
            (0x198, 0x1000),   // Raw section exceeds file.
            (0x114, 20),       // No null import descriptor in declared directory.
            (0x200, 0x17f8),   // No null thunk before backing end (set below).
            (0x20c, 0x1900),   // DLL name in virtual-only/unbacked bytes.
            (0x314, u32::MAX), // Oversized export table before any allocation.
            (0x320, 0x17fc),   // Export name array crosses backing boundary.
        ];
        for (offset, value) in mutations {
            let mut bytes = fixture();
            put32(&mut bytes, *offset, *value);
            put64(&mut bytes, 0x9f8, (1 << 63) | 101);
            assert!(parse(bytes).is_err(), "accepted mutation {offset:#x}");
        }
    }

    #[test]
    fn rejects_bad_ordinals_and_names_without_lossy_conversion() {
        let mut bytes = fixture();
        put16(&mut bytes, 0x378, 3);
        assert!(parse(bytes).is_err());
        let mut bytes = fixture();
        bytes[0x292] = 0xff;
        assert!(parse(bytes).is_err());
        let mut bytes = fixture();
        put64(&mut bytes, 0x250, 0x17fa);
        text(&mut bytes, 0x9fc, b"XXXX");
        assert!(parse(bytes).is_err());
        let mut bytes = fixture();
        put64(&mut bytes, 0x258, (1 << 63) | (1 << 20) | 101);
        assert!(parse(bytes).is_err());
    }

    #[test]
    fn rejects_ambiguous_sections_and_unsupported_architecture() {
        let mut bytes = fixture();
        put16(&mut bytes, 0x86, 2);
        let section = bytes[0x188..0x1b0].to_vec();
        bytes[0x1b0..0x1d8].copy_from_slice(&section);
        assert!(parse(bytes).is_err());
        let mut bytes = fixture();
        put16(&mut bytes, 0x84, 0x14c);
        assert!(parse(bytes).is_err());
        let mut bytes = fixture();
        put16(&mut bytes, 0x98, 0x10b);
        assert!(parse(bytes).is_err());
    }

    #[test]
    fn bound_iat_without_name_table_is_explicitly_unresolved() -> Result<()> {
        let mut bytes = fixture();
        put32(&mut bytes, 0x200, 0);
        put32(&mut bytes, 0x204, 1);
        let report = parse(bytes)?;
        assert_eq!(report["imports"][0]["dll"], "KERNEL32.dll");
        assert_eq!(report["imports"][0]["symbols_available"], false);
        assert!(report["imports"][0]["symbols"].is_null());
        assert_eq!(report["complete_declared_import_symbols"], false);
        Ok(())
    }

    #[test]
    fn unbound_iat_fallback_and_ordinal_only_exports_remain_complete() -> Result<()> {
        let mut bytes = fixture();
        put32(&mut bytes, 0x200, 0);
        put32(&mut bytes, 0x368, 0x1600);
        let report = parse(bytes)?;
        assert_eq!(report["imports"][0]["symbols"][0]["name"], "CreateFileW");
        assert_eq!(report["complete_declared_import_symbols"], true);
        assert_eq!(report["exports"]["ordinal_only"][0]["ordinal"], 102);
        Ok(())
    }

    #[test]
    fn handles_delay_imports_and_rejects_unrepresentable_legacy_va() -> Result<()> {
        let mut bytes = fixture();
        put32(&mut bytes, 0x170, 0x1200);
        put32(&mut bytes, 0x174, 64);
        put32(&mut bytes, 0x400, 1);
        put32(&mut bytes, 0x404, 0x1260);
        put32(&mut bytes, 0x410, 0x1240);
        put64(&mut bytes, 0x440, (1 << 63) | 7);
        text(&mut bytes, 0x460, b"DELAY.dll\0");
        let report = parse(bytes.clone())?;
        assert_eq!(report["delay_imports"][0]["dll"], "DELAY.dll");
        assert_eq!(report["delay_imports"][0]["symbols"][0]["ordinal"], 7);
        put32(&mut bytes, 0x400, 0);
        assert!(parse(bytes).is_err());
        Ok(())
    }

    #[test]
    fn run_hashes_both_files_without_modification_or_qualification() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let exe = temp.path().join("TS4_x64.exe");
        let dll = temp.path().join("Simulation_x64.dll");
        let bytes = fixture();
        std::fs::write(&exe, &bytes)?;
        std::fs::write(&dll, &bytes)?;
        let report = run(&exe)?;
        assert_eq!(report["game_qualified"], false);
        assert_eq!(report["hook_qualification"], "not_assessed");
        assert_eq!(
            report["executable"]["sha256"],
            format!("{:x}", Sha256::digest(&bytes))
        );
        assert_eq!(report["simulation"]["size_bytes"], bytes.len());
        assert_eq!(std::fs::read(exe)?, bytes);
        assert_eq!(std::fs::read(dll)?, bytes);
        Ok(())
    }

    #[test]
    fn fpb_requires_its_exact_companion_and_declines_other_executables() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let exe = temp.path().join("TS4_x64_fpb.exe");
        let bytes = fixture();
        std::fs::write(&exe, &bytes)?;
        std::fs::write(temp.path().join("Simulation_x64.dll"), &bytes)?;
        assert!(run(&exe).is_err());
        let companion = temp.path().join("Simulation_x64_fpb.dll");
        std::fs::write(&companion, &bytes)?;
        let report = run(&exe)?;
        assert_eq!(report["simulation"]["file_name"], "Simulation_x64_fpb.dll");
        assert!(run(&temp.path().join("unrelated.exe")).is_err());
        Ok(())
    }
}
