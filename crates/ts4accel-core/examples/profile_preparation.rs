//! Offline phase timing. Never launches the game or changes source packages.
//! Usage: cargo run --release -p ts4accel-core --example profile_preparation -- MODS WORKSPACE [--full-hash]
use anyhow::{Context, Result};
use std::{path::PathBuf, time::Instant};
use ts4accel_core::*;

fn main() -> Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let full_hash = args.get(2).is_some_and(|value| value == "--full-hash");
    anyhow::ensure!(
        args.len() == 2 || (args.len() == 3 && full_hash),
        "expected MODS WORKSPACE [--full-hash]"
    );
    let start = Instant::now();
    let mods = std::fs::canonicalize(PathBuf::from(&args[0]))?;
    let workspace = Workspace::new(PathBuf::from(&args[1]));
    let safety = SafetyPolicy::new(
        &workspace.root,
        [
            mods.clone(),
            mods.parent().context("Mods has no parent")?.to_path_buf(),
        ],
    )?;
    workspace.create(&safety)?;
    let _lock = WorkspaceLock::acquire(&workspace, &safety)?;
    WorkspaceLock::assert_no_live_game(&workspace, &safety)?;
    let cfg = mods.join("Resource.cfg");
    let resource_cfg = ResourceConfig::load(cfg.exists().then_some(cfg.as_path()))?;
    let mut phases = serde_json::Map::new();
    phases.insert(
        "initialization_ms".into(),
        (start.elapsed().as_secs_f64() * 1000.0).into(),
    );
    let mut previous = Instant::now();
    let mut record = |name: &str| {
        let now = Instant::now();
        phases.insert(
            name.into(),
            (now.duration_since(previous).as_secs_f64() * 1000.0).into(),
        );
        previous = now;
    };
    let mut db = ManifestDb::open(workspace.state.join("manifest.sqlite"))?;
    let cache = db.load_cache_with_repairs()?;
    record("manifest_open_load_ms");
    let scan = cache.scan(ScanOptions {
        mods_dir: mods,
        resource_cfg,
        full_hash,
        cache: None,
    })?;
    record("scan_ms");
    let repair_stats = db.update_scan_with_repairs(&scan)?;
    let stats = repair_stats.manifest;
    let report = scan.into_report();
    record("manifest_update_ms");
    let unchanged = stats.updated_packages == 0
        && stats.metadata_updated_packages == 0
        && stats.removed_packages == 0
        && stats.unchanged_packages == report.packages.len();
    let snapshot = if unchanged {
        load_active_resource_snapshot(&report, &workspace, &safety)?
    } else {
        None
    };
    if snapshot.is_none() {
        compile_resource_snapshot(&report, &workspace, &safety)?;
    }
    record("snapshot_ms");
    let built = build_shadow(&report, &workspace, &safety, &BuildOptions::default())?;
    record("shadow_ms");
    let checked = verify_source_metadata_unchanged(&report)?;
    record("source_fence_ms");
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"mode":"offline preparation; not game timing", "full_hash_requested":full_hash,"cache_hits":report.cache_hit_count,"cache_repairs":repair_stats.repaired_packages,"total_ms":start.elapsed().as_secs_f64()*1000.0,"phases":phases,"packages":checked,"resources":report.total_resources,"reused_shards":built.reused_output_count,"rebuilt_shards":built.rebuilt_output_count})
        )?
    );
    Ok(())
}
