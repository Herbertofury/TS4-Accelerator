use crate::atomic::atomic_write;
use crate::manifest::WarmManifestSummary;
use crate::resource_cfg::ResourceConfig;
#[cfg(windows)]
use crate::scanner::scan_package_inventory;
use crate::scanner::PackageInventory;
use anyhow::{Context, Result};
use bincode::Options;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[cfg(any(windows, test))]
const CHECKPOINT_FORMAT_VERSION: u32 = 4;
const CHECKPOINT_ENVELOPE_VERSION: u32 = 1;
const CHECKPOINT_MAGIC: &[u8; 8] = b"TS4AUSN\0";
const CHECKPOINT_HEADER_BYTES: usize = 8 + 4 + 8 + 32;
const MAX_CHECKPOINT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub enum JournalWarmReuse {
    Clean {
        summary: WarmManifestSummary,
        fence: JournalFence,
        records_scanned: usize,
    },
    Dirty(String),
    Unsupported(String),
}

#[derive(Debug, Clone)]
pub enum JournalFenceResult {
    Clean {
        fence: JournalFence,
        records_scanned: usize,
    },
    Dirty(String),
    Unsupported(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalCheckpointReport {
    pub package_files: usize,
    pub directories: usize,
    pub next_usn: i64,
}

#[derive(Debug, Clone)]
pub struct JournalFence {
    // Keep the sealed inventory behind one allocation as fences move through
    // the preparation and launch result enums. Serialization is unchanged.
    checkpoint: Box<JournalCheckpoint>,
    observed_next_usn: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JournalCheckpoint {
    format_version: u32,
    canonical_mods: PathBuf,
    config_identity: String,
    accelerator_contract: String,
    volume_serial: u32,
    root_file_reference: u64,
    journal_id: u64,
    next_usn: i64,
    tracked_file_references: Vec<u64>,
    tracked_directory_references: Vec<u64>,
    summary: WarmManifestSummary,
}

pub fn try_reuse_manifest_from_journal(
    checkpoint_path: &Path,
    canonical_mods: &Path,
    resource_cfg: &ResourceConfig,
) -> Result<JournalWarmReuse> {
    match platform::try_reuse(checkpoint_path, canonical_mods, resource_cfg) {
        Ok(result) => Ok(result),
        Err(error) => Ok(JournalWarmReuse::Unsupported(format!(
            "journal checkpoint could not be trusted: {error:#}"
        ))),
    }
}

pub fn verify_journal_fence(fence: JournalFence) -> Result<JournalFenceResult> {
    platform::verify_fence(fence)
}

pub fn commit_journal_fence(
    checkpoint_path: &Path,
    fence: JournalFence,
) -> Result<JournalCheckpointReport> {
    let mut checkpoint = fence.checkpoint;
    checkpoint.next_usn = fence.observed_next_usn;
    write_checkpoint(checkpoint_path, &checkpoint)?;
    Ok(report_for(&checkpoint))
}

pub fn refresh_journal_checkpoint(
    checkpoint_path: &Path,
    inventory: &PackageInventory,
    summary: &WarmManifestSummary,
    resource_cfg: &ResourceConfig,
) -> Result<Option<JournalCheckpointReport>> {
    platform::refresh(checkpoint_path, inventory, summary, resource_cfg)
}

#[cfg(any(windows, test))]
fn accelerator_contract_identity() -> String {
    format!(
        "ts4accel:{}:snapshot:{}:journal-file-directory-v4",
        env!("CARGO_PKG_VERSION"),
        crate::snapshot::SNAPSHOT_VERSION
    )
}

#[cfg(any(windows, test))]
fn is_strictly_sorted_unique(values: &[u64]) -> bool {
    values.windows(2).all(|window| window[0] < window[1])
}

#[cfg(any(windows, test))]
fn config_identity(canonical_mods: &Path, resource_cfg: &ResourceConfig) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ts4accel-resource-config-v1\0");
    hasher.update(canonical_mods.to_string_lossy().as_bytes());
    hasher.update(&[0]);
    for rule in &resource_cfg.rules {
        hasher.update(&rule.priority.to_le_bytes());
        hasher.update(&(rule.ordinal as u64).to_le_bytes());
        hasher.update(rule.pattern.as_bytes());
        hasher.update(&[0]);
    }
    hasher.finalize().to_hex().to_string()
}

#[cfg(any(windows, test))]
fn read_checkpoint(path: &Path) -> Result<Option<JournalCheckpoint>> {
    let metadata = match std::fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("inspect NTFS journal checkpoint: {}", path.display()))
        }
    };
    anyhow::ensure!(
        metadata.len() <= MAX_CHECKPOINT_BYTES,
        "NTFS journal checkpoint exceeds the safety size limit"
    );
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("read NTFS journal checkpoint: {}", path.display()))
        }
    };
    anyhow::ensure!(
        bytes.len() as u64 <= MAX_CHECKPOINT_BYTES,
        "NTFS journal checkpoint exceeds the safety size limit"
    );
    anyhow::ensure!(
        bytes.len() >= CHECKPOINT_HEADER_BYTES,
        "NTFS journal checkpoint is truncated"
    );
    anyhow::ensure!(
        &bytes[0..8] == CHECKPOINT_MAGIC,
        "NTFS journal checkpoint magic is invalid"
    );
    let envelope_version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    anyhow::ensure!(
        envelope_version == CHECKPOINT_ENVELOPE_VERSION,
        "NTFS journal checkpoint envelope version {envelope_version} is unsupported"
    );
    let payload_len = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
    let payload_len =
        usize::try_from(payload_len).context("NTFS journal checkpoint payload is too large")?;
    anyhow::ensure!(
        payload_len == bytes.len() - CHECKPOINT_HEADER_BYTES,
        "NTFS journal checkpoint length is inconsistent"
    );
    let expected_hash = &bytes[20..52];
    let payload = &bytes[CHECKPOINT_HEADER_BYTES..];
    let actual_hash = blake3::hash(payload);
    anyhow::ensure!(
        expected_hash == actual_hash.as_bytes(),
        "NTFS journal checkpoint payload hash is invalid"
    );
    let checkpoint = checkpoint_codec()
        .deserialize::<JournalCheckpoint>(payload)
        .with_context(|| format!("decode NTFS journal checkpoint: {}", path.display()))?;
    Ok(Some(checkpoint))
}

