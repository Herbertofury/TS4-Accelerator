use super::*;
use std::io::{self, Cursor};
use tempfile::tempdir;

#[derive(Default)]
struct FaultSink {
    bytes: Vec<u8>,
    max_write: Option<usize>,
    fail_after: Option<usize>,
    interrupt_once: bool,
    write_zero: bool,
    fail_flush: bool,
    calls: usize,
    flushes: usize,
}
impl Write for FaultSink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        if std::mem::take(&mut self.interrupt_once) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if self.write_zero {
            return Ok(0);
        }
        let remaining = self
            .fail_after
            .unwrap_or(usize::MAX)
            .saturating_sub(self.bytes.len());
        if remaining == 0 {
            return Err(io::Error::other("injected write failure"));
        }
        let amount = bytes
            .len()
            .min(self.max_write.unwrap_or(usize::MAX))
            .min(remaining);
        self.bytes.extend_from_slice(&bytes[..amount]);
        Ok(amount)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        if self.fail_flush {
            Err(io::Error::other("injected flush failure"))
        } else {
            Ok(())
        }
    }
}

fn entry(size: u32) -> ResourceEntry {
    ResourceEntry {
        key: ResourceKey {
            type_id: 1,
            group_id: 2,
            instance_id: 3,
        },
        source_offset: 0,
        stored_size: size,
        uncompressed_size: size,
        compression_type: 0,
        committed: 1,
        source_entry_index: 0,
    }
}

#[test]
fn counts_successful_short_writes_and_retries_interrupted() -> Result<()> {
    let mut writer = LogicalWriter {
        inner: FaultSink {
            max_write: Some(3),
            interrupt_once: true,
            ..Default::default()
        },
        position: 0,
    };
    writer.write_all(b"0123456789")?;
    assert_eq!(writer.position, 10);
    assert_eq!(writer.inner.bytes, b"0123456789");
    assert_eq!(writer.inner.calls, 5);
    Ok(())
}

#[test]
fn counts_partial_progress_before_write_error() {
    let mut writer = LogicalWriter {
        inner: FaultSink {
            fail_after: Some(5),
            ..Default::default()
        },
        position: 0,
    };
    assert!(writer.write_all(b"0123456789").is_err());
    assert_eq!(writer.position, 5);
    assert_eq!(writer.inner.bytes, b"01234");
}

#[test]
fn propagates_write_zero_and_flush_errors() {
    let mut writer = LogicalWriter {
        inner: FaultSink {
            write_zero: true,
            fail_flush: true,
            ..Default::default()
        },
        position: 0,
    };
    assert_eq!(
        writer.write_all(b"x").unwrap_err().kind(),
        io::ErrorKind::WriteZero
    );
    assert_eq!(writer.position, 0);
    assert!(writer.flush().is_err());
    assert_eq!(writer.inner.flushes, 1);
}

#[test]
fn logical_overflow_rejects_before_touching_sink() {
    let mut writer = LogicalWriter {
        inner: FaultSink::default(),
        position: u64::MAX - 1,
    };
    assert!(writer.write_all(b"xy").is_err());
    assert_eq!(writer.position, u64::MAX - 1);
    assert_eq!(writer.inner.calls, 0);
    writer.write_all(b"x").unwrap();
    assert_eq!(writer.position, u64::MAX);
    writer.write_all(b"").unwrap();
    assert_eq!(writer.position, u64::MAX);
}

#[test]
fn checked_alignment_handles_boundaries_and_invalid_alignment() -> Result<()> {
    for alignment in [1, 2, 4, 16, 4096] {
        for value in [0, 1, 3, 15, 16, 17, u32::MAX as u64 - 15, u32::MAX as u64] {
            let actual = checked_align_up(value, alignment)?;
            assert!(actual >= value);
            assert!(actual - value < alignment);
            assert_eq!(actual % alignment, 0);
        }
        assert_eq!(
            checked_align_up(u64::MAX - (alignment - 1), alignment)?,
            u64::MAX - (alignment - 1)
        );
        if alignment != 1 {
            assert!(checked_align_up(u64::MAX, alignment).is_err());
        }
    }
    for alignment in [0, 3, 6, u64::MAX] {
        assert!(checked_align_up(1, alignment).is_err());
    }
    Ok(())
}

#[test]
fn layout_rejects_dbpf_field_and_address_overflow_without_io() {
    let source = Path::new("must-not-be-opened");
    let invalid = entry(ENTRY_EXTENDED_BIT);
    assert!(shard_layout(&[ShardInput {
        package_path: source,
        entry: &invalid
    }])
    .is_err());
    let large = entry(ENTRY_EXTENDED_BIT - 1);
    assert!(shard_layout(&[ShardInput {
        package_path: source,
        entry: &large
    }])
    .is_ok());
    assert!(shard_layout(&[
        ShardInput {
            package_path: source,
            entry: &large
        },
        ShardInput {
            package_path: source,
            entry: &large
        },
    ])
    .is_err());
}

