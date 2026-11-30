use crate::atomic::{atomic_write, write_if_changed};
use crate::dbpf::{ResourceEntry, ResourceKey};
use crate::identity::ManifestIdentityHasher;
use crate::scanner::{PackageRecord, ScanReport};
use crate::{SafetyPolicy, Workspace};
use anyhow::{bail, Context, Result};
use byteorder::{ByteOrder, LittleEndian, WriteBytesExt};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const SNAPSHOT_MAGIC: &[u8; 8] = b"TS4ARSN\0";
pub const SNAPSHOT_VERSION: u32 = 2;
pub const SNAPSHOT_HEADER_SIZE: usize = 128;
pub const SNAPSHOT_SOURCE_RECORD_SIZE: usize = 64;
pub const SNAPSHOT_RESOURCE_RECORD_SIZE: usize = 48;
pub const SNAPSHOT_CHAIN_RECORD_SIZE: usize = 32;

const SNAPSHOT_FLAG_EXACT_CHAINS: u32 = 0x0000_0001;
const SNAPSHOT_FLAG_PATHS_UTF16LE: u32 = 0x0000_0002;
const SNAPSHOT_FLAG_PATHS_UTF8: u32 = 0x0000_0004;
const SOURCE_FLAG_UNPARSED: u32 = 0x0000_0001;
const SOURCE_FLAG_DUPLICATE_TGI: u32 = 0x0000_0002;
const RESOURCE_FLAG_EXTENDED_INDEX_ENTRY: u32 = 0x0000_0001;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledSnapshotReport {
    pub path: PathBuf,
    pub content_hash: String,
    #[serde(default)]
    pub manifest_identity: String,
    pub source_count: usize,
    pub resource_count: usize,
    pub unique_tgi_count: usize,
    pub conflicting_tgi_count: usize,
    pub bytes: u64,
    pub reused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SnapshotValidation {
    pub source_count: u64,
    pub resource_count: u64,
    pub unique_tgi_count: u64,
    pub bytes: u64,
}

#[derive(Debug)]
struct SnapshotResource<'a> {
    key: ResourceKey,
    source_index: u32,
    source_load_sequence: u64,
    entry: &'a ResourceEntry,
}

#[derive(Debug, Clone, Copy)]
struct SnapshotChain {
    key: ResourceKey,
    first_resource: u64,
    resource_count: u32,
}

pub fn compile_resource_snapshot(
    report: &ScanReport,
    workspace: &Workspace,
    safety: &SafetyPolicy,
) -> Result<CompiledSnapshotReport> {
    compile_resource_snapshot_with_source_check(report, workspace, safety, || Ok(()))
}

/// Publish the active snapshot only after a caller-owned source/configuration
/// check. A rejected candidate may remain in the content-addressed cache, but
/// cannot replace the previously active snapshot pointer.
pub fn compile_resource_snapshot_with_source_check(
    report: &ScanReport,
    workspace: &Workspace,
    safety: &SafetyPolicy,
    mut check_sources: impl FnMut() -> Result<()>,
) -> Result<CompiledSnapshotReport> {
    workspace.create(safety)?;
    let snapshots_dir = workspace.cache.join("snapshots");
    safety.assert_write_target(&snapshots_dir)?;
    fs::create_dir_all(&snapshots_dir)?;

    let (bytes, conflicting_tgi_count) = encode_snapshot(report)?;
    validate_snapshot_bytes(&bytes)?;

    let content_hash = blake3::hash(&bytes).to_hex().to_string();
    let path = snapshots_dir.join(format!("resource-map-{content_hash}.bin"));
    safety.assert_write_target(&path)?;
    let reused = if path.is_file() {
        let existing = fs::metadata(&path)?.len();
        if existing != bytes.len() as u64 {
            bail!(
                "snapshot cache collision at {}: existing size {}, expected {}",
                path.display(),
                existing,
                bytes.len()
            );
        }
        validate_snapshot(&path)?;
        true
    } else {
        atomic_write(&path, &bytes)?;
        false
    };

    let validation = validate_snapshot(&path)?;
    let report = CompiledSnapshotReport {
        path: path.clone(),
        content_hash,
        manifest_identity: compute_manifest_identity(report),
        source_count: validation.source_count as usize,
        resource_count: validation.resource_count as usize,
        unique_tgi_count: validation.unique_tgi_count as usize,
        conflicting_tgi_count,
        bytes: validation.bytes,
        reused,
    };

    let active = workspace.state.join("active-snapshot.json");
    safety.assert_write_target(&active)?;
    let active_bytes = serde_json::to_vec_pretty(&report)?;
    check_sources()?;
    write_if_changed(&active, &active_bytes)?;
    prune_snapshots(&snapshots_dir, &path, 4)?;
    Ok(report)
}