fn checkpoint_codec() -> impl Options {
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(MAX_CHECKPOINT_BYTES)
        .reject_trailing_bytes()
}

fn write_checkpoint(path: &Path, checkpoint: &JournalCheckpoint) -> Result<()> {
    let payload = checkpoint_codec()
        .serialize(checkpoint)
        .context("encode NTFS journal checkpoint")?;
    let payload_len = u64::try_from(payload.len()).context("journal checkpoint is too large")?;
    anyhow::ensure!(
        payload_len.saturating_add(CHECKPOINT_HEADER_BYTES as u64) <= MAX_CHECKPOINT_BYTES,
        "NTFS journal checkpoint exceeds the safety size limit"
    );
    let mut bytes = Vec::with_capacity(CHECKPOINT_HEADER_BYTES + payload.len());
    bytes.extend_from_slice(CHECKPOINT_MAGIC);
    bytes.extend_from_slice(&CHECKPOINT_ENVELOPE_VERSION.to_le_bytes());
    bytes.extend_from_slice(&payload_len.to_le_bytes());
    bytes.extend_from_slice(blake3::hash(&payload).as_bytes());
    bytes.extend_from_slice(&payload);
    atomic_write(path, &bytes)
        .with_context(|| format!("write NTFS journal checkpoint: {}", path.display()))
}

fn report_for(checkpoint: &JournalCheckpoint) -> JournalCheckpointReport {
    JournalCheckpointReport {
        package_files: checkpoint.summary.package_count,
        directories: checkpoint.tracked_directory_references.len(),
        next_usn: checkpoint.next_usn,
    }
}

#[derive(Debug)]
#[cfg(any(windows, test))]
struct ParsedJournalChunk {
    next_usn: i64,
    relevant_change: bool,
    records_scanned: usize,
}

#[cfg(any(windows, test))]
fn parse_journal_chunk(
    buffer: &[u8],
    returned: usize,
    target_next_usn: i64,
    tracked_files: &[u64],
    tracked_directories: &[u64],
) -> Result<ParsedJournalChunk> {
    anyhow::ensure!(
        returned <= buffer.len(),
        "journal byte count exceeds buffer"
    );
    anyhow::ensure!(returned >= 8, "NTFS returned a truncated journal response");
    let next_usn = read_i64(buffer, 0)?;
    let mut offset = 8usize;
    let mut records_scanned = 0usize;
    while offset < returned {
        anyhow::ensure!(
            returned - offset >= 8,
            "NTFS returned a truncated journal record header"
        );
        let record_length = read_u32(buffer, offset)? as usize;
        let record_end = offset
            .checked_add(record_length)
            .context("NTFS journal record length overflow")?;
        let major = read_u16(buffer, offset + 4)?;
        anyhow::ensure!(
            record_length >= 60 && record_end <= returned,
            "NTFS returned an invalid journal record length"
        );
        anyhow::ensure!(
            major == 2,
            "journal record version {major} is not an NTFS V2 record"
        );
        let file_reference = read_u64(buffer, offset + 8)?;
        let parent_reference = read_u64(buffer, offset + 16)?;
        let record_usn = read_i64(buffer, offset + 24)?;
        if record_usn < target_next_usn {
            records_scanned = records_scanned.saturating_add(1);
            if tracked_files.binary_search(&file_reference).is_ok()
                || tracked_directories.binary_search(&file_reference).is_ok()
                || tracked_directories.binary_search(&parent_reference).is_ok()
            {
                return Ok(ParsedJournalChunk {
                    next_usn,
                    relevant_change: true,
                    records_scanned,
                });
            }
        }
        offset = record_end;
    }
    Ok(ParsedJournalChunk {
        next_usn,
        relevant_change: false,
        records_scanned,
    })
}

