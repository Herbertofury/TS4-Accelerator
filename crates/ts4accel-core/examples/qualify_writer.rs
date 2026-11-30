//! One actual production-writer invocation per process. Setup and byte checks are not timed.
#[path = "../tests/support/original_writer.rs"]
mod original;

use anyhow::{bail, Context, Result};
use std::{path::PathBuf, time::Instant};
use ts4accel_core::dbpf::{write_front_indexed_shard, DbpfPackage, ShardInput};

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 4 {
        bail!("usage: qualify_writer original|checked|cursor expected.package output.package");
    }
    let source = PathBuf::from(&args[2]);
    let output = PathBuf::from(&args[3]);
    anyhow::ensure!(source != output, "source and output must differ");
    let expected = std::fs::read(&source)?;
    let package = DbpfPackage::parse_bytes(source.clone(), &expected)?;
    let resources: Vec<_> = package
        .entries
        .iter()
        .map(|entry| ShardInput {
            package_path: &source,
            entry,
        })
        .collect();
    let writer = match args[1].as_str() {
        "original" => original::write_front_indexed_shard,
        "checked" => original::write_front_indexed_shard_checked,
        "cursor" => write_front_indexed_shard,
        _ => bail!("unknown arm"),
    };
    // Reading expected above warms source pages in every independent arm process.
    std::hint::black_box(&expected);
    let start = Instant::now();
    let returned_len = writer(&output, &resources).context("writer rejected publication")?;
    let elapsed_ns = start.elapsed().as_nanos();
    let actual = std::fs::read(&output)?;
    anyhow::ensure!(
        actual == expected,
        "output differs from independent expected bytes"
    );
    anyhow::ensure!(
        returned_len == actual.len() as u64,
        "returned length differs"
    );
    println!(
        "{}",
        serde_json::json!({
            "arm": args[1], "elapsed_ns": elapsed_ns, "resources": resources.len(),
            "bytes": actual.len(), "exact_bytes": true,
            "output_blake3": blake3::hash(&actual).to_hex().to_string(),
        })
    );
    Ok(())
}