pub fn load_active_resource_snapshot(
    report: &ScanReport,
    workspace: &Workspace,
    safety: &SafetyPolicy,
) -> Result<Option<CompiledSnapshotReport>> {
    load_active_resource_snapshot_expected(
        &compute_manifest_identity(report),
        report.packages.len(),
        report.total_resources,
        workspace,
        safety,
    )
}

pub fn load_active_resource_snapshot_expected(
    manifest_identity: &str,
    source_count: usize,
    resource_count: usize,
    workspace: &Workspace,
    safety: &SafetyPolicy,
) -> Result<Option<CompiledSnapshotReport>> {
    let active = workspace.state.join("active-snapshot.json");
    let active_bytes = match fs::read(&active) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("read active snapshot metadata: {}", active.display()));
        }
    };
    let mut cached: CompiledSnapshotReport = serde_json::from_slice(&active_bytes)
        .with_context(|| format!("decode active snapshot metadata: {}", active.display()))?;
    if cached.manifest_identity != manifest_identity {
        return Ok(None);
    }

    // The metadata file is workspace-owned but still treat its path as
    // untrusted input. This blocks a modified JSON file from making the
    // launcher map an arbitrary file outside the accelerator cache.
    safety.assert_write_target(&cached.path)?;
    let expected_directory = workspace.cache.join("snapshots");
    if cached.path.parent() != Some(expected_directory.as_path()) || !cached.path.is_file() {
        return Ok(None);
    }

    // Full checksums and every record were validated before the immutable,
    // content-addressed file was installed. The warm path reads only the fixed
    // header and file metadata so unchanged launches do no O(resource-count)
    // snapshot work. `inspect-snapshot` remains the explicit deep validator.
    let validation = validate_snapshot_header(&cached.path)?;
    if validation.source_count != source_count as u64
        || validation.resource_count != resource_count as u64
        || validation.unique_tgi_count != cached.unique_tgi_count as u64
        || validation.bytes != cached.bytes
    {
        return Ok(None);
    }
    let expected_name = format!("resource-map-{}.bin", cached.content_hash);
    if cached.path.file_name().and_then(|name| name.to_str()) != Some(expected_name.as_str()) {
        return Ok(None);
    }
    cached.bytes = validation.bytes;
    cached.source_count = validation.source_count as usize;
    cached.resource_count = validation.resource_count as usize;
    cached.unique_tgi_count = validation.unique_tgi_count as usize;
    cached.reused = true;
    Ok(Some(cached))
}

fn validate_snapshot_header(path: &Path) -> Result<SnapshotValidation> {
    let mut file = File::open(path)
        .with_context(|| format!("open compiled resource snapshot: {}", path.display()))?;
    let len = file.metadata()?.len();
    let mut header = [0u8; SNAPSHOT_HEADER_SIZE];
    file.read_exact(&mut header)
        .with_context(|| format!("read compiled snapshot header: {}", path.display()))?;
    validate_snapshot_header_bytes(&header, len)
}

pub fn validate_snapshot(path: &Path) -> Result<SnapshotValidation> {
    let mut file = File::open(path)
        .with_context(|| format!("open compiled resource snapshot: {}", path.display()))?;
    let len = file.metadata()?.len();
    let mut bytes = Vec::with_capacity(usize::try_from(len).unwrap_or_default());
    file.read_to_end(&mut bytes)?;
    let mut validation = validate_snapshot_bytes(&bytes)?;
    validation.bytes = len;
    Ok(validation)
}

