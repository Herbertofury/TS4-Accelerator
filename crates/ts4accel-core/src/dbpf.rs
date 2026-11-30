use anyhow::{bail, Context, Result};
use byteorder::{ByteOrder, LittleEndian, WriteBytesExt};
use memmap2::Mmap;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const DBPF_HEADER_SIZE: usize = 96;
pub const DBPF_INDEX_VERSION: u32 = 3;
pub const ENTRY_EXTENDED_BIT: u32 = 0x8000_0000;
pub const ENTRY_SIZE_NO_CONSTANTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct ResourceKey {
    pub type_id: u32,
    pub group_id: u32,
    pub instance_id: u64,
}

impl ResourceKey {
    pub fn display_hex(&self) -> String {
        format!(
            "{:08X}-{:08X}-{:016X}",
            self.type_id, self.group_id, self.instance_id
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbpfHeader {
    pub major: u32,
    pub minor: u32,
    pub index_count: u32,
    pub index_offset: u64,
    pub index_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceEntry {
    pub key: ResourceKey,
    pub source_offset: u32,
    pub stored_size: u32,
    pub uncompressed_size: u32,
    pub compression_type: u16,
    pub committed: u16,
    pub source_entry_index: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbpfPackage {
    pub path: PathBuf,
    pub header: DbpfHeader,
    pub index_flags: u32,
    pub entries: Vec<ResourceEntry>,
    pub index_hash: String,
    pub duplicate_keys_inside_package: bool,
}

#[derive(Debug, Clone)]
pub struct ShardInput<'a> {
    pub package_path: &'a Path,
    pub entry: &'a ResourceEntry,
}

impl DbpfPackage {
    /// Parses only the 96-byte DBPF header and declared index range.
    /// Resource payload pages are never mapped or read during discovery.
    pub fn parse(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let mut file =
            File::open(path).with_context(|| format!("open DBPF read-only: {}", path.display()))?;
        let file_len = file
            .metadata()
            .with_context(|| format!("read DBPF metadata: {}", path.display()))?
            .len();

        let mut header_bytes = [0u8; DBPF_HEADER_SIZE];
        file.read_exact(&mut header_bytes)
            .with_context(|| format!("read DBPF header: {}", path.display()))?;
        let header = parse_header(path, &header_bytes, file_len)?;

        anyhow::ensure!(
            header.index_size >= 4,
            "{} DBPF index is truncated",
            path.display()
        );
        file.seek(SeekFrom::Start(header.index_offset))
            .with_context(|| format!("seek DBPF index: {}", path.display()))?;
        let mut flags_bytes = [0u8; 4];
        file.read_exact(&mut flags_bytes)
            .with_context(|| format!("read DBPF index flags: {}", path.display()))?;
        let index_flags = LittleEndian::read_u32(&flags_bytes);
        validate_index_size_bounds(path, &header, index_flags)?;

        let index_size = usize::try_from(header.index_size)
            .context("DBPF index size does not fit memory address space")?;
        let mut index = vec![0u8; index_size];
        index[..4].copy_from_slice(&flags_bytes);
        file.read_exact(&mut index[4..])
            .with_context(|| format!("read DBPF index: {}", path.display()))?;

        parse_header_and_index(path.to_path_buf(), header, &index, file_len)
    }

    pub fn parse_bytes(path: PathBuf, bytes: &[u8]) -> Result<Self> {
        if bytes.len() < DBPF_HEADER_SIZE {
            bail!("{} is too small to be DBPF", path.display());
        }
        let header = parse_header(&path, &bytes[..DBPF_HEADER_SIZE], bytes.len() as u64)?;
        let end = header
            .index_offset
            .checked_add(header.index_size as u64)
            .context("DBPF index range overflow")?;
        let index_start = usize::try_from(header.index_offset)
            .context("DBPF index offset does not fit memory address space")?;
        let index_end =
            usize::try_from(end).context("DBPF index end does not fit memory address space")?;
        let index = bytes
            .get(index_start..index_end)
            .context("DBPF index range is outside byte buffer")?;
        parse_header_and_index(path, header, index, bytes.len() as u64)
    }
}

fn parse_header(path: &Path, bytes: &[u8], file_len: u64) -> Result<DbpfHeader> {
    if bytes.len() < DBPF_HEADER_SIZE {
        bail!("{} is too small to be DBPF", path.display());
    }
    if &bytes[0..4] != b"DBPF" {
        bail!("{} does not start with DBPF", path.display());
    }

    let major = le_u32(bytes, 4)?;
    let minor = le_u32(bytes, 8)?;
    if major != 2 || minor != 1 {
        bail!(
            "{} has unsupported DBPF version {}.{}",
            path.display(),
            major,
            minor
        );
    }

    let index_count = le_u32(bytes, 36)?;
    let short_offset = le_u32(bytes, 40)?;
    let index_size = le_u32(bytes, 44)?;
    let index_version = le_u32(bytes, 60)?;
    let long_offset = le_u64(bytes, 64)?;
    if index_version != DBPF_INDEX_VERSION {
        bail!(
            "{} has unsupported index version {}",
            path.display(),
            index_version
        );
    }
    let index_offset = if short_offset == 0 {
        long_offset
    } else {
        short_offset as u64
    };
    if index_offset < DBPF_HEADER_SIZE as u64 {
        bail!("{} DBPF index overlaps the header", path.display());
    }
    let end = index_offset
        .checked_add(index_size as u64)
        .context("DBPF index range overflow")?;
    if end > file_len {
        bail!("{} DBPF index is outside file bounds", path.display());
    }

    Ok(DbpfHeader {
        major,
        minor,
        index_count,
        index_offset,
        index_size,
    })
}

pub(crate) fn parse_header_for_index(
    path: &Path,
    bytes: &[u8],
    file_len: u64,
) -> Result<DbpfHeader> {
    parse_header(path, bytes, file_len)
}

pub(crate) fn validate_index_size_bounds(
    path: &Path,
    header: &DbpfHeader,
    index_flags: u32,
) -> Result<()> {
    if index_flags & !0x7 != 0 {
        bail!(
            "{} has unsupported DBPF index flags 0x{:08X}",
            path.display(),
            index_flags
        );
    }
    let constant_count = (index_flags & 0x7).count_ones() as usize;
    let prefix_size = 4usize
        .checked_add(constant_count * 4)
        .context("DBPF index prefix size overflow")?;
    let minimum_entry_size = 28usize
        .checked_sub(constant_count * 4)
        .context("invalid DBPF index constant flags")?;
    let maximum_entry_size = ENTRY_SIZE_NO_CONSTANTS
        .checked_sub(constant_count * 4)
        .context("invalid DBPF index constant flags")?;
    let count = usize::try_from(header.index_count)
        .context("DBPF index count does not fit memory address space")?;
    let minimum_size = prefix_size
        .checked_add(
            count
                .checked_mul(minimum_entry_size)
                .context("DBPF minimum index size overflow")?,
        )
        .context("DBPF minimum index size overflow")?;
    let maximum_size = prefix_size
        .checked_add(
            count
                .checked_mul(maximum_entry_size)
                .context("DBPF maximum index size overflow")?,
        )
        .context("DBPF maximum index size overflow")?;
    let actual_size = usize::try_from(header.index_size)
        .context("DBPF index size does not fit memory address space")?;
    anyhow::ensure!(
        actual_size >= minimum_size
            && actual_size <= maximum_size
            && (actual_size - minimum_size) % 4 == 0,
        "{} DBPF index size {} is impossible for {} entries and flags 0x{:08X} (expected {}..={})",
        path.display(),
        actual_size,
        header.index_count,
        index_flags,
        minimum_size,
        maximum_size,
    );
    Ok(())
}

fn parse_header_and_index(
    path: PathBuf,
    header: DbpfHeader,
    index: &[u8],
    file_len: u64,
) -> Result<DbpfPackage> {
    if index.len() != header.index_size as usize || index.len() < 4 {
        bail!("{} DBPF index is truncated", path.display());
    }
    let index_flags = LittleEndian::read_u32(&index[0..4]);
    validate_index_size_bounds(&path, &header, index_flags)?;

    let constant_count = (index_flags & 0x7).count_ones() as usize;
    let minimum_entry_size = 28usize
        .checked_sub(constant_count * 4)
        .context("invalid DBPF index constant flags")?;
    let minimum_index_size = 4usize
        .checked_add(constant_count * 4)
        .and_then(|value| {
            value.checked_add((header.index_count as usize).checked_mul(minimum_entry_size)?)
        })
        .context("DBPF index size overflow")?;
    if minimum_index_size > index.len() {
        bail!(
            "{} DBPF index cannot contain {} declared entries",
            path.display(),
            header.index_count
        );
    }

    let mut cursor = 4usize;
    let constant_type = if index_flags & 0x1 != 0 {
        Some(read_index_u32(index, &mut cursor)?)
    } else {
        None
    };
    let constant_group = if index_flags & 0x2 != 0 {
        Some(read_index_u32(index, &mut cursor)?)
    } else {
        None
    };
    let constant_instance_hi = if index_flags & 0x4 != 0 {
        Some(read_index_u32(index, &mut cursor)?)
    } else {
        None
    };

    let mut entries = Vec::with_capacity(header.index_count as usize);
    let mut seen = HashSet::with_capacity(header.index_count as usize);
    let mut duplicate_keys_inside_package = false;

    for source_entry_index in 0..header.index_count {
        let type_id = match constant_type {
            Some(value) => value,
            None => read_index_u32(index, &mut cursor)?,
        };
        let group_id = match constant_group {
            Some(value) => value,
            None => read_index_u32(index, &mut cursor)?,
        };
        let instance_hi = match constant_instance_hi {
            Some(value) => value,
            None => read_index_u32(index, &mut cursor)?,
        };
        let instance_lo = read_index_u32(index, &mut cursor)?;
        let source_offset = read_index_u32(index, &mut cursor)?;
        let compressed_field = read_index_u32(index, &mut cursor)?;
        let extended = compressed_field & ENTRY_EXTENDED_BIT != 0;
        let stored_size = compressed_field & !ENTRY_EXTENDED_BIT;
        let uncompressed_size = read_index_u32(index, &mut cursor)?;
        let (compression_type, committed) = if extended {
            (
                read_index_u16(index, &mut cursor)?,
                read_index_u16(index, &mut cursor)?,
            )
        } else {
            (0u16, 1u16)
        };

        let data_end = (source_offset as u64)
            .checked_add(stored_size as u64)
            .context("resource range overflow")?;
        if data_end > file_len {
            bail!(
                "{} resource {} points outside file (offset {}, size {})",
                path.display(),
                source_entry_index,
                source_offset,
                stored_size
            );
        }
        if compression_type == 0 && stored_size != uncompressed_size {
            bail!(
                "{} resource {} is marked uncompressed but stored size {} differs from uncompressed size {}",
                path.display(),
                source_entry_index,
                stored_size,
                uncompressed_size
            );
        }

        let key = ResourceKey {
            type_id,
            group_id,
            instance_id: ((instance_hi as u64) << 32) | instance_lo as u64,
        };
        if !seen.insert(key) {
            duplicate_keys_inside_package = true;
        }
        entries.push(ResourceEntry {
            key,
            source_offset,
            stored_size,
            uncompressed_size,
            compression_type,
            committed,
            source_entry_index,
        });
    }

    if cursor != index.len() {
        bail!(
            "{} DBPF index length does not exactly match its declared entries (parsed {}, declared {})",
            path.display(),
            cursor,
            index.len()
        );
    }
    validate_resource_layout(&path, &header, &entries)?;

    let index_hash = blake3::hash(index).to_hex().to_string();
    Ok(DbpfPackage {
        path,
        header,
        index_flags,
        entries,
        index_hash,
        duplicate_keys_inside_package,
    })
}

fn validate_resource_layout(
    path: &Path,
    header: &DbpfHeader,
    entries: &[ResourceEntry],
) -> Result<()> {
    let index_start = header.index_offset;
    let index_end = index_start
        .checked_add(header.index_size as u64)
        .context("DBPF index range overflow")?;
    let mut ranges = Vec::with_capacity(entries.len());

    for entry in entries {
        if entry.stored_size == 0 {
            continue;
        }
        let start = entry.source_offset as u64;
        let end = start
            .checked_add(entry.stored_size as u64)
            .context("resource range overflow")?;
        if start < DBPF_HEADER_SIZE as u64 {
            bail!(
                "{} resource {} payload overlaps the DBPF header",
                path.display(),
                entry.source_entry_index
            );
        }
        if start < index_end && index_start < end {
            bail!(
                "{} resource {} payload overlaps the DBPF index",
                path.display(),
                entry.source_entry_index
            );
        }
        ranges.push((start, end, entry.source_entry_index));
    }

    ranges.sort_unstable_by_key(|range| (range.0, range.1, range.2));
    for pair in ranges.windows(2) {
        let previous = pair[0];
        let current = pair[1];
        if current.0 < previous.1 && (current.0 != previous.0 || current.1 != previous.1) {
            bail!(
                "{} resource payloads partially overlap (entries {} and {})",
                path.display(),
                previous.2,
                current.2
            );
        }
    }
    Ok(())
}

fn shard_index_flags(resources: &[ShardInput<'_>]) -> u32 {
    let Some(first) = resources.first() else {
        return 0;
    };
    let first_key = first.entry.key;
    let same_type = resources
        .iter()
        .all(|item| item.entry.key.type_id == first_key.type_id);
    let same_group = resources
        .iter()
        .all(|item| item.entry.key.group_id == first_key.group_id);
    let same_instance_hi = resources
        .iter()
        .all(|item| (item.entry.key.instance_id >> 32) == (first_key.instance_id >> 32));
    (u32::from(same_type)) | (u32::from(same_group) << 1) | (u32::from(same_instance_hi) << 2)
}

fn shard_index_size(resources: &[ShardInput<'_>], index_flags: u32) -> Result<usize> {
    let constant_count = (index_flags & 0x7).count_ones() as usize;
    let prefix_size = 4usize
        .checked_add(constant_count * 4)
        .context("index prefix size overflow")?;
    let entry_size = ENTRY_SIZE_NO_CONSTANTS
        .checked_sub(constant_count * 4)
        .context("invalid DBPF constant-field layout")?;
    prefix_size
        .checked_add(
            resources
                .len()
                .checked_mul(entry_size)
                .context("index size overflow")?,
        )
        .context("index size overflow")
}

struct ShardLayout {
    index_flags: u32,
    index_size: u32,
    resource_count: u32,
    index_end: u64,
    payload_start: u64,
    resource_offsets: Vec<u32>,
    final_len: u64,
}

fn shard_layout(resources: &[ShardInput<'_>]) -> Result<ShardLayout> {
    let index_flags = shard_index_flags(resources);
    let index_size = shard_index_size(resources, index_flags)?;
    let index_offset = DBPF_HEADER_SIZE as u64;
    let index_end = index_offset
        .checked_add(u64::try_from(index_size).context("index size exceeds u64")?)
        .context("index end overflow")?;
    let payload_start = checked_align_up(index_end, 16)?;

    let mut resource_offsets = Vec::with_capacity(resources.len());
    let mut next_offset = payload_start;
    for item in resources {
        if item.entry.stored_size & ENTRY_EXTENDED_BIT != 0 {
            bail!("resource stored size exceeds DBPF 31-bit field");
        }
        if next_offset > u32::MAX as u64 {
            bail!("shard resource offset exceeds DBPF 32-bit limit");
        }
        resource_offsets.push(next_offset as u32);
        next_offset = next_offset
            .checked_add(item.entry.stored_size as u64)
            .context("shard size overflow")?;
        next_offset = checked_align_up(next_offset, 4)?;
    }
    if next_offset > u32::MAX as u64 {
        bail!("shard exceeds DBPF 4 GiB address limit");
    }

    Ok(ShardLayout {
        index_flags,
        index_size: u32::try_from(index_size).context("DBPF index exceeds 32-bit size")?,
        resource_count: u32::try_from(resources.len())
            .context("too many resources for DBPF index")?,
        index_end,
        payload_start,
        resource_offsets,
        final_len: next_offset,
    })
}

/// Counts bytes accepted by the buffered writer without flushing or seeking.
/// A failed write cannot reach installation; successful short writes are counted exactly.
struct LogicalWriter<W> {
    inner: W,
    position: u64,
}

impl<W: Write> Write for LogicalWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let amount = u64::try_from(buf.len())
            .map_err(|_| std::io::Error::other("logical write length exceeds u64"))?;
        self.position
            .checked_add(amount)
            .ok_or_else(|| std::io::Error::other("logical writer position overflow"))?;
        let written = self.inner.write(buf)?;
        self.position += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

pub fn write_front_indexed_shard(output: &Path, resources: &[ShardInput<'_>]) -> Result<u64> {
    let output_parent = output.parent().context("shard output has no parent")?;
    std::fs::create_dir_all(output_parent)?;
    let layout = shard_layout(resources)?;
    let temp = output.with_extension("package.tmp");
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temp)
        .with_context(|| format!("create shard temp: {}", temp.display()))?;
    let mut writer = LogicalWriter {
        inner: BufWriter::with_capacity(4 * 1024 * 1024, file),
        position: 0,
    };
    emit_front_indexed_shard(&mut writer, resources, &layout)?;
    writer.flush()?;
    verify_shard_length(writer.inner.get_ref().metadata()?.len(), layout.final_len)?;
    writer.inner.get_ref().sync_all()?;
    drop(writer);
    std::fs::rename(&temp, output)
        .with_context(|| format!("atomically install shard {}", output.display()))?;
    Ok(layout.final_len)
}

fn verify_shard_length(physical_len: u64, expected_len: u64) -> Result<()> {
    anyhow::ensure!(
        physical_len == expected_len,
        "physical shard length mismatch: {physical_len} != {expected_len}"
    );
    Ok(())
}

fn emit_front_indexed_shard<W: Write>(
    mut writer: &mut LogicalWriter<W>,
    resources: &[ShardInput<'_>],
    layout: &ShardLayout,
) -> Result<()> {
    let index_flags = layout.index_flags;
    let resource_offsets = &layout.resource_offsets;
    let payload_start = layout.payload_start;
    write_header(
        &mut writer,
        layout.resource_count,
        DBPF_HEADER_SIZE as u64,
        layout.index_size,
    )?;
    writer.write_u32::<byteorder::LittleEndian>(index_flags)?;
    if let Some(first) = resources.first() {
        let key = first.entry.key;
        if index_flags & 0x1 != 0 {
            writer.write_u32::<byteorder::LittleEndian>(key.type_id)?;
        }
        if index_flags & 0x2 != 0 {
            writer.write_u32::<byteorder::LittleEndian>(key.group_id)?;
        }
        if index_flags & 0x4 != 0 {
            writer.write_u32::<byteorder::LittleEndian>((key.instance_id >> 32) as u32)?;
        }
    }
    for (item, offset) in resources.iter().zip(resource_offsets.iter().copied()) {
        let key = item.entry.key;
        if index_flags & 0x1 == 0 {
            writer.write_u32::<byteorder::LittleEndian>(key.type_id)?;
        }
        if index_flags & 0x2 == 0 {
            writer.write_u32::<byteorder::LittleEndian>(key.group_id)?;
        }
        if index_flags & 0x4 == 0 {
            writer.write_u32::<byteorder::LittleEndian>((key.instance_id >> 32) as u32)?;
        }
        writer.write_u32::<byteorder::LittleEndian>(key.instance_id as u32)?;
        writer.write_u32::<byteorder::LittleEndian>(offset)?;
        writer.write_u32::<byteorder::LittleEndian>(item.entry.stored_size | ENTRY_EXTENDED_BIT)?;
        writer.write_u32::<byteorder::LittleEndian>(item.entry.uncompressed_size)?;
        writer.write_u16::<byteorder::LittleEndian>(item.entry.compression_type)?;
        writer.write_u16::<byteorder::LittleEndian>(item.entry.committed)?;
    }

    let current = writer.position;
    if current != layout.index_end {
        bail!(
            "front index length mismatch: {current} != {}",
            layout.index_end
        );
    }
    write_zeros(&mut writer, (payload_start - current) as usize)?;

    let mut mapped_path: Option<PathBuf> = None;
    let mut mapped_source: Option<Mmap> = None;
    for (item, expected_offset) in resources.iter().zip(resource_offsets.iter().copied()) {
        let position = writer.position;
        if position != expected_offset as u64 {
            bail!("internal shard offset mismatch: {position} != {expected_offset}");
        }
        if mapped_path.as_deref() != Some(item.package_path) {
            let file = File::open(item.package_path).with_context(|| {
                format!(
                    "open source package read-only: {}",
                    item.package_path.display()
                )
            })?;
            mapped_source =
                Some(unsafe { Mmap::map(&file) }.with_context(|| {
                    format!("map source package: {}", item.package_path.display())
                })?);
            mapped_path = Some(item.package_path.to_path_buf());
        }
        let source = mapped_source.as_ref().context("source map missing")?;
        let start = item.entry.source_offset as usize;
        let end = start
            .checked_add(item.entry.stored_size as usize)
            .context("source range overflow")?;
        if end > source.len() {
            bail!(
                "source range outside package: {}",
                item.package_path.display()
            );
        }
        writer.write_all(&source[start..end])?;
        let aligned = checked_align_up(writer.position, 4)?;
        let current = writer.position;
        write_zeros(&mut writer, (aligned - current) as usize)?;
    }
    anyhow::ensure!(
        writer.position == layout.final_len,
        "logical shard length mismatch: {} != {}",
        writer.position,
        layout.final_len
    );
    Ok(())
}

fn write_header<W: Write>(
    writer: &mut W,
    count: u32,
    index_offset: u64,
    index_size: u32,
) -> Result<()> {
    writer.write_all(b"DBPF")?;
    writer.write_u32::<byteorder::LittleEndian>(2)?;
    writer.write_u32::<byteorder::LittleEndian>(1)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?;
    writer.write_u32::<byteorder::LittleEndian>(count)?;
    writer.write_u32::<byteorder::LittleEndian>(0)?; // prefer long offset
    writer.write_u32::<byteorder::LittleEndian>(index_size)?;
    writer.write_all(&[0u8; 12])?;
    writer.write_u32::<byteorder::LittleEndian>(DBPF_INDEX_VERSION)?;
    writer.write_u64::<byteorder::LittleEndian>(index_offset)?;
    writer.write_all(&[0u8; 24])?;
    Ok(())
}

fn read_index_u32(index: &[u8], cursor: &mut usize) -> Result<u32> {
    let end = cursor.checked_add(4).context("index cursor overflow")?;
    if end > index.len() {
        bail!("truncated DBPF index");
    }
    let value = LittleEndian::read_u32(&index[*cursor..end]);
    *cursor = end;
    Ok(value)
}

fn read_index_u16(index: &[u8], cursor: &mut usize) -> Result<u16> {
    let end = cursor.checked_add(2).context("index cursor overflow")?;
    if end > index.len() {
        bail!("truncated DBPF index");
    }
    let value = LittleEndian::read_u16(&index[*cursor..end]);
    *cursor = end;
    Ok(value)
}

fn le_u32(bytes: &[u8], offset: usize) -> Result<u32> {
    let end = offset.checked_add(4).context("offset overflow")?;
    if end > bytes.len() {
        bail!("truncated DBPF header");
    }
    Ok(LittleEndian::read_u32(&bytes[offset..end]))
}

fn le_u64(bytes: &[u8], offset: usize) -> Result<u64> {
    let end = offset.checked_add(8).context("offset overflow")?;
    if end > bytes.len() {
        bail!("truncated DBPF header");
    }
    Ok(LittleEndian::read_u64(&bytes[offset..end]))
}

fn checked_align_up(value: u64, alignment: u64) -> Result<u64> {
    anyhow::ensure!(
        alignment.is_power_of_two(),
        "alignment must be a power of two"
    );
    value
        .checked_add(alignment - 1)
        .map(|value| value & !(alignment - 1))
        .context("shard alignment overflow")
}

#[cfg(test)]
fn align_up(value: u64, alignment: u64) -> u64 {
    (value + alignment - 1) & !(alignment - 1)
}

fn write_zeros<W: Write>(writer: &mut W, count: usize) -> Result<()> {
    const ZEROES: [u8; 4096] = [0; 4096];
    let mut remaining = count;
    while remaining > 0 {
        let amount = remaining.min(ZEROES.len());
        writer.write_all(&ZEROES[..amount])?;
        remaining -= amount;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_source(path: &Path, key: ResourceKey, payload: &[u8]) -> Result<()> {
        let entry = ResourceEntry {
            key,
            source_offset: 0,
            stored_size: payload.len() as u32,
            uncompressed_size: payload.len() as u32,
            compression_type: 0,
            committed: 1,
            source_entry_index: 0,
        };
        // Create a tiny raw carrier, then point the shard input at it.
        std::fs::write(path, payload)?;
        let out = path.with_extension("package");
        write_front_indexed_shard(
            &out,
            &[ShardInput {
                package_path: path,
                entry: &entry,
            }],
        )?;
        let parsed = DbpfPackage::parse(&out)?;
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].key, key);
        Ok(())
    }

    fn fixture_with_index_flags(flags: u32) -> Result<Vec<u8>> {
        let constants = (flags & 0x7).count_ones() as usize;
        let entry_size = ENTRY_SIZE_NO_CONSTANTS - constants * 4;
        let index_size = 4 + constants * 4 + entry_size;
        let payload_offset = align_up((DBPF_HEADER_SIZE + index_size) as u64, 16) as u32;
        let payload = b"fixture-payload";

        let mut bytes = Vec::new();
        write_header(&mut bytes, 1, DBPF_HEADER_SIZE as u64, index_size as u32)?;
        bytes.write_u32::<byteorder::LittleEndian>(flags)?;
        if flags & 0x1 != 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x1111_1111)?;
        }
        if flags & 0x2 != 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x2222_2222)?;
        }
        if flags & 0x4 != 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x3333_3333)?;
        }
        if flags & 0x1 == 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x1111_1111)?;
        }
        if flags & 0x2 == 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x2222_2222)?;
        }
        if flags & 0x4 == 0 {
            bytes.write_u32::<byteorder::LittleEndian>(0x3333_3333)?;
        }
        bytes.write_u32::<byteorder::LittleEndian>(0x4444_4444)?;
        bytes.write_u32::<byteorder::LittleEndian>(payload_offset)?;
        bytes.write_u32::<byteorder::LittleEndian>(payload.len() as u32 | ENTRY_EXTENDED_BIT)?;
        bytes.write_u32::<byteorder::LittleEndian>(payload.len() as u32)?;
        bytes.write_u16::<byteorder::LittleEndian>(0)?;
        bytes.write_u16::<byteorder::LittleEndian>(7)?;
        bytes.resize(payload_offset as usize, 0);
        bytes.extend_from_slice(payload);
        Ok(bytes)
    }

    fn fixture_with_two_resources() -> Result<Vec<u8>> {
        let payloads: [&[u8]; 2] = [&b"first"[..], &b"second"[..]];
        let index_size = 4 + 2 * ENTRY_SIZE_NO_CONSTANTS;
        let first_offset = align_up((DBPF_HEADER_SIZE + index_size) as u64, 16) as u32;
        let second_offset = first_offset + payloads[0].len() as u32;
        let mut bytes = Vec::new();
        write_header(&mut bytes, 2, DBPF_HEADER_SIZE as u64, index_size as u32)?;
        bytes.write_u32::<byteorder::LittleEndian>(0)?;
        for (ordinal, (payload, offset)) in payloads
            .iter()
            .zip([first_offset, second_offset])
            .enumerate()
        {
            bytes.write_u32::<byteorder::LittleEndian>(0x1000 + ordinal as u32)?;
            bytes.write_u32::<byteorder::LittleEndian>(0x2000)?;
            bytes.write_u32::<byteorder::LittleEndian>(0)?;
            bytes.write_u32::<byteorder::LittleEndian>(ordinal as u32 + 1)?;
            bytes.write_u32::<byteorder::LittleEndian>(offset)?;
            bytes
                .write_u32::<byteorder::LittleEndian>(payload.len() as u32 | ENTRY_EXTENDED_BIT)?;
            bytes.write_u32::<byteorder::LittleEndian>(payload.len() as u32)?;
            bytes.write_u16::<byteorder::LittleEndian>(0)?;
            bytes.write_u16::<byteorder::LittleEndian>(1)?;
        }
        bytes.resize(first_offset as usize, 0);
        bytes.extend_from_slice(payloads[0]);
        bytes.extend_from_slice(payloads[1]);
        Ok(bytes)
    }

    #[test]
    fn writes_and_reads_front_indexed_package() -> Result<()> {
        let temp = tempdir()?;
        write_source(
            &temp.path().join("payload.bin"),
            ResourceKey {
                type_id: 1,
                group_id: 2,
                instance_id: 3,
            },
            b"hello-ts4",
        )
    }

    #[test]
    fn parses_odd_offset_index_at_end_like_real_cas_packages() -> Result<()> {
        let payload = b"odd-end";
        let index_offset = DBPF_HEADER_SIZE as u64 + payload.len() as u64;
        let index_size = 4 + ENTRY_SIZE_NO_CONSTANTS;
        let mut bytes = Vec::new();
        write_header(&mut bytes, 1, index_offset, index_size as u32)?;
        bytes.extend_from_slice(payload);
        bytes.write_u32::<byteorder::LittleEndian>(0)?;
        bytes.write_u32::<byteorder::LittleEndian>(0x034A_EECB)?;
        bytes.write_u32::<byteorder::LittleEndian>(0x8000_0000)?;
        bytes.write_u32::<byteorder::LittleEndian>(0x1234_5678)?;
        bytes.write_u32::<byteorder::LittleEndian>(0x9ABC_DEF0)?;
        bytes.write_u32::<byteorder::LittleEndian>(DBPF_HEADER_SIZE as u32)?;
        bytes.write_u32::<byteorder::LittleEndian>(payload.len() as u32 | ENTRY_EXTENDED_BIT)?;
        bytes.write_u32::<byteorder::LittleEndian>(payload.len() as u32)?;
        bytes.write_u16::<byteorder::LittleEndian>(0)?;
        bytes.write_u16::<byteorder::LittleEndian>(1)?;

        let parsed = DbpfPackage::parse_bytes(PathBuf::from("odd-end-index.package"), &bytes)?;
        assert_eq!(parsed.header.index_offset, index_offset);
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].source_offset, DBPF_HEADER_SIZE as u32);
        Ok(())
    }

    #[test]
    fn parses_every_dbpf_index_constant_flag_combination() -> Result<()> {
        for flags in 0..=7 {
            let bytes = fixture_with_index_flags(flags)?;
            let parsed =
                DbpfPackage::parse_bytes(PathBuf::from(format!("flags-{flags}.package")), &bytes)?;
            assert_eq!(parsed.index_flags, flags);
            assert_eq!(parsed.entries.len(), 1);
            assert_eq!(parsed.entries[0].key.type_id, 0x1111_1111);
            assert_eq!(parsed.entries[0].key.group_id, 0x2222_2222);
            assert_eq!(parsed.entries[0].key.instance_id, 0x3333_3333_4444_4444);
            assert_eq!(parsed.entries[0].committed, 7);
        }
        Ok(())
    }

    #[test]
    fn rejects_trailing_bytes_inside_declared_index() -> Result<()> {
        let mut bytes = fixture_with_index_flags(0)?;
        let original = LittleEndian::read_u32(&bytes[44..48]);
        LittleEndian::write_u32(&mut bytes[44..48], original + 4);
        assert!(DbpfPackage::parse_bytes(PathBuf::from("trailing-index.package"), &bytes).is_err());
        Ok(())
    }

    #[test]
    fn rejects_impossible_declared_index_count() -> Result<()> {
        let mut bytes = fixture_with_index_flags(0)?;
        LittleEndian::write_u32(&mut bytes[36..40], u32::MAX);
        assert!(DbpfPackage::parse_bytes(PathBuf::from("bad.package"), &bytes).is_err());
        Ok(())
    }

    #[test]
    fn writer_preserves_committed_field() -> Result<()> {
        let temp = tempdir()?;
        let payload_path = temp.path().join("payload.bin");
        std::fs::write(&payload_path, b"data")?;
        let entry = ResourceEntry {
            key: ResourceKey {
                type_id: 5,
                group_id: 6,
                instance_id: 7,
            },
            source_offset: 0,
            stored_size: 4,
            uncompressed_size: 4,
            compression_type: 0,
            committed: 9,
            source_entry_index: 0,
        };
        let output = temp.path().join("committed.package");
        write_front_indexed_shard(
            &output,
            &[ShardInput {
                package_path: &payload_path,
                entry: &entry,
            }],
        )?;
        let parsed = DbpfPackage::parse(&output)?;
        assert_eq!(parsed.entries[0].committed, 9);
        Ok(())
    }
    #[test]
    fn writer_preserves_special_compression_markers_without_interpreting_them() -> Result<()> {
        let temp = tempdir()?;
        let payload_path = temp.path().join("empty.bin");
        std::fs::write(&payload_path, b"")?;
        let compression_types = [0xFFE0u16, 0xFFFEu16, 0xFFFFu16];
        let entries = compression_types
            .iter()
            .enumerate()
            .map(|(index, compression_type)| ResourceEntry {
                key: ResourceKey {
                    type_id: 0xDEAD_0000 + index as u32,
                    group_id: 0,
                    instance_id: index as u64 + 1,
                },
                source_offset: 0,
                stored_size: 0,
                uncompressed_size: 0,
                compression_type: *compression_type,
                committed: 1,
                source_entry_index: index as u32,
            })
            .collect::<Vec<_>>();
        let inputs = entries
            .iter()
            .map(|entry| ShardInput {
                package_path: &payload_path,
                entry,
            })
            .collect::<Vec<_>>();
        let output = temp.path().join("special-compression.package");
        write_front_indexed_shard(&output, &inputs)?;
        let parsed = DbpfPackage::parse(&output)?;
        assert_eq!(parsed.entries.len(), compression_types.len());
        for (entry, expected) in parsed.entries.iter().zip(compression_types) {
            assert_eq!(entry.compression_type, expected);
            assert_eq!(entry.stored_size, 0);
        }
        Ok(())
    }

    #[test]
    fn writer_compacts_constant_tgi_fields_without_changing_entries() -> Result<()> {
        let temp = tempdir()?;
        let payload_path = temp.path().join("payload.bin");
        std::fs::write(&payload_path, b"abcdefgh")?;
        let entries = [
            ResourceEntry {
                key: ResourceKey {
                    type_id: 0x1111_1111,
                    group_id: 0x2222_2222,
                    instance_id: 0x3333_3333_0000_0001,
                },
                source_offset: 0,
                stored_size: 4,
                uncompressed_size: 4,
                compression_type: 0,
                committed: 1,
                source_entry_index: 0,
            },
            ResourceEntry {
                key: ResourceKey {
                    type_id: 0x1111_1111,
                    group_id: 0x2222_2222,
                    instance_id: 0x3333_3333_0000_0002,
                },
                source_offset: 4,
                stored_size: 4,
                uncompressed_size: 4,
                compression_type: 0,
                committed: 1,
                source_entry_index: 1,
            },
        ];
        let output = temp.path().join("compact.package");
        write_front_indexed_shard(
            &output,
            &[
                ShardInput {
                    package_path: &payload_path,
                    entry: &entries[0],
                },
                ShardInput {
                    package_path: &payload_path,
                    entry: &entries[1],
                },
            ],
        )?;
        let parsed = DbpfPackage::parse(&output)?;
        assert_eq!(parsed.index_flags, 0x7);
        assert_eq!(parsed.entries[0].key, entries[0].key);
        assert_eq!(parsed.entries[1].key, entries[1].key);
        assert_eq!(parsed.header.index_size, 4 + 12 + 2 * 20);
        Ok(())
    }

    #[test]
    fn writer_compacts_only_fields_that_are_actually_constant() -> Result<()> {
        let temp = tempdir()?;
        let payload_path = temp.path().join("payload.bin");
        std::fs::write(&payload_path, b"abcdefgh")?;
        let entries = [
            ResourceEntry {
                key: ResourceKey {
                    type_id: 1,
                    group_id: 7,
                    instance_id: 0xAAAA_BBBB_0000_0001,
                },
                source_offset: 0,
                stored_size: 4,
                uncompressed_size: 4,
                compression_type: 0,
                committed: 1,
                source_entry_index: 0,
            },
            ResourceEntry {
                key: ResourceKey {
                    type_id: 2,
                    group_id: 7,
                    instance_id: 0xAAAA_BBBB_0000_0002,
                },
                source_offset: 4,
                stored_size: 4,
                uncompressed_size: 4,
                compression_type: 0,
                committed: 1,
                source_entry_index: 1,
            },
        ];
        let output = temp.path().join("partial-compact.package");
        write_front_indexed_shard(
            &output,
            &[
                ShardInput {
                    package_path: &payload_path,
                    entry: &entries[0],
                },
                ShardInput {
                    package_path: &payload_path,
                    entry: &entries[1],
                },
            ],
        )?;
        let parsed = DbpfPackage::parse(&output)?;
        assert_eq!(parsed.index_flags, 0x6);
        assert_eq!(parsed.entries[0].key, entries[0].key);
        assert_eq!(parsed.entries[1].key, entries[1].key);
        Ok(())
    }

    #[test]
    fn rejects_resource_payload_overlapping_header() -> Result<()> {
        let mut bytes = fixture_with_index_flags(0)?;
        LittleEndian::write_u32(&mut bytes[116..120], 32);
        let error = DbpfPackage::parse_bytes(PathBuf::from("header-overlap.package"), &bytes)
            .expect_err("header-overlapping resource was accepted");
        assert!(format!("{error:#}").contains("overlaps the DBPF header"));
        Ok(())
    }

    #[test]
    fn rejects_resource_payload_overlapping_index() -> Result<()> {
        let mut bytes = fixture_with_index_flags(0)?;
        LittleEndian::write_u32(&mut bytes[116..120], DBPF_HEADER_SIZE as u32);
        let error = DbpfPackage::parse_bytes(PathBuf::from("index-overlap.package"), &bytes)
            .expect_err("index-overlapping resource was accepted");
        assert!(format!("{error:#}").contains("overlaps the DBPF index"));
        Ok(())
    }

    #[test]
    fn allows_distinct_tgis_to_share_an_exact_payload_range() -> Result<()> {
        let mut bytes = fixture_with_two_resources()?;
        let first_offset = LittleEndian::read_u32(&bytes[116..120]);
        let first_stored = LittleEndian::read_u32(&bytes[120..124]);
        let first_raw = LittleEndian::read_u32(&bytes[124..128]);
        let second_entry = 96 + 4 + ENTRY_SIZE_NO_CONSTANTS;
        LittleEndian::write_u32(
            &mut bytes[second_entry + 16..second_entry + 20],
            first_offset,
        );
        LittleEndian::write_u32(
            &mut bytes[second_entry + 20..second_entry + 24],
            first_stored,
        );
        LittleEndian::write_u32(&mut bytes[second_entry + 24..second_entry + 28], first_raw);
        let parsed =
            DbpfPackage::parse_bytes(PathBuf::from("shared-payload-range.package"), &bytes)?;
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(
            parsed.entries[0].source_offset,
            parsed.entries[1].source_offset
        );
        assert_ne!(parsed.entries[0].key, parsed.entries[1].key);
        Ok(())
    }

    #[test]
    fn writer_copies_exact_shared_source_ranges_into_independent_output_ranges() -> Result<()> {
        let temp = tempdir()?;
        let source = temp.path().join("shared-source.package");
        let mut bytes = fixture_with_two_resources()?;
        let first_offset = LittleEndian::read_u32(&bytes[116..120]);
        let first_stored = LittleEndian::read_u32(&bytes[120..124]);
        let first_raw = LittleEndian::read_u32(&bytes[124..128]);
        let second_entry = 96 + 4 + ENTRY_SIZE_NO_CONSTANTS;
        LittleEndian::write_u32(
            &mut bytes[second_entry + 16..second_entry + 20],
            first_offset,
        );
        LittleEndian::write_u32(
            &mut bytes[second_entry + 20..second_entry + 24],
            first_stored,
        );
        LittleEndian::write_u32(&mut bytes[second_entry + 24..second_entry + 28], first_raw);
        std::fs::write(&source, &bytes)?;

        let parsed_source = DbpfPackage::parse(&source)?;
        let inputs = parsed_source
            .entries
            .iter()
            .map(|entry| ShardInput {
                package_path: &source,
                entry,
            })
            .collect::<Vec<_>>();
        let output = temp.path().join("shared-output.package");
        write_front_indexed_shard(&output, &inputs)?;

        let parsed_output = DbpfPackage::parse(&output)?;
        assert_eq!(parsed_output.entries.len(), 2);
        assert_ne!(
            parsed_output.entries[0].source_offset,
            parsed_output.entries[1].source_offset
        );
        let output_bytes = std::fs::read(&output)?;
        let first = &parsed_output.entries[0];
        let second = &parsed_output.entries[1];
        assert_eq!(
            &output_bytes[first.source_offset as usize
                ..first.source_offset as usize + first.stored_size as usize],
            &output_bytes[second.source_offset as usize
                ..second.source_offset as usize + second.stored_size as usize]
        );
        Ok(())
    }

    #[test]
    fn rejects_overlapping_resource_payload_ranges() -> Result<()> {
        let mut bytes = fixture_with_two_resources()?;
        let first_offset = LittleEndian::read_u32(&bytes[116..120]);
        let second_entry_offset_field = 96 + 4 + ENTRY_SIZE_NO_CONSTANTS + 16;
        LittleEndian::write_u32(
            &mut bytes[second_entry_offset_field..second_entry_offset_field + 4],
            first_offset + 1,
        );
        let error = DbpfPackage::parse_bytes(PathBuf::from("payload-overlap.package"), &bytes)
            .expect_err("overlapping resource ranges were accepted");
        assert!(format!("{error:#}").contains("partially overlap"));
        Ok(())
    }

    #[test]
    fn rejects_uncompressed_resource_with_mismatched_sizes() -> Result<()> {
        let mut bytes = fixture_with_index_flags(0)?;
        let declared = LittleEndian::read_u32(&bytes[124..128]);
        LittleEndian::write_u32(&mut bytes[124..128], declared + 1);
        let error = DbpfPackage::parse_bytes(PathBuf::from("size-mismatch.package"), &bytes)
            .expect_err("contradictory uncompressed resource was accepted");
        assert!(format!("{error:#}").contains("marked uncompressed"));
        Ok(())
    }

    #[test]
    fn rejects_impossible_large_index_before_allocating_it() -> Result<()> {
        let temp = tempdir()?;
        let path = temp.path().join("oversized-index.package");
        let declared_index_size = 16 * 1024 * 1024u32;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .read(true)
            .write(true)
            .open(&path)?;
        write_header(&mut file, 1, DBPF_HEADER_SIZE as u64, declared_index_size)?;
        file.write_u32::<byteorder::LittleEndian>(0)?;
        file.set_len(DBPF_HEADER_SIZE as u64 + u64::from(declared_index_size))?;
        drop(file);
        let error = DbpfPackage::parse(&path).expect_err("impossible index size was accepted");
        assert!(format!("{error:#}").contains("index size"));
        Ok(())
    }
}

#[cfg(test)]
#[path = "dbpf_writer_tests.rs"]
mod writer_tests;
