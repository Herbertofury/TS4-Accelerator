// Recovered original writer, plus a separate arm adding only physical length verification.
// Generated from the hash-recorded unchanged input by qualification/make_candidate.py.
use anyhow::{bail, Context, Result};
use byteorder::WriteBytesExt;
use memmap2::Mmap;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use ts4accel_core::dbpf::{
    ShardInput, DBPF_HEADER_SIZE, DBPF_INDEX_VERSION, ENTRY_EXTENDED_BIT, ENTRY_SIZE_NO_CONSTANTS,
};

pub fn write_front_indexed_shard(output: &Path, resources: &[ShardInput<'_>]) -> Result<u64> {
    let output_parent = output.parent().context("shard output has no parent")?;
    std::fs::create_dir_all(output_parent)?;

    let index_flags = shard_index_flags(resources);
    let index_size = shard_index_size(resources, index_flags)?;
    let index_offset = DBPF_HEADER_SIZE as u64;
    let payload_start = align_up(index_offset + index_size as u64, 16);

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
        next_offset = align_up(next_offset, 4);
    }
    if next_offset > u32::MAX as u64 {
        bail!("shard exceeds DBPF 4 GiB address limit");
    }

    let temp = output.with_extension("package.tmp");
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temp)
        .with_context(|| format!("create shard temp: {}", temp.display()))?;
    let mut writer = BufWriter::with_capacity(4 * 1024 * 1024, file);

    let resource_count =
        u32::try_from(resources.len()).context("too many resources for DBPF index")?;
    let index_size_u32 = u32::try_from(index_size).context("DBPF index exceeds 32-bit size")?;
    write_header(&mut writer, resource_count, index_offset, index_size_u32)?;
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

    let current = writer.stream_position()?;
    if current > payload_start {
        bail!("front index exceeded computed payload start");
    }
    write_zeros(&mut writer, (payload_start - current) as usize)?;

    let mut mapped_path: Option<PathBuf> = None;
    let mut mapped_source: Option<Mmap> = None;
    for (item, expected_offset) in resources.iter().zip(resource_offsets.iter().copied()) {
        let position = writer.stream_position()?;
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
        let aligned = align_up(writer.stream_position()?, 4);
        let current = writer.stream_position()?;
        write_zeros(&mut writer, (aligned - current) as usize)?;
    }
    writer.flush()?;
    writer.get_ref().sync_all()?;
    drop(writer);
    std::fs::rename(&temp, output)
        .with_context(|| format!("atomically install shard {}", output.display()))?;
    Ok(next_offset)
}

pub fn write_front_indexed_shard_checked(
    output: &Path,
    resources: &[ShardInput<'_>],
) -> Result<u64> {
    let output_parent = output.parent().context("shard output has no parent")?;
    std::fs::create_dir_all(output_parent)?;

    let index_flags = shard_index_flags(resources);
    let index_size = shard_index_size(resources, index_flags)?;
    let index_offset = DBPF_HEADER_SIZE as u64;
    let payload_start = align_up(index_offset + index_size as u64, 16);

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
        next_offset = align_up(next_offset, 4);
    }
    if next_offset > u32::MAX as u64 {
        bail!("shard exceeds DBPF 4 GiB address limit");
    }

    let temp = output.with_extension("package.tmp");
    let file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(&temp)
        .with_context(|| format!("create shard temp: {}", temp.display()))?;
    let mut writer = BufWriter::with_capacity(4 * 1024 * 1024, file);

    let resource_count =
        u32::try_from(resources.len()).context("too many resources for DBPF index")?;
    let index_size_u32 = u32::try_from(index_size).context("DBPF index exceeds 32-bit size")?;
    write_header(&mut writer, resource_count, index_offset, index_size_u32)?;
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

    let current = writer.stream_position()?;
    if current > payload_start {
        bail!("front index exceeded computed payload start");
    }
    write_zeros(&mut writer, (payload_start - current) as usize)?;

    let mut mapped_path: Option<PathBuf> = None;
    let mut mapped_source: Option<Mmap> = None;
    for (item, expected_offset) in resources.iter().zip(resource_offsets.iter().copied()) {
        let position = writer.stream_position()?;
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
        let aligned = align_up(writer.stream_position()?, 4);
        let current = writer.stream_position()?;
        write_zeros(&mut writer, (aligned - current) as usize)?;
    }
    writer.flush()?;
    anyhow::ensure!(
        writer.get_ref().metadata()?.len() == next_offset,
        "physical shard length mismatch"
    );
    writer.get_ref().sync_all()?;
    drop(writer);
    std::fs::rename(&temp, output)
        .with_context(|| format!("atomically install shard {}", output.display()))?;
    Ok(next_offset)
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