#[test]
fn emitter_matches_exact_bytes_with_short_writes_and_interrupted() -> Result<()> {
    let temp = tempdir()?;
    let source = temp.path().join("source");
    std::fs::write(&source, b"abcde")?;
    let entries = [entry(5), entry(0), entry(3)];
    let inputs: Vec<_> = entries
        .iter()
        .map(|entry| ShardInput {
            package_path: &source,
            entry,
        })
        .collect();
    let layout = shard_layout(&inputs)?;
    let output = temp.path().join("expected.package");
    write_front_indexed_shard(&output, &inputs)?;
    let expected = std::fs::read(output)?;
    for capacity in [1, 7, 4096] {
        let mut writer = LogicalWriter {
            inner: BufWriter::with_capacity(
                capacity,
                FaultSink {
                    max_write: Some(3),
                    interrupt_once: true,
                    ..Default::default()
                },
            ),
            position: 0,
        };
        emit_front_indexed_shard(&mut writer, &inputs, &layout)?;
        writer.flush()?;
        assert_eq!(writer.position, layout.final_len);
        assert_eq!(writer.inner.get_ref().bytes, expected);
    }
    Ok(())
}

#[test]
fn every_injected_output_failure_is_propagated() -> Result<()> {
    let temp = tempdir()?;
    let source = temp.path().join("source");
    std::fs::write(&source, b"abcde")?;
    let value = entry(5);
    let inputs = [ShardInput {
        package_path: &source,
        entry: &value,
    }];
    let layout = shard_layout(&inputs)?;
    for capacity in [1, 7, 4096] {
        for fail_after in 0..layout.final_len as usize {
            let mut writer = LogicalWriter {
                inner: BufWriter::with_capacity(
                    capacity,
                    FaultSink {
                        max_write: Some(3),
                        fail_after: Some(fail_after),
                        ..Default::default()
                    },
                ),
                position: 0,
            };
            let result = emit_front_indexed_shard(&mut writer, &inputs, &layout)
                .and_then(|_| Ok(writer.flush()?));
            assert!(
                result.is_err(),
                "capacity {capacity}, fail_after {fail_after}"
            );
            assert_eq!(writer.inner.get_ref().bytes.len(), fail_after);
        }
    }
    Ok(())
}

#[test]
fn emitter_rejects_index_offset_and_final_length_mismatches() -> Result<()> {
    let temp = tempdir()?;
    let source = temp.path().join("source");
    std::fs::write(&source, b"abcde")?;
    let value = entry(5);
    let inputs = [ShardInput {
        package_path: &source,
        entry: &value,
    }];
    for mutation in 0..3 {
        let mut layout = shard_layout(&inputs)?;
        match mutation {
            0 => layout.index_end += 1,
            1 => layout.resource_offsets[0] += 1,
            _ => layout.final_len += 1,
        }
        let mut writer = LogicalWriter {
            inner: Vec::new(),
            position: 0,
        };
        assert!(emit_front_indexed_shard(&mut writer, &inputs, &layout).is_err());
    }
    Ok(())
}

#[test]
fn independent_physical_length_rejects_truncated_and_extra_bytes() -> Result<()> {
    let temp = tempdir()?;
    let output = temp.path().join("physical.package");
    let expected = write_front_indexed_shard(&output, &[])?;
    let file = OpenOptions::new().write(true).open(output)?;
    verify_shard_length(file.metadata()?.len(), expected)?;
    for actual in [0, expected - 1, expected + 1] {
        file.set_len(actual)?;
        assert!(verify_shard_length(file.metadata()?.len(), expected).is_err());
    }
    Ok(())
}

#[test]
fn buffered_position_queries_drain_but_logical_accounting_does_not() -> Result<()> {
    let mut original = BufWriter::with_capacity(4096, Cursor::new(Vec::new()));
    original.write_all(b"abcd")?;
    assert_eq!(original.buffer().len(), 4);
    assert_eq!(original.stream_position()?, 4);
    assert!(original.buffer().is_empty());
    let mut candidate = LogicalWriter {
        inner: BufWriter::with_capacity(4096, Cursor::new(Vec::new())),
        position: 0,
    };
    candidate.write_all(b"abcd")?;
    assert_eq!(candidate.position, 4);
    assert_eq!(candidate.inner.buffer().len(), 4);
    candidate.flush()?;
    assert_eq!(candidate.inner.get_ref().get_ref(), b"abcd");
    Ok(())
}