#[cfg(any(windows, test))]
fn read_u16(buffer: &[u8], offset: usize) -> Result<u16> {
    let bytes = buffer
        .get(offset..offset + 2)
        .context("journal u16 field is out of bounds")?;
    Ok(u16::from_le_bytes(bytes.try_into().unwrap()))
}

#[cfg(any(windows, test))]
fn read_u32(buffer: &[u8], offset: usize) -> Result<u32> {
    let bytes = buffer
        .get(offset..offset + 4)
        .context("journal u32 field is out of bounds")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}

#[cfg(any(windows, test))]
fn read_u64(buffer: &[u8], offset: usize) -> Result<u64> {
    let bytes = buffer
        .get(offset..offset + 8)
        .context("journal u64 field is out of bounds")?;
    Ok(u64::from_le_bytes(bytes.try_into().unwrap()))
}

#[cfg(any(windows, test))]
fn read_i64(buffer: &[u8], offset: usize) -> Result<i64> {
    let bytes = buffer
        .get(offset..offset + 8)
        .context("journal i64 field is out of bounds")?;
    Ok(i64::from_le_bytes(bytes.try_into().unwrap()))
}

#[cfg(windows)]
mod platform {
    use super::*;
    use anyhow::{bail, Context};
    use std::ffi::c_void;
    use std::iter::once;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use walkdir::WalkDir;

    const INVALID_HANDLE_VALUE: isize = -1isize;
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_READ_ATTRIBUTES: u32 = 0x0000_0080;
    const FILE_TRAVERSE: u32 = 0x0000_0020;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const FILE_SHARE_DELETE: u32 = 0x0000_0004;
    const OPEN_EXISTING: u32 = 3;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
    const FSCTL_QUERY_USN_JOURNAL: u32 = 590_068;
    const FSCTL_READ_USN_JOURNAL: u32 = 0x0009_00BB;
    const FSCTL_READ_UNPRIVILEGED_USN_JOURNAL: u32 = 590_763;
    const JOURNAL_BUFFER_BYTES: usize = 1024 * 1024;
    const MAX_JOURNAL_BYTES_PER_PROBE: usize = 64 * 1024 * 1024;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ByHandleFileInformation {
        file_attributes: u32,
        creation_time: FileTime,
        last_access_time: FileTime,
        last_write_time: FileTime,
        volume_serial_number: u32,
        file_size_high: u32,
        file_size_low: u32,
        number_of_links: u32,
        file_index_high: u32,
        file_index_low: u32,
    }

    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    struct UsnJournalDataV0 {
        journal_id: u64,
        first_usn: i64,
        next_usn: i64,
        lowest_valid_usn: i64,
        max_usn: i64,
        maximum_size: u64,
        allocation_delta: u64,
    }

    #[repr(C)]
    #[derive(Debug, Clone, Copy)]
    struct ReadUsnJournalDataV0 {
        start_usn: i64,
        reason_mask: u32,
        return_only_on_close: u32,
        timeout: u64,
        bytes_to_wait_for: u64,
        journal_id: u64,
    }

    #[derive(Debug, Clone, Copy)]
    struct FileReference {
        volume_serial: u32,
        reference: u64,
        is_directory: bool,
    }