fn encode_snapshot(report: &ScanReport) -> Result<(Vec<u8>, usize)> {
    let source_count = report.packages.len();
    if source_count > u32::MAX as usize {
        bail!("too many source packages for compiled snapshot");
    }

    let mut string_table = Vec::<u8>::new();
    let mut source_path_ranges = Vec::<(u64, u32)>::with_capacity(source_count);
    for record in &report.packages {
        let path_bytes = encode_source_path(&record.canonical_path);
        let offset = string_table.len() as u64;
        let len = u32::try_from(path_bytes.len()).context("source path is too long")?;
        string_table.extend_from_slice(&path_bytes);
        source_path_ranges.push((offset, len));
    }

    let mut resources = Vec::<SnapshotResource<'_>>::with_capacity(report.total_resources);
    for (source_index, record) in report.packages.iter().enumerate() {
        let Some(package) = &record.package else {
            continue;
        };
        for entry in &package.entries {
            resources.push(SnapshotResource {
                key: entry.key,
                source_index: source_index as u32,
                source_load_sequence: record.load_sequence,
                entry,
            });
        }
    }
    resources.sort_unstable_by(compare_snapshot_resources);

    let mut chains = Vec::<SnapshotChain>::new();
    let mut conflicting_tgi_count = 0usize;
    let mut first = 0usize;
    while first < resources.len() {
        let key = resources[first].key;
        let mut end = first + 1;
        while end < resources.len() && resources[end].key == key {
            end += 1;
        }
        let count = end - first;
        if count > 1 {
            conflicting_tgi_count += 1;
        }
        chains.push(SnapshotChain {
            key,
            first_resource: first as u64,
            resource_count: u32::try_from(count).context("TGI chain is too large")?,
        });
        first = end;
    }

    let source_table_offset = SNAPSHOT_HEADER_SIZE as u64;
    let resource_table_offset = align_up(
        source_table_offset
            .checked_add((source_count * SNAPSHOT_SOURCE_RECORD_SIZE) as u64)
            .context("snapshot source table overflow")?,
        8,
    );
    let chain_table_offset = align_up(
        resource_table_offset
            .checked_add((resources.len() * SNAPSHOT_RESOURCE_RECORD_SIZE) as u64)
            .context("snapshot resource table overflow")?,
        8,
    );
    let string_table_offset = align_up(
        chain_table_offset
            .checked_add((chains.len() * SNAPSHOT_CHAIN_RECORD_SIZE) as u64)
            .context("snapshot chain table overflow")?,
        8,
    );
    let total_file_size = string_table_offset
        .checked_add(string_table.len() as u64)
        .context("snapshot file size overflow")?;
    let total_len = usize::try_from(total_file_size)
        .context("snapshot file does not fit memory address space")?;

    let mut bytes = vec![0u8; SNAPSHOT_HEADER_SIZE];
    bytes.reserve(total_len.saturating_sub(SNAPSHOT_HEADER_SIZE));

    pad_to(&mut bytes, source_table_offset as usize);
    for (record, (path_offset, path_len)) in report.packages.iter().zip(source_path_ranges) {
        write_source_record(&mut bytes, record, path_offset, path_len)?;
    }

    pad_to(&mut bytes, resource_table_offset as usize);
    for resource in &resources {
        write_resource_record(&mut bytes, resource)?;
    }

    pad_to(&mut bytes, chain_table_offset as usize);
    for chain in &chains {
        write_chain_record(&mut bytes, *chain)?;
    }

    pad_to(&mut bytes, string_table_offset as usize);
    bytes.extend_from_slice(&string_table);
    if bytes.len() != total_len {
        bail!(
            "internal snapshot size mismatch: encoded {}, planned {}",
            bytes.len(),
            total_len
        );
    }

    let checksum = blake3::hash(&bytes[SNAPSHOT_HEADER_SIZE..]);
    write_header(
        &mut bytes[..SNAPSHOT_HEADER_SIZE],
        source_count as u64,
        resources.len() as u64,
        chains.len() as u64,
        source_table_offset,
        resource_table_offset,
        chain_table_offset,
        string_table_offset,
        string_table.len() as u64,
        total_file_size,
        snapshot_flags(),
        &checksum.as_bytes()[..16],
    )?;
    Ok((bytes, conflicting_tgi_count))
}

fn compare_snapshot_resources(a: &SnapshotResource<'_>, b: &SnapshotResource<'_>) -> Ordering {
    a.key
        .cmp(&b.key)
        .then_with(|| a.source_load_sequence.cmp(&b.source_load_sequence))
        .then_with(|| a.entry.source_entry_index.cmp(&b.entry.source_entry_index))
}

