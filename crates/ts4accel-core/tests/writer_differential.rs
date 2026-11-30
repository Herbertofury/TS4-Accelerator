#[path = "support/original_writer.rs"]
mod original;

use anyhow::Result;
use std::path::Path;
use tempfile::tempdir;
use ts4accel_core::dbpf::{
    write_front_indexed_shard, DbpfPackage, ResourceEntry, ResourceKey, ShardInput,
};

type Writer = fn(&Path, &[ShardInput<'_>]) -> Result<u64>;
const WRITERS: [Writer; 3] = [
    original::write_front_indexed_shard,
    original::write_front_indexed_shard_checked,
    write_front_indexed_shard,
];

fn make_entry(flags: u32, ordinal: u32, size: usize, compression: u16) -> ResourceEntry {
    ResourceEntry {
        key: ResourceKey {
            type_id: if flags & 1 != 0 { 1 } else { ordinal + 1 },
            group_id: if flags & 2 != 0 { 2 } else { ordinal + 2 },
            instance_id: (u64::from(if flags & 4 != 0 { 3 } else { ordinal + 3 }) << 32)
                | u64::from(ordinal + 1),
        },
        source_offset: 0,
        stored_size: size as u32,
        uncompressed_size: if compression == 0 {
            size as u32
        } else {
            12345 + ordinal
        },
        compression_type: compression,
        committed: (ordinal * 109) as u16,
        source_entry_index: ordinal,
    }
}

#[test]
fn all_compact_flags_opaque_metadata_and_source_switches_are_exact() -> Result<()> {
    let temp = tempdir()?;
    let first = temp.path().join("first");
    let second = temp.path().join("second");
    let first_bytes: Vec<u8> = (0..1024).map(|i| (i % 251) as u8).collect();
    let second_bytes: Vec<u8> = first_bytes.iter().map(|x| x ^ 0x95).collect();
    std::fs::write(&first, &first_bytes)?;
    std::fs::write(&second, &second_bytes)?;
    for flags in 0..8 {
        let entries: Vec<_> = [0, 0x5a42, 0xffff, 0xfffe, 0xffe0, 0x1234]
            .into_iter()
            .enumerate()
            .map(|(i, compression)| {
                make_entry(flags, i as u32, [1, 511, 37, 0, 0, 15][i], compression)
            })
            .collect();
        let inputs: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| ShardInput {
                package_path: if i % 2 == 0 { &first } else { &second },
                entry,
            })
            .collect();
        let mut expected = None;
        for (arm, writer) in WRITERS.iter().enumerate() {
            let output = temp.path().join(format!("flags-{flags}-arm-{arm}.package"));
            let len = writer(&output, &inputs)?;
            let bytes = std::fs::read(&output)?;
            assert_eq!(len, bytes.len() as u64);
            let parsed = DbpfPackage::parse(&output)?;
            assert_eq!(parsed.index_flags, flags);
            assert_eq!(parsed.entries.len(), entries.len());
            for (i, (actual, source)) in parsed.entries.iter().zip(&entries).enumerate() {
                assert_eq!(actual.key, source.key);
                assert_eq!(actual.stored_size, source.stored_size);
                assert_eq!(actual.uncompressed_size, source.uncompressed_size);
                assert_eq!(actual.compression_type, source.compression_type);
                assert_eq!(actual.committed, source.committed);
                assert_eq!(actual.source_offset % 4, 0);
                let payload = if i % 2 == 0 {
                    &first_bytes
                } else {
                    &second_bytes
                };
                let offset = actual.source_offset as usize;
                assert_eq!(
                    &bytes[offset..offset + source.stored_size as usize],
                    &payload[..source.stored_size as usize]
                );
            }
            if let Some(expected) = &expected {
                assert_eq!(&bytes, expected);
            } else {
                expected = Some(bytes);
            }
        }
    }
    Ok(())
}

#[test]
fn zero_entries_zero_payloads_buffer_boundaries_and_large_payloads_are_exact() -> Result<()> {
    let temp = tempdir()?;
    let source = temp.path().join("payload");
    let payload: Vec<u8> = (0..(8 * 1024 * 1024 + 3))
        .map(|i| (i % 251) as u8)
        .collect();
    std::fs::write(&source, &payload)?;
    let shapes = [
        vec![],
        vec![0; 1000],
        vec![0, 1, 2, 3, 4, 15, 16, 17],
        vec![
            4 * 1024 * 1024 - 1,
            4 * 1024 * 1024,
            4 * 1024 * 1024 + 1,
            8 * 1024 * 1024 + 3,
        ],
    ];
    for (shape, sizes) in shapes.iter().enumerate() {
        let entries: Vec<_> = sizes
            .iter()
            .enumerate()
            .map(|(i, &size)| make_entry(0, i as u32, size, 0))
            .collect();
        let inputs: Vec<_> = entries
            .iter()
            .map(|entry| ShardInput {
                package_path: &source,
                entry,
            })
            .collect();
        let mut expected = None;
        for (arm, writer) in WRITERS.iter().enumerate() {
            let output = temp.path().join(format!("shape-{shape}-arm-{arm}.package"));
            writer(&output, &inputs)?;
            let bytes = std::fs::read(&output)?;
            assert_eq!(DbpfPackage::parse(&output)?.entries.len(), sizes.len());
            if let Some(expected) = &expected {
                assert_eq!(&bytes, expected);
            } else {
                expected = Some(bytes);
            }
        }
    }
    Ok(())
}

#[test]
fn failed_source_or_output_operations_preserve_existing_destination() -> Result<()> {
    let temp = tempdir()?;
    let source = temp.path().join("source");
    let missing = temp.path().join("missing");
    std::fs::write(&source, b"abcd")?;
    for (arm, writer) in WRITERS.iter().enumerate() {
        for failure in 0..4 {
            let output = temp.path().join(format!("failure-{arm}-{failure}.package"));
            std::fs::write(&output, b"previous-good-generation")?;
            let mut entry = make_entry(7, 0, 4, 0);
            let input_path = if failure == 0 { &missing } else { &source };
            match failure {
                1 => entry.source_offset = u32::MAX,
                2 => entry.stored_size = 0x8000_0000,
                3 => {
                    std::fs::create_dir(output.with_extension("package.tmp"))?;
                }
                _ => {}
            }
            assert!(writer(
                &output,
                &[ShardInput {
                    package_path: input_path,
                    entry: &entry
                }]
            )
            .is_err());
            assert_eq!(std::fs::read(output)?, b"previous-good-generation");
        }
        let output = temp.path().join(format!("rename-failure-{arm}.package"));
        std::fs::create_dir(&output)?;
        std::fs::write(output.join("sentinel"), b"keep")?;
        assert!(writer(&output, &[]).is_err());
        assert_eq!(std::fs::read(output.join("sentinel"))?, b"keep");
    }
    Ok(())
}