    struct OwnedHandle(isize);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attributes: *const c_void,
            creation_disposition: u32,
            flags_and_attributes: u32,
            template_file: isize,
        ) -> isize;
        fn GetFileInformationByHandle(
            file: isize,
            information: *mut ByHandleFileInformation,
        ) -> i32;
        fn GetVolumePathNameW(
            file_name: *const u16,
            volume_path_name: *mut u16,
            buffer_length: u32,
        ) -> i32;
        fn GetVolumeInformationW(
            root_path_name: *const u16,
            volume_name_buffer: *mut u16,
            volume_name_size: u32,
            volume_serial_number: *mut u32,
            maximum_component_length: *mut u32,
            file_system_flags: *mut u32,
            file_system_name_buffer: *mut u16,
            file_system_name_size: u32,
        ) -> i32;
        fn DeviceIoControl(
            device: isize,
            control_code: u32,
            input_buffer: *const c_void,
            input_size: u32,
            output_buffer: *mut c_void,
            output_size: u32,
            bytes_returned: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(object: isize) -> i32;
    }

    pub(super) fn try_reuse(
        checkpoint_path: &Path,
        canonical_mods: &Path,
        resource_cfg: &ResourceConfig,
    ) -> Result<JournalWarmReuse> {
        let Some(checkpoint) = read_checkpoint(checkpoint_path)? else {
            return Ok(JournalWarmReuse::Unsupported(
                "no NTFS journal checkpoint exists yet".to_string(),
            ));
        };
        if checkpoint.format_version != CHECKPOINT_FORMAT_VERSION {
            return Ok(JournalWarmReuse::Unsupported(format!(
                "journal checkpoint format {} is not supported",
                checkpoint.format_version
            )));
        }
        if checkpoint.canonical_mods != canonical_mods {
            return Ok(JournalWarmReuse::Dirty(
                "Mods root differs from the sealed journal checkpoint".to_string(),
            ));
        }
        if checkpoint.config_identity != config_identity(canonical_mods, resource_cfg) {
            return Ok(JournalWarmReuse::Dirty(
                "Resource.cfg semantics differ from the sealed journal checkpoint".to_string(),
            ));
        }
        if checkpoint.accelerator_contract != accelerator_contract_identity() {
            return Ok(JournalWarmReuse::Unsupported(
                "journal checkpoint was produced by a different accelerator contract".to_string(),
            ));
        }
        if checkpoint.summary.manifest_identity.is_empty()
            || checkpoint.summary.package_count
                != checkpoint
                    .summary
                    .parsed_count
                    .saturating_add(checkpoint.summary.passthrough_count)
            || checkpoint.tracked_file_references.is_empty()
            || checkpoint.tracked_file_references.len() > checkpoint.summary.package_count
            || !is_strictly_sorted_unique(&checkpoint.tracked_file_references)
            || checkpoint.tracked_directory_references.is_empty()
            || !is_strictly_sorted_unique(&checkpoint.tracked_directory_references)
            || checkpoint
                .tracked_directory_references
                .binary_search(&checkpoint.root_file_reference)
                .is_err()
        {
            return Ok(JournalWarmReuse::Unsupported(
                "journal checkpoint manifest summary is internally inconsistent".to_string(),
            ));
        }

        let root = match file_reference(canonical_mods) {
            Ok(root) => root,
            Err(error) => {
                return Ok(JournalWarmReuse::Unsupported(format!(
                    "cannot query Mods root file identity: {error:#}"
                )))
            }
        };
        if root.volume_serial != checkpoint.volume_serial
            || root.reference != checkpoint.root_file_reference
            || !root.is_directory
        {
            return Ok(JournalWarmReuse::Dirty(
                "Mods root identity differs from the sealed checkpoint".to_string(),
            ));
        }

        let volume = match open_volume(canonical_mods) {
            Ok(volume) => volume,
            Err(error) => {
                return Ok(JournalWarmReuse::Unsupported(format!(
                    "cannot open NTFS volume for journal query: {error:#}"
                )))
            }
        };
        let current = match query_journal(&volume) {
            Ok(current) => current,
            Err(error) => {
                return Ok(JournalWarmReuse::Unsupported(format!(
                    "cannot query NTFS change journal: {error:#}"
                )))
            }
        };
        match validate_checkpoint_range(&checkpoint, current) {
            Ok(()) => {}
            Err(reason) => return Ok(JournalWarmReuse::Unsupported(reason)),
        }

        let delta = match read_relevant_delta(
            &volume,
            checkpoint.next_usn,
            current.next_usn,
            current.journal_id,
            &checkpoint.tracked_file_references,
            &checkpoint.tracked_directory_references,
        ) {
            Ok(delta) => delta,
            Err(error) => {
                return Ok(JournalWarmReuse::Unsupported(format!(
                    "cannot prove the journal delta is complete: {error:#}"
                )))
            }
        };
        if delta.relevant_change {
            return Ok(JournalWarmReuse::Dirty(
                "NTFS recorded a change in the Mods tree since the checkpoint".to_string(),
            ));
        }

        Ok(JournalWarmReuse::Clean {
            summary: checkpoint.summary.clone(),
            fence: JournalFence {
                checkpoint: Box::new(checkpoint),
                observed_next_usn: current.next_usn,
            },
            records_scanned: delta.records_scanned,
        })
    }

    pub(super) fn verify_fence(fence: JournalFence) -> Result<JournalFenceResult> {
        let volume = match open_volume(&fence.checkpoint.canonical_mods) {
            Ok(volume) => volume,
            Err(error) => {
                return Ok(JournalFenceResult::Unsupported(format!(
                    "cannot reopen NTFS volume for the launch fence: {error:#}"
                )))
            }
        };
        let current = match query_journal(&volume) {
            Ok(current) => current,
            Err(error) => {
                return Ok(JournalFenceResult::Unsupported(format!(
                    "cannot query NTFS journal for the launch fence: {error:#}"
                )))
            }
        };
        if current.journal_id != fence.checkpoint.journal_id
            || fence.observed_next_usn < current.first_usn
            || fence.observed_next_usn < current.lowest_valid_usn
            || fence.observed_next_usn > current.next_usn
        {
            return Ok(JournalFenceResult::Unsupported(
                "NTFS journal continuity was lost before launch".to_string(),
            ));
        }
        let delta = match read_relevant_delta(
            &volume,
            fence.observed_next_usn,
            current.next_usn,
            current.journal_id,
            &fence.checkpoint.tracked_file_references,
            &fence.checkpoint.tracked_directory_references,
        ) {
            Ok(delta) => delta,
            Err(error) => {
                return Ok(JournalFenceResult::Unsupported(format!(
                    "cannot prove the second journal fence is complete: {error:#}"
                )))
            }
        };
        if delta.relevant_change {
            return Ok(JournalFenceResult::Dirty(
                "Mods changed while launch preparation was in progress".to_string(),
            ));
        }
        Ok(JournalFenceResult::Clean {
            fence: JournalFence {
                checkpoint: fence.checkpoint,
                observed_next_usn: current.next_usn,
            },
            records_scanned: delta.records_scanned,
        })
    }

    pub(super) fn refresh(
        checkpoint_path: &Path,
        inventory: &PackageInventory,
        summary: &WarmManifestSummary,
        resource_cfg: &ResourceConfig,
    ) -> Result<Option<JournalCheckpointReport>> {
        anyhow::ensure!(
            summary.package_count == inventory.packages.len(),
            "journal summary package count does not match the verified inventory"
        );
        anyhow::ensure!(
            summary.package_count
                == summary
                    .parsed_count
                    .saturating_add(summary.passthrough_count),
            "journal summary package classifications are inconsistent"
        );
        anyhow::ensure!(
            !summary.manifest_identity.is_empty(),
            "journal summary manifest identity is empty"
        );
        let root = match file_reference(&inventory.mods_dir) {
            Ok(root) if root.is_directory => root,
            Ok(_) => return Ok(None),
            Err(_) => return Ok(None),
        };
        let volume = match open_volume(&inventory.mods_dir) {
            Ok(volume) => volume,
            Err(_) => return Ok(None),
        };
        let start = match query_journal(&volume) {
            Ok(value) => value,
            Err(_) => return Ok(None),
        };

        // The supplied inventory may have been produced before this journal
        // fence began. Re-enumerate after `start` and require an exact match so
        // a package added, removed, renamed, reprioritized, or changed in that
        // earlier gap cannot be omitted from the certificate. Any mutation
        // during this recheck is covered by the journal delta below.
        let current_inventory = match scan_package_inventory(&inventory.mods_dir, resource_cfg) {
            Ok(current) => current,
            Err(_) => return Ok(None),
        };
        if !current_inventory.eq(inventory) {
            return Ok(None);
        }

        let mut tracked_files = Vec::with_capacity(inventory.packages.len());
        for package in &inventory.packages {
            let reference = match file_reference(&package.canonical_path) {
                Ok(reference)
                    if reference.volume_serial == root.volume_serial && !reference.is_directory =>
                {
                    reference.reference
                }
                _ => return Ok(None),
            };
            tracked_files.push(reference);
        }

        let mut tracked_directories = Vec::new();
        for item in WalkDir::new(&inventory.mods_dir)
            .follow_links(false)
            .into_iter()
        {
            let item = item.with_context(|| {
                format!(
                    "walk Mods directories for NTFS checkpoint: {}",
                    inventory.mods_dir.display()
                )
            })?;
            if !item.file_type().is_dir() {
                continue;
            }
            let reference = match file_reference(item.path()) {
                Ok(reference)
                    if reference.volume_serial == root.volume_serial && reference.is_directory =>
                {
                    reference.reference
                }
                _ => return Ok(None),
            };
            tracked_directories.push(reference);
        }

        tracked_files.sort_unstable();
        tracked_files.dedup();
        anyhow::ensure!(
            !tracked_files.is_empty(),
            "no package file references were available for the NTFS certificate"
        );

        tracked_directories.sort_unstable();
        tracked_directories.dedup();
        anyhow::ensure!(
            tracked_directories.binary_search(&root.reference).is_ok(),
            "Mods root was not included in the NTFS directory certificate"
        );
        let end = query_journal(&volume)?;
        if start.journal_id != end.journal_id
            || start.next_usn < end.first_usn
            || start.next_usn < end.lowest_valid_usn
            || start.next_usn > end.next_usn
        {
            return Ok(None);
        }
        let delta = read_relevant_delta(
            &volume,
            start.next_usn,
            end.next_usn,
            end.journal_id,
            &tracked_files,
            &tracked_directories,
        )?;
        if delta.relevant_change {
            return Ok(None);
        }

        let checkpoint = JournalCheckpoint {
            format_version: CHECKPOINT_FORMAT_VERSION,
            canonical_mods: inventory.mods_dir.clone(),
            config_identity: config_identity(&inventory.mods_dir, resource_cfg),
            accelerator_contract: accelerator_contract_identity(),
            volume_serial: root.volume_serial,
            root_file_reference: root.reference,
            journal_id: end.journal_id,
            next_usn: end.next_usn,
            tracked_file_references: tracked_files,
            tracked_directory_references: tracked_directories,
            summary: summary.clone(),
        };
        write_checkpoint(checkpoint_path, &checkpoint)?;
        Ok(Some(report_for(&checkpoint)))
    }

    fn validate_checkpoint_range(
        checkpoint: &JournalCheckpoint,
        current: UsnJournalDataV0,
    ) -> std::result::Result<(), String> {
        if current.journal_id != checkpoint.journal_id {
            return Err("the NTFS journal identifier changed".to_string());
        }
        if checkpoint.next_usn < current.first_usn || checkpoint.next_usn < current.lowest_valid_usn
        {
            return Err("the checkpoint is older than the retained NTFS journal range".to_string());
        }
        if checkpoint.next_usn > current.next_usn {
            return Err("the stored journal position is ahead of the current volume".to_string());
        }
        Ok(())
    }

    struct JournalDelta {
        relevant_change: bool,
        records_scanned: usize,
    }

    fn read_relevant_delta(
        volume: &OwnedHandle,
        start_usn: i64,
        target_next_usn: i64,
        journal_id: u64,
        tracked_files: &[u64],
        tracked_directories: &[u64],
    ) -> Result<JournalDelta> {
        if start_usn == target_next_usn {
            return Ok(JournalDelta {
                relevant_change: false,
                records_scanned: 0,
            });
        }
        let mut cursor = start_usn;
        let mut total_bytes = 0usize;
        let mut records_scanned = 0usize;
        let mut buffer = vec![0u8; JOURNAL_BUFFER_BYTES];

        while cursor < target_next_usn {
            let request = ReadUsnJournalDataV0 {
                start_usn: cursor,
                reason_mask: u32::MAX,
                return_only_on_close: 0,
                timeout: 0,
                bytes_to_wait_for: 0,
                journal_id,
            };
            let returned = read_journal_chunk(volume, &request, &mut buffer)?;
            total_bytes = total_bytes.saturating_add(returned);
            if total_bytes > MAX_JOURNAL_BYTES_PER_PROBE {
                bail!("journal delta exceeded the bounded warm-launch probe");
            }
            let parsed = parse_journal_chunk(
                &buffer,
                returned,
                target_next_usn,
                tracked_files,
                tracked_directories,
            )?;
            if parsed.next_usn < cursor {
                bail!("NTFS returned a regressing continuation USN");
            }
            records_scanned = records_scanned.saturating_add(parsed.records_scanned);
            if parsed.relevant_change {
                return Ok(JournalDelta {
                    relevant_change: true,
                    records_scanned,
                });
            }
            if parsed.next_usn == cursor {
                bail!("NTFS journal read made no forward progress");
            }
            cursor = parsed.next_usn.min(target_next_usn);
        }
        if cursor != target_next_usn {
            bail!("NTFS journal read did not reach the requested end position");
        }
        Ok(JournalDelta {
            relevant_change: false,
            records_scanned,
        })
    }

    fn read_journal_chunk(
        volume: &OwnedHandle,
        request: &ReadUsnJournalDataV0,
        buffer: &mut [u8],
    ) -> Result<usize> {
        for code in [FSCTL_READ_UNPRIVILEGED_USN_JOURNAL, FSCTL_READ_USN_JOURNAL] {
            let mut returned = 0u32;
            let ok = unsafe {
                DeviceIoControl(
                    volume.0,
                    code,
                    request as *const ReadUsnJournalDataV0 as *const c_void,
                    size_of::<ReadUsnJournalDataV0>() as u32,
                    buffer.as_mut_ptr() as *mut c_void,
                    buffer.len() as u32,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok != 0 {
                return Ok(returned as usize);
            }
        }
        Err(std::io::Error::last_os_error()).context("read NTFS change journal")
    }

    fn query_journal(volume: &OwnedHandle) -> Result<UsnJournalDataV0> {
        let mut output: UsnJournalDataV0 = unsafe { zeroed() };
        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                volume.0,
                FSCTL_QUERY_USN_JOURNAL,
                std::ptr::null(),
                0,
                &mut output as *mut UsnJournalDataV0 as *mut c_void,
                size_of::<UsnJournalDataV0>() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || returned < size_of::<UsnJournalDataV0>() as u32 {
            return Err(std::io::Error::last_os_error()).context("query NTFS change journal");
        }
        Ok(output)
    }

    fn open_volume(path: &Path) -> Result<OwnedHandle> {
        let drive = ntfs_drive_letter(path)?;
        let volume_path = format!(r"\\.\{}:", drive.to_ascii_uppercase());
        let wide = std::ffi::OsStr::new(&volume_path)
            .encode_wide()
            .chain(once(0))
            .collect::<Vec<_>>();
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        // Prefer a read-capable administrator handle so the documented
        // FSCTL_READ_USN_JOURNAL fallback remains usable. Non-admin launches
        // then fall through to traversal-only handles for the unprivileged
        // journal control code.
        for access in [
            GENERIC_READ,
            FILE_READ_ATTRIBUTES | FILE_TRAVERSE,
            FILE_TRAVERSE,
            0,
        ] {
            let handle = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    access,
                    share,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    0,
                    0,
                )
            };
            if handle != INVALID_HANDLE_VALUE {
                return Ok(OwnedHandle(handle));
            }
        }
        Err(std::io::Error::last_os_error()).with_context(|| format!("open volume {volume_path}"))
    }

    fn ntfs_drive_letter(path: &Path) -> Result<char> {
        let path_wide = path
            .as_os_str()
            .encode_wide()
            .chain(once(0))
            .collect::<Vec<_>>();
        let mut root_buffer = vec![0u16; 32_768];
        let ok = unsafe {
            GetVolumePathNameW(
                path_wide.as_ptr(),
                root_buffer.as_mut_ptr(),
                root_buffer.len() as u32,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("resolve volume mount root: {}", path.display()));
        }
        let root_len = root_buffer
            .iter()
            .position(|value| *value == 0)
            .context("volume mount root is not null terminated")?;
        root_buffer.truncate(root_len + 1);

        let root_os = std::ffi::OsString::from_wide(&root_buffer[..root_len]);
        let root_text = root_os.to_string_lossy();
        let normalized = root_text
            .strip_prefix("\\\\?\\")
            .unwrap_or(root_text.as_ref());
        let root_bytes = normalized.as_bytes();
        if root_bytes.len() != 3
            || !root_bytes[0].is_ascii_alphabetic()
            || root_bytes[1] != b':'
            || root_bytes[2] != b'\\'
        {
            bail!(
                "Mods is on a mounted or non-drive-letter volume ({root_text}); the journal shortcut is disabled"
            );
        }

        let mut filesystem_name = [0u16; 32];
        let ok = unsafe {
            GetVolumeInformationW(
                root_buffer.as_ptr(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                filesystem_name.as_mut_ptr(),
                filesystem_name.len() as u32,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("query filesystem type for {root_text}"));
        }
        let filesystem_len = filesystem_name
            .iter()
            .position(|value| *value == 0)
            .unwrap_or(filesystem_name.len());
        let filesystem = String::from_utf16_lossy(&filesystem_name[..filesystem_len]);
        if !filesystem.eq_ignore_ascii_case("NTFS") {
            bail!(
                "filesystem {filesystem} does not provide the required NTFS V2 journal semantics"
            );
        }
        Ok(root_bytes[0] as char)
    }

    fn file_reference(path: &Path) -> Result<FileReference> {
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain(once(0))
            .collect::<Vec<_>>();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                FILE_READ_ATTRIBUTES,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                0,
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("open path for NTFS file reference: {}", path.display()));
        }
        let handle = OwnedHandle(handle);
        let mut information: ByHandleFileInformation = unsafe { zeroed() };
        let ok = unsafe { GetFileInformationByHandle(handle.0, &mut information) };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .with_context(|| format!("query NTFS file reference: {}", path.display()));
        }
        Ok(FileReference {
            volume_serial: information.volume_serial_number,
            reference: ((information.file_index_high as u64) << 32)
                | information.file_index_low as u64,
            is_directory: information.file_attributes & FILE_ATTRIBUTE_DIRECTORY != 0,
        })
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub(super) fn try_reuse(
        _checkpoint_path: &Path,
        _canonical_mods: &Path,
        _resource_cfg: &ResourceConfig,
    ) -> Result<JournalWarmReuse> {
        Ok(JournalWarmReuse::Unsupported(
            "NTFS change-journal acceleration is Windows-only".to_string(),
        ))
    }

    pub(super) fn verify_fence(_fence: JournalFence) -> Result<JournalFenceResult> {
        Ok(JournalFenceResult::Unsupported(
            "NTFS change-journal acceleration is Windows-only".to_string(),
        ))
    }

    pub(super) fn refresh(
        _checkpoint_path: &Path,
        _inventory: &PackageInventory,
        _summary: &WarmManifestSummary,
        _resource_cfg: &ResourceConfig,
    ) -> Result<Option<JournalCheckpointReport>> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource_cfg::LoadRule;

    fn summary() -> WarmManifestSummary {
        WarmManifestSummary {
            manifest_identity: "manifest".to_string(),
            package_count: 10_000,
            parsed_count: 9_999,
            passthrough_count: 1,
            total_resources: 250_000,
        }
    }

    #[test]
    fn file_reference_vectors_must_be_strictly_sorted_and_unique() {
        assert!(is_strictly_sorted_unique(&[1, 2, 3]));
        assert!(!is_strictly_sorted_unique(&[1, 1, 2]));
        assert!(!is_strictly_sorted_unique(&[2, 1]));
    }

    #[test]
    fn config_identity_changes_with_package_discovery_semantics() {
        let base = ResourceConfig {
            source: None,
            rules: vec![LoadRule {
                priority: 500,
                pattern: "*.package".to_string(),
                ordinal: 0,
            }],
        };
        let mut changed = base.clone();
        changed.rules[0].priority = 501;
        assert_ne!(
            config_identity(Path::new("C:/Mods"), &base),
            config_identity(Path::new("C:/Mods"), &changed)
        );
    }

    fn journal_record(file_reference: u64, parent_reference: u64, usn: i64) -> Vec<u8> {
        let mut record = vec![0u8; 64];
        record[0..4].copy_from_slice(&(64u32).to_le_bytes());
        record[4..6].copy_from_slice(&(2u16).to_le_bytes());
        record[8..16].copy_from_slice(&file_reference.to_le_bytes());
        record[16..24].copy_from_slice(&parent_reference.to_le_bytes());
        record[24..32].copy_from_slice(&usn.to_le_bytes());
        record
    }

    #[test]
    fn journal_parser_detects_tracked_file_directory_and_child_changes() -> Result<()> {
        let tracked_files = vec![61u64];
        let tracked_directories = vec![41u64, 51u64];

        let mut file_buffer = 200i64.to_le_bytes().to_vec();
        file_buffer.extend(journal_record(61, 999, 149));
        let file = parse_journal_chunk(
            &file_buffer,
            file_buffer.len(),
            200,
            &tracked_files,
            &tracked_directories,
        )?;
        assert!(file.relevant_change);

        let mut directory_buffer = 200i64.to_le_bytes().to_vec();
        directory_buffer.extend(journal_record(41, 999, 150));
        let directory = parse_journal_chunk(
            &directory_buffer,
            directory_buffer.len(),
            200,
            &tracked_files,
            &tracked_directories,
        )?;
        assert!(directory.relevant_change);

        let mut child_buffer = 200i64.to_le_bytes().to_vec();
        child_buffer.extend(journal_record(777, 51, 151));
        let child = parse_journal_chunk(
            &child_buffer,
            child_buffer.len(),
            200,
            &tracked_files,
            &tracked_directories,
        )?;
        assert!(child.relevant_change);
        Ok(())
    }

    #[test]
    fn journal_parser_leaves_post_fence_records_for_the_next_probe() -> Result<()> {
        let tracked_files = vec![61u64];
        let tracked_directories = vec![51u64];
        let mut buffer = 250i64.to_le_bytes().to_vec();
        buffer.extend(journal_record(777, 51, 201));
        let parsed = parse_journal_chunk(
            &buffer,
            buffer.len(),
            200,
            &tracked_files,
            &tracked_directories,
        )?;
        assert!(!parsed.relevant_change);
        assert_eq!(parsed.records_scanned, 0);
        assert_eq!(parsed.next_usn, 250);
        Ok(())
    }

    #[test]
    fn checkpoint_round_trip_preserves_compact_manifest_summary() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let checkpoint = JournalCheckpoint {
            format_version: CHECKPOINT_FORMAT_VERSION,
            canonical_mods: PathBuf::from("C:/Mods"),
            config_identity: "cfg".to_string(),
            accelerator_contract: accelerator_contract_identity(),
            volume_serial: 7,
            root_file_reference: 8,
            journal_id: 9,
            next_usn: 10,
            tracked_file_references: vec![11, 12],
            tracked_directory_references: vec![13, 14],
            summary: summary(),
        };
        let path = temp.path().join("journal.bin");
        write_checkpoint(&path, &checkpoint)?;
        let decoded = read_checkpoint(&path)?.context("checkpoint missing")?;
        assert_eq!(decoded.next_usn, 10);
        assert_eq!(decoded.tracked_file_references, vec![11, 12]);
        assert_eq!(decoded.tracked_directory_references, vec![13, 14]);
        assert_eq!(decoded.summary, summary());
        let report = commit_journal_fence(
            &path,
            JournalFence {
                checkpoint: Box::new(decoded),
                observed_next_usn: 17,
            },
        )?;
        assert_eq!(report.next_usn, 17);
        let advanced = read_checkpoint(&path)?.context("advanced checkpoint missing")?;
        assert_eq!(advanced.next_usn, 17);
        assert_eq!(advanced.tracked_file_references, vec![11, 12]);
        assert_eq!(advanced.tracked_directory_references, vec![13, 14]);
        assert_eq!(advanced.summary, summary());
        Ok(())
    }

    #[test]
    fn checkpoint_envelope_rejects_payload_corruption() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let checkpoint = JournalCheckpoint {
            format_version: CHECKPOINT_FORMAT_VERSION,
            canonical_mods: PathBuf::from("C:/Mods"),
            config_identity: "cfg".to_string(),
            accelerator_contract: accelerator_contract_identity(),
            volume_serial: 7,
            root_file_reference: 8,
            journal_id: 9,
            next_usn: 10,
            tracked_file_references: vec![11],
            tracked_directory_references: vec![13],
            summary: summary(),
        };
        let path = temp.path().join("journal.bin");
        write_checkpoint(&path, &checkpoint)?;
        let mut bytes = std::fs::read(&path)?;
        let final_byte = bytes.last_mut().context("checkpoint unexpectedly empty")?;
        *final_byte ^= 0x80;
        std::fs::write(&path, bytes)?;
        assert!(read_checkpoint(&path).is_err());
        Ok(())
    }
    #[test]
    fn checkpoint_codec_rejects_authenticated_trailing_payload_data() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let checkpoint = JournalCheckpoint {
            format_version: CHECKPOINT_FORMAT_VERSION,
            canonical_mods: PathBuf::from("C:/Mods"),
            config_identity: "cfg".to_string(),
            accelerator_contract: accelerator_contract_identity(),
            volume_serial: 7,
            root_file_reference: 8,
            journal_id: 9,
            next_usn: 10,
            tracked_file_references: vec![11],
            tracked_directory_references: vec![13],
            summary: summary(),
        };
        let path = temp.path().join("journal.bin");
        write_checkpoint(&path, &checkpoint)?;
        let bytes = std::fs::read(&path)?;
        let mut payload = bytes[CHECKPOINT_HEADER_BYTES..].to_vec();
        payload.push(0);
        let mut forged = Vec::with_capacity(CHECKPOINT_HEADER_BYTES + payload.len());
        forged.extend_from_slice(CHECKPOINT_MAGIC);
        forged.extend_from_slice(&CHECKPOINT_ENVELOPE_VERSION.to_le_bytes());
        forged.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        forged.extend_from_slice(blake3::hash(&payload).as_bytes());
        forged.extend_from_slice(&payload);
        std::fs::write(&path, forged)?;
        assert!(read_checkpoint(&path).is_err());
        Ok(())
    }
}