fn write_source_record(
    output: &mut Vec<u8>,
    record: &PackageRecord,
    path_offset: u64,
    path_len: u32,
) -> Result<()> {
    let start = output.len();
    let mut flags = 0u32;
    if record.package.is_none() {
        flags |= SOURCE_FLAG_UNPARSED;
    }
    if record
        .package
        .as_ref()
        .map(|package| package.duplicate_keys_inside_package)
        .unwrap_or(false)
    {
        flags |= SOURCE_FLAG_DUPLICATE_TGI;
    }
    let fingerprint = blake3::hash(record.fingerprint.as_bytes());

    output.write_u64::<LittleEndian>(path_offset)?;
    output.write_u32::<LittleEndian>(path_len)?;
    output.write_i32::<LittleEndian>(record.priority)?;
    output.write_u32::<LittleEndian>(
        u32::try_from(record.rule_ordinal).context("Resource.cfg rule ordinal overflow")?,
    )?;
    output.write_u32::<LittleEndian>(flags)?;
    output.write_u64::<LittleEndian>(record.load_sequence)?;
    output.write_u64::<LittleEndian>(record.size_bytes)?;
    output.write_u64::<LittleEndian>(
        u64::try_from(record.modified_ns)
            .context("package modification time exceeds snapshot format")?,
    )?;
    output.extend_from_slice(&fingerprint.as_bytes()[..16]);
    debug_assert_eq!(output.len() - start, SNAPSHOT_SOURCE_RECORD_SIZE);
    Ok(())
}

fn write_resource_record(output: &mut Vec<u8>, resource: &SnapshotResource<'_>) -> Result<()> {
    let start = output.len();
    let entry = resource.entry;
    let flags = if entry.compression_type != 0 || entry.committed != 1 {
        RESOURCE_FLAG_EXTENDED_INDEX_ENTRY
    } else {
        0
    };
    output.write_u32::<LittleEndian>(resource.key.type_id)?;
    output.write_u32::<LittleEndian>(resource.key.group_id)?;
    output.write_u64::<LittleEndian>(resource.key.instance_id)?;
    output.write_u32::<LittleEndian>(resource.source_index)?;
    output.write_u32::<LittleEndian>(entry.source_entry_index)?;
    output.write_u32::<LittleEndian>(entry.source_offset)?;
    output.write_u32::<LittleEndian>(entry.stored_size)?;
    output.write_u32::<LittleEndian>(entry.uncompressed_size)?;
    output.write_u16::<LittleEndian>(entry.compression_type)?;
    output.write_u16::<LittleEndian>(entry.committed)?;
    output.write_u32::<LittleEndian>(flags)?;
    output.write_u32::<LittleEndian>(0)?;
    debug_assert_eq!(output.len() - start, SNAPSHOT_RESOURCE_RECORD_SIZE);
    Ok(())
}

