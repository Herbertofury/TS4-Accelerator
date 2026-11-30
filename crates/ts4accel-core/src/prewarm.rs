use anyhow::{Context, Result};
use byteorder::{ByteOrder, LittleEndian};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::dbpf::{parse_header_for_index, validate_index_size_bounds, DBPF_HEADER_SIZE};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrewarmReport {
    pub package_count: usize,
    pub index_bytes_read: u64,
    pub mapped_prefetch_packages: usize,
    pub fallback_read_packages: usize,
    pub failed_packages: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy)]
struct WarmResult {
    bytes: u64,
    mapped_prefetch: bool,
}

/// Warms only each package's DBPF header and index. On Windows, the index range
/// is memory-mapped and submitted to `PrefetchVirtualMemory`; mapped pages are
/// touched once so the optimization cannot silently defer all I/O until TS4.
/// Any unsupported API, mapping failure, or unusual filesystem behavior falls
/// back to the portable bounded read path.
pub fn prewarm_package_indexes(mods_root: &Path) -> Result<PrewarmReport> {
    let package_paths = WalkDir::new(mods_root)
        .follow_links(false)
        .into_iter()
        .filter_map(|item| item.ok())
        .filter(|item| item.file_type().is_file())
        .map(|item| item.into_path())
        .filter(|path| {
            path.extension()
                .map(|extension| extension.eq_ignore_ascii_case("package"))
                .unwrap_or(false)
        })
        .collect::<Vec<_>>();

    let results = package_paths
        .par_iter()
        .map(|path| warm_one(path).map_err(|error| (path.clone(), error)))
        .collect::<Vec<_>>();

    let mut report = PrewarmReport {
        package_count: package_paths.len(),
        ..PrewarmReport::default()
    };
    for result in results {
        match result {
            Ok(result) => {
                report.index_bytes_read = report.index_bytes_read.saturating_add(result.bytes);
                if result.mapped_prefetch {
                    report.mapped_prefetch_packages += 1;
                } else {
                    report.fallback_read_packages += 1;
                }
            }
            Err((path, _error)) => report.failed_packages.push(path),
        }
    }
    Ok(report)
}

fn warm_one(path: &Path) -> Result<WarmResult> {
    let mut file = File::open(path)
        .with_context(|| format!("open package for read-only prewarm: {}", path.display()))?;
    let mut header = [0u8; DBPF_HEADER_SIZE];
    file.read_exact(&mut header)
        .with_context(|| format!("read DBPF header for prewarm: {}", path.display()))?;
    let file_size = file.metadata()?.len();
    let parsed_header = parse_header_for_index(path, &header, file_size)?;
    anyhow::ensure!(
        parsed_header.index_size >= 4,
        "{} DBPF index is truncated",
        path.display()
    );
    let index_offset = parsed_header.index_offset;
    let index_size = u64::from(parsed_header.index_size);

    file.seek(SeekFrom::Start(index_offset))?;
    let mut flags_bytes = [0u8; 4];
    file.read_exact(&mut flags_bytes)
        .with_context(|| format!("read DBPF index flags for prewarm: {}", path.display()))?;
    let index_flags = LittleEndian::read_u32(&flags_bytes);
    validate_index_size_bounds(path, &parsed_header, index_flags)?;

    #[cfg(windows)]
    if windows_mapped_prefetch(&file, index_offset, index_size).unwrap_or(false) {
        return Ok(WarmResult {
            bytes: DBPF_HEADER_SIZE as u64 + index_size,
            mapped_prefetch: true,
        });
    }

    file.seek(SeekFrom::Start(index_offset))?;
    let mut remaining = index_size;
    let mut buffer = vec![0u8; 1024 * 1024];
    while remaining > 0 {
        let amount = remaining.min(buffer.len() as u64) as usize;
        file.read_exact(&mut buffer[..amount])?;
        remaining -= amount as u64;
    }
    Ok(WarmResult {
        bytes: DBPF_HEADER_SIZE as u64 + index_size,
        mapped_prefetch: false,
    })
}