fn write_chain_record(output: &mut Vec<u8>, chain: SnapshotChain) -> Result<()> {
    let start = output.len();
    output.write_u32::<LittleEndian>(chain.key.type_id)?;
    output.write_u32::<LittleEndian>(chain.key.group_id)?;
    output.write_u64::<LittleEndian>(chain.key.instance_id)?;
    output.write_u64::<LittleEndian>(chain.first_resource)?;
    output.write_u32::<LittleEndian>(chain.resource_count)?;
    output.write_u32::<LittleEndian>(0)?;
    debug_assert_eq!(output.len() - start, SNAPSHOT_CHAIN_RECORD_SIZE);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_header(
    header: &mut [u8],
    source_count: u64,
    resource_count: u64,
    chain_count: u64,
    source_table_offset: u64,
    resource_table_offset: u64,
    chain_table_offset: u64,
    string_table_offset: u64,
    string_table_size: u64,
    total_file_size: u64,
    flags: u32,
    checksum: &[u8],
) -> Result<()> {
    if header.len() != SNAPSHOT_HEADER_SIZE || checksum.len() != 16 {
        bail!("invalid snapshot header buffer");
    }
    let mut cursor = std::io::Cursor::new(header);
    cursor.write_all(SNAPSHOT_MAGIC)?;
    cursor.write_u32::<LittleEndian>(SNAPSHOT_VERSION)?;
    cursor.write_u32::<LittleEndian>(SNAPSHOT_HEADER_SIZE as u32)?;
    cursor.write_u32::<LittleEndian>(flags)?;
    cursor.write_u32::<LittleEndian>(0)?;
    cursor.write_u64::<LittleEndian>(source_count)?;
    cursor.write_u64::<LittleEndian>(resource_count)?;
    cursor.write_u64::<LittleEndian>(chain_count)?;
    cursor.write_u64::<LittleEndian>(source_table_offset)?;
    cursor.write_u64::<LittleEndian>(resource_table_offset)?;
    cursor.write_u64::<LittleEndian>(chain_table_offset)?;
    cursor.write_u64::<LittleEndian>(string_table_offset)?;
    cursor.write_u64::<LittleEndian>(string_table_size)?;
    cursor.write_u32::<LittleEndian>(SNAPSHOT_SOURCE_RECORD_SIZE as u32)?;
    cursor.write_u32::<LittleEndian>(SNAPSHOT_RESOURCE_RECORD_SIZE as u32)?;
    cursor.write_u32::<LittleEndian>(SNAPSHOT_CHAIN_RECORD_SIZE as u32)?;
    cursor.write_u32::<LittleEndian>(0)?;
    cursor.write_u64::<LittleEndian>(total_file_size)?;
    cursor.write_all(checksum)?;
    Ok(())
}

fn validate_snapshot_header_bytes(bytes: &[u8], file_size: u64) -> Result<SnapshotValidation> {
    if bytes.len() < SNAPSHOT_HEADER_SIZE {
        bail!("compiled resource snapshot is truncated");
    }
    if &bytes[..8] != SNAPSHOT_MAGIC {
        bail!("compiled resource snapshot has invalid magic");
    }
    let version = LittleEndian::read_u32(&bytes[8..12]);
    if version != SNAPSHOT_VERSION {
        bail!("unsupported compiled resource snapshot version {version}");
    }
    let header_size = LittleEndian::read_u32(&bytes[12..16]) as usize;
    if header_size != SNAPSHOT_HEADER_SIZE {
        bail!("unexpected compiled resource snapshot header size {header_size}");
    }
    let flags = LittleEndian::read_u32(&bytes[16..20]);
    if flags & SNAPSHOT_FLAG_EXACT_CHAINS == 0 {
        bail!("compiled resource snapshot does not preserve exact TGI chains");
    }
    let path_encoding = flags & (SNAPSHOT_FLAG_PATHS_UTF16LE | SNAPSHOT_FLAG_PATHS_UTF8);
    if path_encoding != SNAPSHOT_FLAG_PATHS_UTF16LE && path_encoding != SNAPSHOT_FLAG_PATHS_UTF8 {
        bail!("compiled resource snapshot has invalid source-path encoding flags");
    }

    let source_count = LittleEndian::read_u64(&bytes[24..32]);
    let resource_count = LittleEndian::read_u64(&bytes[32..40]);
    let chain_count = LittleEndian::read_u64(&bytes[40..48]);
    let source_offset = LittleEndian::read_u64(&bytes[48..56]);
    let resource_offset = LittleEndian::read_u64(&bytes[56..64]);
    let chain_offset = LittleEndian::read_u64(&bytes[64..72]);
    let string_offset = LittleEndian::read_u64(&bytes[72..80]);
    let string_size = LittleEndian::read_u64(&bytes[80..88]);
    let source_record_size = LittleEndian::read_u32(&bytes[88..92]) as u64;
    let resource_record_size = LittleEndian::read_u32(&bytes[92..96]) as u64;
    let chain_record_size = LittleEndian::read_u32(&bytes[96..100]) as u64;
    let total_size = LittleEndian::read_u64(&bytes[104..112]);

    if source_record_size != SNAPSHOT_SOURCE_RECORD_SIZE as u64
        || resource_record_size != SNAPSHOT_RESOURCE_RECORD_SIZE as u64
        || chain_record_size != SNAPSHOT_CHAIN_RECORD_SIZE as u64
    {
        bail!("compiled resource snapshot record size mismatch");
    }
    if total_size != file_size {
        bail!("compiled resource snapshot size mismatch: header {total_size}, actual {file_size}");
    }
    validate_table_range(
        "source",
        source_offset,
        source_count,
        source_record_size,
        file_size,
    )?;
    validate_table_range(
        "resource",
        resource_offset,
        resource_count,
        resource_record_size,
        file_size,
    )?;
    validate_table_range(
        "chain",
        chain_offset,
        chain_count,
        chain_record_size,
        file_size,
    )?;
    let source_end = source_count
        .checked_mul(source_record_size)
        .and_then(|size| source_offset.checked_add(size))
        .context("snapshot source table range overflow")?;
    let resource_end = resource_count
        .checked_mul(resource_record_size)
        .and_then(|size| resource_offset.checked_add(size))
        .context("snapshot resource table range overflow")?;
    let chain_end = chain_count
        .checked_mul(chain_record_size)
        .and_then(|size| chain_offset.checked_add(size))
        .context("snapshot chain table range overflow")?;
    if source_end > resource_offset || resource_end > chain_offset || chain_end > string_offset {
        bail!("compiled resource snapshot tables overlap or are out of order");
    }
    let string_end = string_offset
        .checked_add(string_size)
        .context("snapshot string table overflow")?;
    if string_end != total_size {
        bail!("compiled resource snapshot string table is not terminal");
    }
    Ok(SnapshotValidation {
        source_count,
        resource_count,
        unique_tgi_count: chain_count,
        bytes: file_size,
    })
}

fn validate_snapshot_bytes(bytes: &[u8]) -> Result<SnapshotValidation> {
    let header_validation = validate_snapshot_header_bytes(bytes, bytes.len() as u64)?;
    let source_count = header_validation.source_count;
    let resource_count = header_validation.resource_count;
    let chain_count = header_validation.unique_tgi_count;
    let source_offset = LittleEndian::read_u64(&bytes[48..56]);
    let resource_offset = LittleEndian::read_u64(&bytes[56..64]);
    let chain_offset = LittleEndian::read_u64(&bytes[64..72]);
    let string_size = LittleEndian::read_u64(&bytes[80..88]);

    let checksum = blake3::hash(&bytes[SNAPSHOT_HEADER_SIZE..]);
    if bytes[112..128] != checksum.as_bytes()[..16] {
        bail!("compiled resource snapshot checksum mismatch");
    }

    let flags = LittleEndian::read_u32(&bytes[16..20]);
    validate_sources(bytes, source_count, source_offset, string_size, flags)?;
    validate_resources(bytes, source_count, resource_count, resource_offset)?;
    validate_chains(
        bytes,
        resource_count,
        chain_count,
        chain_offset,
        resource_offset,
    )?;

    Ok(SnapshotValidation {
        source_count,
        resource_count,
        unique_tgi_count: chain_count,
        bytes: bytes.len() as u64,
    })
}

fn validate_sources(
    bytes: &[u8],
    source_count: u64,
    source_offset: u64,
    string_size: u64,
    flags: u32,
) -> Result<()> {
    for index in 0..source_count {
        let offset = record_offset(source_offset, index, SNAPSHOT_SOURCE_RECORD_SIZE)?;
        let path_offset = LittleEndian::read_u64(&bytes[offset..offset + 8]);
        let path_len = LittleEndian::read_u32(&bytes[offset + 8..offset + 12]) as u64;
        let path_end = path_offset
            .checked_add(path_len)
            .context("snapshot path range overflow")?;
        if path_end > string_size {
            bail!("snapshot source path points outside string table");
        }
        if flags & SNAPSHOT_FLAG_PATHS_UTF16LE != 0 && (path_offset % 2 != 0 || path_len % 2 != 0) {
            bail!("snapshot UTF-16 source path is not code-unit aligned");
        }
    }
    Ok(())
}

fn validate_resources(
    bytes: &[u8],
    source_count: u64,
    resource_count: u64,
    resource_offset: u64,
) -> Result<()> {
    let mut previous_key: Option<ResourceKey> = None;
    let mut previous_source = 0u32;
    let mut previous_entry = 0u32;
    for index in 0..resource_count {
        let offset = record_offset(resource_offset, index, SNAPSHOT_RESOURCE_RECORD_SIZE)?;
        let key = ResourceKey {
            type_id: LittleEndian::read_u32(&bytes[offset..offset + 4]),
            group_id: LittleEndian::read_u32(&bytes[offset + 4..offset + 8]),
            instance_id: LittleEndian::read_u64(&bytes[offset + 8..offset + 16]),
        };
        let source_index = LittleEndian::read_u32(&bytes[offset + 16..offset + 20]);
        let source_entry_index = LittleEndian::read_u32(&bytes[offset + 20..offset + 24]);
        if source_index as u64 >= source_count {
            bail!("snapshot resource references invalid source index {source_index}");
        }
        if let Some(previous) = previous_key {
            if previous > key {
                bail!("snapshot resource table is not sorted by TGI");
            }
            if previous == key
                && (source_index < previous_source
                    || (source_index == previous_source && source_entry_index < previous_entry))
            {
                bail!("snapshot override chain is not sorted weakest-to-strongest");
            }
        }
        previous_key = Some(key);
        previous_source = source_index;
        previous_entry = source_entry_index;
    }
    Ok(())
}

fn validate_chains(
    bytes: &[u8],
    resource_count: u64,
    chain_count: u64,
    chain_offset: u64,
    resource_offset: u64,
) -> Result<()> {
    let mut next_expected = 0u64;
    let mut previous: Option<ResourceKey> = None;
    for index in 0..chain_count {
        let offset = record_offset(chain_offset, index, SNAPSHOT_CHAIN_RECORD_SIZE)?;
        let key = ResourceKey {
            type_id: LittleEndian::read_u32(&bytes[offset..offset + 4]),
            group_id: LittleEndian::read_u32(&bytes[offset + 4..offset + 8]),
            instance_id: LittleEndian::read_u64(&bytes[offset + 8..offset + 16]),
        };
        if previous.map(|value| value >= key).unwrap_or(false) {
            bail!("snapshot TGI chain table is not strictly sorted");
        }
        previous = Some(key);
        let first_resource = LittleEndian::read_u64(&bytes[offset + 16..offset + 24]);
        let count = LittleEndian::read_u32(&bytes[offset + 24..offset + 28]) as u64;
        if count == 0 || first_resource != next_expected {
            bail!("snapshot TGI chain table has a gap or empty chain");
        }
        let end = first_resource
            .checked_add(count)
            .context("snapshot TGI chain range overflow")?;
        if end > resource_count {
            bail!("snapshot TGI chain points outside resource table");
        }
        let resource_record = record_offset(
            resource_offset,
            first_resource,
            SNAPSHOT_RESOURCE_RECORD_SIZE,
        )?;
        let resource_key = ResourceKey {
            type_id: LittleEndian::read_u32(&bytes[resource_record..resource_record + 4]),
            group_id: LittleEndian::read_u32(&bytes[resource_record + 4..resource_record + 8]),
            instance_id: LittleEndian::read_u64(&bytes[resource_record + 8..resource_record + 16]),
        };
        if resource_key != key {
            bail!("snapshot TGI chain key does not match its first resource");
        }
        let last_resource_record =
            record_offset(resource_offset, end - 1, SNAPSHOT_RESOURCE_RECORD_SIZE)?;
        let last_resource_key = ResourceKey {
            type_id: LittleEndian::read_u32(&bytes[last_resource_record..last_resource_record + 4]),
            group_id: LittleEndian::read_u32(
                &bytes[last_resource_record + 4..last_resource_record + 8],
            ),
            instance_id: LittleEndian::read_u64(
                &bytes[last_resource_record + 8..last_resource_record + 16],
            ),
        };
        if last_resource_key != key {
            bail!("snapshot TGI chain spans resources with different keys");
        }
        next_expected = end;
    }
    if next_expected != resource_count {
        bail!("snapshot TGI chains do not cover every resource");
    }
    Ok(())
}

fn validate_table_range(
    name: &str,
    offset: u64,
    count: u64,
    record_size: u64,
    file_size: u64,
) -> Result<()> {
    if offset < SNAPSHOT_HEADER_SIZE as u64 || offset % 8 != 0 {
        bail!("snapshot {name} table has invalid alignment or offset");
    }
    let end = count
        .checked_mul(record_size)
        .and_then(|size| offset.checked_add(size))
        .context("snapshot table range overflow")?;
    if end > file_size {
        bail!("snapshot {name} table points outside file");
    }
    Ok(())
}

fn record_offset(base: u64, index: u64, record_size: usize) -> Result<usize> {
    let offset = index
        .checked_mul(record_size as u64)
        .and_then(|value| base.checked_add(value))
        .context("snapshot record offset overflow")?;
    usize::try_from(offset).context("snapshot record offset does not fit memory address space")
}

pub fn compute_manifest_identity(report: &ScanReport) -> String {
    let mut identity = ManifestIdentityHasher::new(report.packages.len(), report.total_resources);
    for record in &report.packages {
        let path = record.canonical_path.to_string_lossy();
        identity.add_package(
            path.as_ref(),
            record.priority,
            record.rule_ordinal as u64,
            record.load_sequence,
            record.size_bytes,
            record.modified_ns,
            &record.integrity_token,
            &record.fingerprint,
            &record.safety_class,
            record.parse_error.as_deref(),
        );
    }
    identity.finish()
}

fn prune_snapshots(directory: &Path, active: &Path, retain: usize) -> Result<()> {
    let mut files = fs::read_dir(directory)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path != active
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(|name| name.starts_with("resource-map-") && name.ends_with(".bin"))
                    .unwrap_or(false)
        })
        .collect::<Vec<_>>();
    files.sort_by_key(|path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    let remove_count = files.len().saturating_sub(retain.saturating_sub(1));
    for path in files.into_iter().take(remove_count) {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

#[cfg(windows)]
fn snapshot_flags() -> u32 {
    SNAPSHOT_FLAG_EXACT_CHAINS | SNAPSHOT_FLAG_PATHS_UTF16LE
}

#[cfg(not(windows))]
fn snapshot_flags() -> u32 {
    SNAPSHOT_FLAG_EXACT_CHAINS | SNAPSHOT_FLAG_PATHS_UTF8
}

#[cfg(windows)]
fn encode_source_path(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;

    let mut bytes = Vec::new();
    for code_unit in path.as_os_str().encode_wide() {
        bytes.extend_from_slice(&code_unit.to_le_bytes());
    }
    bytes
}

#[cfg(not(windows))]
fn encode_source_path(path: &Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

fn pad_to(bytes: &mut Vec<u8>, offset: usize) {
    if bytes.len() < offset {
        bytes.resize(offset, 0);
    }
}

fn align_up(value: u64, alignment: u64) -> u64 {
    (value + alignment - 1) & !(alignment - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbpf::{DbpfHeader, DbpfPackage};
    use crate::scanner::PackageRecord;

    fn package_record(sequence: u64, key: ResourceKey) -> PackageRecord {
        let path = PathBuf::from(format!("C:/Mods/{sequence}.package"));
        PackageRecord {
            canonical_path: path.clone(),
            relative_path: PathBuf::from(format!("{sequence}.package")),
            priority: 500,
            rule_ordinal: 0,
            load_sequence: sequence,
            size_bytes: 512,
            modified_ns: sequence as u128,
            integrity_token: format!("blake3:{sequence}"),
            fingerprint: format!("v6:strict-layout:{sequence}"),
            package: Some(DbpfPackage {
                path,
                header: DbpfHeader {
                    major: 2,
                    minor: 1,
                    index_count: 1,
                    index_offset: 96,
                    index_size: 36,
                },
                index_flags: 0,
                entries: vec![ResourceEntry {
                    key,
                    source_offset: 132,
                    stored_size: 32,
                    uncompressed_size: 64,
                    compression_type: 0x5A42,
                    committed: 1,
                    source_entry_index: 0,
                }],
                index_hash: format!("index-{sequence}"),
                duplicate_keys_inside_package: false,
            }),
            parse_error: None,
            safety_class: "merge-safe".into(),
            cache_hit: false,
        }
    }

    #[test]
    fn snapshot_preserves_complete_conflict_chains() -> Result<()> {
        let duplicate = ResourceKey {
            type_id: 1,
            group_id: 2,
            instance_id: 3,
        };
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![package_record(0, duplicate), package_record(1, duplicate)],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let (bytes, conflicts) = encode_snapshot(&report)?;
        let validation = validate_snapshot_bytes(&bytes)?;
        assert_eq!(conflicts, 1);
        assert_eq!(validation.source_count, 2);
        assert_eq!(validation.resource_count, 2);
        assert_eq!(validation.unique_tgi_count, 1);
        Ok(())
    }

    #[test]
    fn snapshot_checksum_rejects_mutation() -> Result<()> {
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![package_record(
                0,
                ResourceKey {
                    type_id: 7,
                    group_id: 8,
                    instance_id: 9,
                },
            )],
            parsed_count: 1,
            passthrough_count: 0,
            total_resources: 1,
            cache_hit_count: 0,
        };
        let (mut bytes, _) = encode_snapshot(&report)?;
        let last = bytes.len() - 1;
        bytes[last] ^= 0x80;
        assert!(validate_snapshot_bytes(&bytes).is_err());
        Ok(())
    }
}