#[cfg(windows)]
fn windows_mapped_prefetch(file: &File, index_offset: u64, index_size: u64) -> Result<bool> {
    use std::ffi::{c_char, c_void};
    use std::mem::{transmute, zeroed};
    use std::os::windows::io::AsRawHandle;

    const PAGE_READONLY: u32 = 0x02;
    const FILE_MAP_READ: u32 = 0x0004;

    #[repr(C)]
    struct SystemInfo {
        processor_architecture_and_reserved: u32,
        page_size: u32,
        minimum_application_address: *mut c_void,
        maximum_application_address: *mut c_void,
        active_processor_mask: usize,
        number_of_processors: u32,
        processor_type: u32,
        allocation_granularity: u32,
        processor_level: u16,
        processor_revision: u16,
    }

    #[repr(C)]
    struct MemoryRangeEntry {
        virtual_address: *mut c_void,
        number_of_bytes: usize,
    }

    type PrefetchVirtualMemoryFn = unsafe extern "system" fn(
        process: isize,
        number_of_entries: usize,
        virtual_addresses: *const MemoryRangeEntry,
        flags: u32,
    ) -> i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileMappingW(
            file: isize,
            attributes: *const c_void,
            protect: u32,
            maximum_size_high: u32,
            maximum_size_low: u32,
            name: *const u16,
        ) -> isize;
        fn MapViewOfFile(
            mapping: isize,
            desired_access: u32,
            offset_high: u32,
            offset_low: u32,
            bytes_to_map: usize,
        ) -> *mut c_void;
        fn UnmapViewOfFile(address: *const c_void) -> i32;
        fn CloseHandle(object: isize) -> i32;
        fn GetCurrentProcess() -> isize;
        fn GetSystemInfo(info: *mut SystemInfo);
        fn GetModuleHandleW(name: *const u16) -> isize;
        fn GetProcAddress(module: isize, name: *const c_char) -> *mut c_void;
    }

    let mut info: SystemInfo = unsafe { zeroed() };
    unsafe { GetSystemInfo(&mut info) };
    let granularity = u64::from(info.allocation_granularity.max(64 * 1024));
    let aligned_offset = index_offset / granularity * granularity;
    let delta = index_offset - aligned_offset;
    let map_length_u64 = delta
        .checked_add(index_size)
        .context("mapped DBPF index length overflow")?;
    let map_length = usize::try_from(map_length_u64).context("DBPF index mapping is too large")?;
    let index_size_usize =
        usize::try_from(index_size).context("DBPF index prefetch range is too large")?;
    anyhow::ensure!(
        map_length <= isize::MAX as usize,
        "DBPF index mapping exceeds addressable range"
    );

    let mapping = unsafe {
        CreateFileMappingW(
            file.as_raw_handle() as isize,
            std::ptr::null(),
            PAGE_READONLY,
            0,
            0,
            std::ptr::null(),
        )
    };
    if mapping == 0 {
        return Ok(false);
    }

    let view = unsafe {
        MapViewOfFile(
            mapping,
            FILE_MAP_READ,
            (aligned_offset >> 32) as u32,
            aligned_offset as u32,
            map_length,
        )
    };
    if view.is_null() {
        unsafe {
            CloseHandle(mapping);
        }
        return Ok(false);
    }

    let kernel32_name = "kernel32.dll\0".encode_utf16().collect::<Vec<_>>();
    let module = unsafe { GetModuleHandleW(kernel32_name.as_ptr()) };
    let function = if module == 0 {
        std::ptr::null_mut()
    } else {
        unsafe { GetProcAddress(module, c"PrefetchVirtualMemory".as_ptr()) }
    };
    let mut prefetched = false;
    if !function.is_null() {
        let prefetch: PrefetchVirtualMemoryFn =
            unsafe { transmute::<*mut c_void, PrefetchVirtualMemoryFn>(function) };
        let delta = usize::try_from(delta).context("DBPF mapping alignment delta is too large")?;
        let range = MemoryRangeEntry {
            virtual_address: unsafe { (view as *mut u8).add(delta) } as *mut c_void,
            number_of_bytes: index_size_usize,
        };
        prefetched = unsafe { prefetch(GetCurrentProcess(), 1, &range, 0) } != 0;
        if prefetched {
            // Touch one byte per page and the final byte. This turns the API's
            // advisory request into a deterministic cache warm without parsing
            // or copying the complete index into a second heap buffer.
            let page_size = info.page_size.max(4096) as usize;
            let start = range.virtual_address as *const u8;
            let mut offset = 0usize;
            while offset < range.number_of_bytes {
                unsafe {
                    std::ptr::read_volatile(start.add(offset));
                }
                offset = offset.saturating_add(page_size);
            }
            if range.number_of_bytes > 0 {
                unsafe {
                    std::ptr::read_volatile(start.add(range.number_of_bytes - 1));
                }
            }
        }
    }

    unsafe {
        UnmapViewOfFile(view);
        CloseHandle(mapping);
    }
    Ok(prefetched)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbpf::{write_front_indexed_shard, ResourceEntry, ResourceKey, ShardInput};
    use tempfile::tempdir;

    #[test]
    fn warms_only_valid_dbpf_index_ranges() -> Result<()> {
        let temp = tempdir()?;
        let payload = temp.path().join("payload.bin");
        std::fs::write(&payload, b"payload")?;
        let entry = ResourceEntry {
            key: ResourceKey {
                type_id: 1,
                group_id: 2,
                instance_id: 3,
            },
            source_offset: 0,
            stored_size: 7,
            uncompressed_size: 7,
            compression_type: 0,
            committed: 1,
            source_entry_index: 0,
        };
        let package = temp.path().join("test.package");
        write_front_indexed_shard(
            &package,
            &[ShardInput {
                package_path: &payload,
                entry: &entry,
            }],
        )?;

        let report = prewarm_package_indexes(temp.path())?;
        assert_eq!(report.package_count, 1);
        assert!(report.index_bytes_read > DBPF_HEADER_SIZE as u64);
        assert_eq!(
            report.mapped_prefetch_packages + report.fallback_read_packages,
            1
        );
        assert!(report.failed_packages.is_empty());
        Ok(())
    }
}
