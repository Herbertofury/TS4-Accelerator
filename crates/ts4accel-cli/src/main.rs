use anyhow::{bail, Result};
use clap::{Parser, Subcommand};
use game_build::inspect_game_build;
use launch_freshness::{ConfigurationSnapshot, LaunchFreshness, SourceFreshness};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use ts4accel_core::atomic::write_if_changed;
use ts4accel_core::{
    build_shadow_with_source_check, compile_resource_snapshot_with_source_check,
    load_active_resource_snapshot, load_active_resource_snapshot_expected, load_sealed_shadow,
    prewarm_package_indexes, refresh_journal_checkpoint, scan_package_inventory,
    try_reuse_manifest_from_journal, validate_snapshot, verify_journal_fence, BuildOptions,
    BuildReport, CompiledSnapshotReport, JournalFence, JournalFenceResult, JournalWarmReuse,
    ManifestDb, ResourceConfig, SafetyPolicy, ScanOptions, WarmManifestSummary, Workspace,
    WorkspaceLock,
};

mod binary_report;
mod game_build;
mod launch_freshness;
#[cfg(any(windows, test))]
mod process_wait;
#[cfg(any(windows, test))]
mod remote_module;
#[cfg(windows)]
mod windows_launch;
#[cfg(windows)]
mod windows_system_export;

#[derive(Parser, Debug)]
#[command(
    name = "ts4accel",
    version,
    about = "Read-only Sims 4 DBPF loading accelerator"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Inspect game/Simulation PE metadata and hashes without loading either binary.
    AnalyzeGame {
        #[arg(long)]
        game: PathBuf,
    },
    Doctor {
        #[arg(long)]
        mods: Option<PathBuf>,
        #[arg(long)]
        game: Option<PathBuf>,
        #[arg(long)]
        workspace: Option<PathBuf>,
    },
    Scan {
        #[arg(long)]
        mods: PathBuf,
        #[arg(long)]
        workspace: Option<PathBuf>,
        #[arg(long)]
        resource_cfg: Option<PathBuf>,
        #[arg(long, default_value_t = false)]
        full_hash: bool,
    },
    Build {
        #[arg(long)]
        mods: PathBuf,
        #[arg(long)]
        workspace: Option<PathBuf>,
        #[arg(long)]
        resource_cfg: Option<PathBuf>,
        #[arg(long, default_value_t = 1_500_000_000)]
        max_shard_bytes: u64,
        #[arg(long, default_value_t = 512)]
        max_packages_per_shard: usize,
        #[arg(long, default_value_t = 256)]
        stable_boundary_average: usize,
        #[arg(long, default_value_t = 32)]
        min_packages_per_shard: usize,
        #[arg(long, default_value_t = false)]
        full_hash: bool,
    },
    Launch {
        #[arg(long)]
        mods: PathBuf,
        #[arg(long)]
        game: PathBuf,
        #[arg(long)]
        runtime_dll: PathBuf,
        #[arg(long)]
        workspace: Option<PathBuf>,
        #[arg(long)]
        resource_cfg: Option<PathBuf>,
        #[arg(long, default_value_t = 1_500_000_000)]
        max_shard_bytes: u64,
        #[arg(long, default_value_t = 512)]
        max_packages_per_shard: usize,
        #[arg(long, default_value_t = 256)]
        stable_boundary_average: usize,
        #[arg(long, default_value_t = 32)]
        min_packages_per_shard: usize,
        /// Force full content hashing even when the NTFS file-ID/USN identity path is available.
        #[arg(long, default_value_t = false)]
        full_hash: bool,
        /// Read every generated DBPF index before launching. Useful on cold
        /// storage, but intentionally off on the unchanged warm path.
        #[arg(long, default_value_t = false)]
        prewarm_indexes: bool,
        /// Runtime policy for explicit cache-bypass flags on immutable generated packages.
        /// "normalize" removes only NO_BUFFERING/WRITE_THROUGH for read-only OPEN_EXISTING
        /// requests and retries with the game's original flags if the open fails. The safe default
        /// is "observe" until the three-way A/B harness proves normalization helps this system.
        #[arg(long, value_parser = ["off", "observe", "normalize"], default_value = "observe")]
        cache_policy: String,
        #[arg(last = true)]
        game_args: Vec<String>,
    },
    InspectSnapshot {
        #[arg(long)]
        snapshot: PathBuf,
    },
    Verify {
        #[arg(long)]
        package: PathBuf,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct RuntimeConfig {
    real_mods: PathBuf,
    shadow_mods: PathBuf,
    snapshot: PathBuf,
    workspace: PathBuf,
}

#[derive(Debug, Serialize)]
struct LaunchPreparationDiagnostics {
    schema_version: u32,
    created_unix_ms: u128,
    game_build_profile: String,
    warm_fast_path: bool,
    preparation_ms: u128,
    prewarm_ms: u128,
    prewarm_requested: bool,
    prewarm_package_count: usize,
    prewarm_index_bytes: u64,
    prewarm_mapped_packages: usize,
    prewarm_fallback_packages: usize,
    prewarm_failed_packages: usize,
    source_files_checked: usize,
    source_verification: String,
    source_package_count: usize,
    generated_package_count: usize,
    reused_generated_packages: usize,
    rebuilt_generated_packages: usize,
    resource_count: usize,
    conflict_count: usize,
    cache_policy: String,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::AnalyzeGame { game } => {
            println!(
                "{}",
                serde_json::to_string_pretty(&binary_report::run(&game)?)?
            );
            Ok(())
        }
        Command::Doctor {
            mods,
            game,
            workspace,
        } => doctor(mods, game, workspace),
        Command::Scan {
            mods,
            workspace,
            resource_cfg,
            full_hash,
        } => {
            let state = prepare(&mods, workspace, resource_cfg.as_deref(), full_hash, &[])?;
            println!(
                "Scanned {} packages, {} parsed, {} passthrough, {} resources, {} cache hits",
                state.report.packages.len(),
                state.report.parsed_count,
                state.report.passthrough_count,
                state.report.total_resources,
                state.report.cache_hit_count,
            );
            Ok(())
        }
        Command::Build {
            mods,
            workspace,
            resource_cfg,
            max_shard_bytes,
            max_packages_per_shard,
            stable_boundary_average,
            min_packages_per_shard,
            full_hash,
        } => {
            let state = prepare(&mods, workspace, resource_cfg.as_deref(), full_hash, &[])?;
            let report = build_shadow_with_source_check(
                &state.report,
                &state.workspace,
                &state.safety,
                &BuildOptions {
                    max_shard_bytes,
                    max_packages_per_shard,
                    stable_boundary_average,
                    min_packages_per_shard,
                    verify: true,
                },
                || state.sources.verify_unchanged().map(|_| ()),
            )?;
            let unchanged = state.sources.verify_unchanged()?;
            println!(
                "Source safety check: {unchanged} packages and Resource.cfg remained unchanged"
            );
            println!(
                "Built {} accelerator packages from {} source packages",
                report.output_package_count, report.source_package_count
            );
            println!("Shadow Mods: {}", report.shadow_mods.display());
            println!("Resources verified: {}", report.output_resource_count);
            println!(
                "Reused outputs: {}, rebuilt outputs: {}",
                report.reused_output_count, report.rebuilt_output_count
            );
            println!(
                "Load-order proof: {} TGI winners verified ({} conflicts)",
                report.verified_override_winners, report.conflicting_tgi_count,
            );
            if report.no_op_build {
                println!(
                    "Warm build fast path: shadow generation already complete; no files swapped"
                );
            }
            println!("Compiled snapshot: {}", state.snapshot.path.display());
            Ok(())
        }
        Command::Launch {
            mods,
            game,
            runtime_dll,
            workspace,
            resource_cfg,
            max_shard_bytes,
            max_packages_per_shard,
            stable_boundary_average,
            min_packages_per_shard,
            full_hash,
            prewarm_indexes,
            cache_policy,
            game_args,
        } => {
            let game_build = inspect_game_build(&game)?;
            println!("Game build profile: {}", game_build.profile_id);
            if !game_build.known_profile {
                println!("Unknown game build: internal resource-manager adapters are disabled; verified physical-shadow mode only");
            }
            let game_root = inferred_game_install_root(&game)
                .into_iter()
                .collect::<Vec<_>>();
            let options = BuildOptions {
                max_shard_bytes,
                max_packages_per_shard,
                stable_boundary_average,
                min_packages_per_shard,
                verify: true,
            };
            let preparation_started = Instant::now();
            let state = prepare_launch(
                &mods,
                workspace,
                resource_cfg.as_deref(),
                full_hash,
                &game_root,
                &options,
            )?;
            let preparation_ms = preparation_started.elapsed().as_millis();
            println!("Preparation completed in {preparation_ms} ms");
            println!(
                "Source safety check: {} package files remained unchanged ({})",
                state.source_files_checked, state.source_verification
            );
            if state.warm_fast_path {
                println!(
                    "Warm launch fast path: reused manifest, compiled snapshot, and sealed shadow without deserializing DBPF resource entries"
                );
            }
            let prewarm_started = Instant::now();
            let prewarm = if prewarm_indexes || !state.warm_fast_path {
                let report = prewarm_package_indexes(&state.build.shadow_mods)?;
                println!(
                    "Prewarmed {} package indexes ({} bytes; {} mapped, {} read fallback, {} skipped)",
                    report.package_count,
                    report.index_bytes_read,
                    report.mapped_prefetch_packages,
                    report.fallback_read_packages,
                    report.failed_packages.len(),
                );
                Some(report)
            } else {
                println!("Warm launch: skipped full generated-index prewarm; use --prewarm-indexes to force it");
                None
            };
            let prewarm_ms = prewarm_started.elapsed().as_millis();
            let diagnostics = LaunchPreparationDiagnostics {
                schema_version: 1,
                created_unix_ms: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
                game_build_profile: game_build.profile_id.clone(),
                warm_fast_path: state.warm_fast_path,
                preparation_ms,
                prewarm_ms,
                prewarm_requested: prewarm_indexes,
                prewarm_package_count: prewarm.as_ref().map_or(0, |value| value.package_count),
                prewarm_index_bytes: prewarm.as_ref().map_or(0, |value| value.index_bytes_read),
                prewarm_mapped_packages: prewarm
                    .as_ref()
                    .map_or(0, |value| value.mapped_prefetch_packages),
                prewarm_fallback_packages: prewarm
                    .as_ref()
                    .map_or(0, |value| value.fallback_read_packages),
                prewarm_failed_packages: prewarm
                    .as_ref()
                    .map_or(0, |value| value.failed_packages.len()),
                source_files_checked: state.source_files_checked,
                source_verification: state.source_verification.clone(),
                source_package_count: state.build.source_package_count,
                generated_package_count: state.build.output_package_count,
                reused_generated_packages: state.build.reused_output_count,
                rebuilt_generated_packages: state.build.rebuilt_output_count,
                resource_count: state.build.output_resource_count,
                conflict_count: state.build.conflicting_tgi_count,
                cache_policy: cache_policy.clone(),
            };
            let diagnostics_path = state.workspace.state.join("last-launch-preparation.json");
            state.safety.assert_write_target(&diagnostics_path)?;
            write_if_changed(&diagnostics_path, &serde_json::to_vec_pretty(&diagnostics)?)?;
            println!("Launch diagnostics: {}", diagnostics_path.display());

            let config = RuntimeConfig {
                real_mods: state.canonical_mods.clone(),
                shadow_mods: state.build.shadow_mods.clone(),
                snapshot: state.snapshot.path.clone(),
                workspace: state.workspace.root.clone(),
            };
            state
                .safety
                .assert_write_target(&state.workspace.runtime_config)?;
            write_if_changed(
                &state.workspace.runtime_config,
                &serde_json::to_vec_pretty(&config)?,
            )?;
            launch_game(
                &game,
                &runtime_dll,
                &config,
                &game_build.profile_id,
                &cache_policy,
                &game_args,
                state.freshness,
            )
        }
        Command::InspectSnapshot { snapshot } => {
            let validation = validate_snapshot(&snapshot)?;
            println!(
                "{}: {} sources, {} resources, {} unique TGIs, {} bytes",
                snapshot.display(),
                validation.source_count,
                validation.resource_count,
                validation.unique_tgi_count,
                validation.bytes,
            );
            Ok(())
        }
        Command::Verify { package } => {
            let parsed = ts4accel_core::DbpfPackage::parse(&package)?;
            println!(
                "{}: DBPF {}.{}, {} resources, index at {}, index hash {}",
                package.display(),
                parsed.header.major,
                parsed.header.minor,
                parsed.entries.len(),
                parsed.header.index_offset,
                parsed.index_hash
            );
            Ok(())
        }
    }
}

struct Environment {
    canonical_mods: PathBuf,
    workspace: Workspace,
    safety: SafetyPolicy,
    resource_cfg: ResourceConfig,
    configuration: ConfigurationSnapshot,
    lock: WorkspaceLock,
}

struct PreparedLaunch {
    canonical_mods: PathBuf,
    workspace: Workspace,
    safety: SafetyPolicy,
    _lock: WorkspaceLock,
    snapshot: CompiledSnapshotReport,
    build: BuildReport,
    source_files_checked: usize,
    warm_fast_path: bool,
    source_verification: String,
    freshness: LaunchFreshness,
}

struct Prepared {
    workspace: Workspace,
    safety: SafetyPolicy,
    _lock: WorkspaceLock,
    report: ts4accel_core::ScanReport,
    snapshot: CompiledSnapshotReport,
    sources: SourceFreshness,
}

fn initialize_environment(
    mods: &Path,
    workspace: Option<PathBuf>,
    resource_cfg: Option<&Path>,
    additional_protected_roots: &[PathBuf],
) -> Result<Environment> {
    if !mods.is_dir() {
        bail!("Mods directory does not exist: {}", mods.display());
    }
    let canonical_mods = fs::canonicalize(mods)?;
    let (resource_cfg, configuration) = ConfigurationSnapshot::load(&canonical_mods, resource_cfg)?;
    let mut protected_roots = vec![canonical_mods.clone()];
    if let Some(path) = &resource_cfg.source {
        protected_roots.push(path.clone());
    }
    if let Some(sims_documents_root) = canonical_mods.parent() {
        protected_roots.push(sims_documents_root.to_path_buf());
    }
    for root in additional_protected_roots {
        if root.exists() {
            protected_roots.push(fs::canonicalize(root)?);
        } else {
            protected_roots.push(root.clone());
        }
    }
    let workspace = Workspace::new(workspace.unwrap_or_else(default_workspace));
    let safety = SafetyPolicy::new(&workspace.root, protected_roots)?;
    workspace.create(&safety)?;
    let lock = WorkspaceLock::acquire(&workspace, &safety)?;
    WorkspaceLock::assert_no_live_game(&workspace, &safety)?;
    Ok(Environment {
        canonical_mods,
        workspace,
        safety,
        resource_cfg,
        configuration,
        lock,
    })
}

fn prepare_launch(
    mods: &Path,
    workspace: Option<PathBuf>,
    resource_cfg: Option<&Path>,
    full_hash: bool,
    additional_protected_roots: &[PathBuf],
    options: &BuildOptions,
) -> Result<PreparedLaunch> {
    let environment =
        initialize_environment(mods, workspace, resource_cfg, additional_protected_roots)?;
    let checkpoint_path = environment
        .workspace
        .state
        .join("ntfs-change-journal-checkpoint.bin");

    if !full_hash {
        match try_reuse_manifest_from_journal(
            &checkpoint_path,
            &environment.canonical_mods,
            &environment.resource_cfg,
        )? {
            JournalWarmReuse::Clean {
                summary,
                fence,
                records_scanned,
            } => {
                let snapshot = load_active_resource_snapshot_expected(
                    &summary.manifest_identity,
                    summary.package_count,
                    summary.total_resources,
                    &environment.workspace,
                    &environment.safety,
                )?;
                let shadow = load_sealed_shadow(
                    &summary,
                    &environment.workspace,
                    &environment.safety,
                    options,
                )?;
                if let (Some(snapshot), Some(build)) = (snapshot, shadow) {
                    match verify_journal_fence(fence)? {
                        JournalFenceResult::Clean {
                            fence,
                            records_scanned: fence_records,
                        } => {
                            let db = ManifestDb::open(
                                environment.workspace.state.join("manifest.sqlite"),
                            )?;
                            let inventory = db.load_inventory(&environment.canonical_mods)?;
                            anyhow::ensure!(
                                db.match_inventory(&inventory)?.as_ref() == Some(&summary),
                                "journal checkpoint no longer matches the stored source inventory; retry preparation"
                            );
                            let sources = SourceFreshness::new(
                                inventory,
                                environment.resource_cfg,
                                environment.configuration,
                            )?;
                            return Ok(PreparedLaunch {
                                canonical_mods: environment.canonical_mods,
                                workspace: environment.workspace,
                                safety: environment.safety,
                                _lock: environment.lock,
                                snapshot,
                                build,
                                source_files_checked: summary.package_count,
                                warm_fast_path: true,
                                source_verification: format!(
                                    "NTFS identity/journal checks ({} records), complete inventory and exact Resource.cfg; mandatory suspended-process recheck pending",
                                    records_scanned.saturating_add(fence_records)
                                ),
                                freshness: LaunchFreshness::new(sources, Some((checkpoint_path, fence))),
                            });
                        }
                        JournalFenceResult::Dirty(reason)
                        | JournalFenceResult::Unsupported(reason) => {
                            println!("NTFS journal launch fence declined the shortcut: {reason}");
                        }
                    }
                }
                println!("NTFS shortcut did not supply a current sealed launch; checking the full inventory");
            }
            JournalWarmReuse::Dirty(reason) => {
                println!("NTFS journal detected a relevant Mods change: {reason}");
            }
            JournalWarmReuse::Unsupported(reason) => {
                println!("NTFS journal shortcut unavailable: {reason}");
            }
        }

        let inventory =
            scan_package_inventory(&environment.canonical_mods, &environment.resource_cfg)?;
        let db = ManifestDb::open(environment.workspace.state.join("manifest.sqlite"))?;
        if let Some(summary) = db.match_inventory(&inventory)? {
            let snapshot = load_active_resource_snapshot_expected(
                &summary.manifest_identity,
                summary.package_count,
                summary.total_resources,
                &environment.workspace,
                &environment.safety,
            )?;
            let shadow = load_sealed_shadow(
                &summary,
                &environment.workspace,
                &environment.safety,
                options,
            )?;
            if let (Some(snapshot), Some(build)) = (snapshot, shadow) {
                let sources = SourceFreshness::new(
                    inventory,
                    environment.resource_cfg,
                    environment.configuration,
                )?;
                let source_files_checked = sources.inventory().packages.len();
                let journal_fence = refresh_launch_fence(&checkpoint_path, &sources, &summary)?;
                return Ok(PreparedLaunch {
                    canonical_mods: environment.canonical_mods,
                    workspace: environment.workspace,
                    safety: environment.safety,
                    _lock: environment.lock,
                    snapshot,
                    build,
                    source_files_checked,
                    warm_fast_path: true,
                    source_verification: "per-package identity, complete inventory and exact Resource.cfg; mandatory suspended-process recheck pending".to_string(),
                    freshness: LaunchFreshness::new(sources, journal_fence),
                });
            }
        }
        println!("Warm launch cache miss: running the full verified incremental preparation path");
    } else {
        println!("Full-hash launch requested: bypassing NTFS identity-based source reuse");
    }

    let state = prepare_environment(environment, full_hash)?;
    let build = build_shadow_with_source_check(
        &state.report,
        &state.workspace,
        &state.safety,
        options,
        || state.sources.verify_unchanged().map(|_| ()),
    )?;
    let source_files_checked = state.sources.verify_unchanged()?;
    let summary = WarmManifestSummary {
        manifest_identity: state.snapshot.manifest_identity.clone(),
        package_count: state.report.packages.len(),
        parsed_count: state.report.parsed_count,
        passthrough_count: state.report.passthrough_count,
        total_resources: state.report.total_resources,
    };
    let journal_fence = if full_hash {
        // Full-hash inventories must not be certified by comparing them with
        // unrelated NTFS token strings. The mandatory full check stays armed.
        None
    } else {
        refresh_launch_fence(&checkpoint_path, &state.sources, &summary)?
    };
    Ok(PreparedLaunch {
        canonical_mods: state.report.mods_dir.clone(),
        workspace: state.workspace,
        safety: state.safety,
        _lock: state._lock,
        snapshot: state.snapshot,
        build,
        source_files_checked,
        warm_fast_path: false,
        source_verification: if full_hash {
            "full content hashes, complete inventory and exact Resource.cfg; mandatory suspended-process recheck pending".to_string()
        } else {
            "incremental scan, complete inventory and exact Resource.cfg; mandatory suspended-process recheck pending".to_string()
        },
        freshness: LaunchFreshness::new(state.sources, journal_fence),
    })
}

fn refresh_launch_fence(
    checkpoint_path: &Path,
    sources: &SourceFreshness,
    summary: &WarmManifestSummary,
) -> Result<Option<(PathBuf, JournalFence)>> {
    match refresh_journal_checkpoint(
        checkpoint_path,
        sources.inventory(),
        summary,
        sources.resource_cfg(),
    ) {
        Ok(Some(report)) => println!(
            "Created NTFS checkpoint for {} packages and {} directories at USN {}",
            report.package_files, report.directories, report.next_usn
        ),
        Ok(None) => {
            // None can mean an unavailable journal OR a changed inventory. The
            // latter must never be mistaken for permission to launch old output.
            sources.verify_unchanged()?;
            println!("No NTFS checkpoint; complete suspended-process source verification remains mandatory");
            return Ok(None);
        }
        Err(error) => {
            sources.verify_unchanged()?;
            eprintln!("NTFS checkpoint unavailable; complete suspended-process source verification remains mandatory: {error:#}");
            return Ok(None);
        }
    }
    match try_reuse_manifest_from_journal(
        checkpoint_path,
        &sources.inventory().mods_dir,
        sources.resource_cfg(),
    )? {
        JournalWarmReuse::Clean {
            summary: observed,
            fence,
            ..
        } => {
            anyhow::ensure!(
                observed == *summary,
                "NTFS checkpoint summary changed while arming launch"
            );
            Ok(Some((checkpoint_path.to_path_buf(), fence)))
        }
        JournalWarmReuse::Dirty(reason) => {
            bail!("Mods changed after the NTFS checkpoint was created: {reason}")
        }
        JournalWarmReuse::Unsupported(reason) => {
            sources.verify_unchanged()?;
            eprintln!("NTFS fence unavailable; complete suspended-process source verification remains mandatory: {reason}");
            Ok(None)
        }
    }
}

fn prepare(
    mods: &Path,
    workspace: Option<PathBuf>,
    resource_cfg: Option<&Path>,
    full_hash: bool,
    additional_protected_roots: &[PathBuf],
) -> Result<Prepared> {
    let environment =
        initialize_environment(mods, workspace, resource_cfg, additional_protected_roots)?;
    prepare_environment(environment, full_hash)
}

fn prepare_environment(environment: Environment, full_hash: bool) -> Result<Prepared> {
    let Environment {
        canonical_mods,
        workspace,
        safety,
        resource_cfg,
        configuration,
        lock,
    } = environment;
    let inventory = scan_package_inventory(&canonical_mods, &resource_cfg)?;
    let mut sources = SourceFreshness::new(inventory, resource_cfg, configuration)?;
    let mut db = ManifestDb::open(workspace.state.join("manifest.sqlite"))?;
    let cache = db.load_cache_with_repairs()?;
    let scan = cache.scan(ScanOptions {
        mods_dir: canonical_mods,
        resource_cfg: sources.resource_cfg().clone(),
        full_hash,
        cache: None,
    })?;
    // No manifest/snapshot publication before the scan has been checked against
    // the leased source set and the exact configuration used to discover it.
    sources.adopt_scan(scan.report())?;
    let repair_stats = db.update_scan_with_repairs(&scan)?;
    let manifest_stats = repair_stats.manifest;
    let report = scan.into_report();
    let manifest_unchanged = manifest_stats.updated_packages == 0
        && manifest_stats.metadata_updated_packages == 0
        && manifest_stats.removed_packages == 0
        && manifest_stats.unchanged_packages == report.packages.len();
    let snapshot = if manifest_unchanged {
        match load_active_resource_snapshot(&report, &workspace, &safety)? {
            Some(snapshot) => snapshot,
            None => {
                compile_resource_snapshot_with_source_check(&report, &workspace, &safety, || {
                    sources.verify_unchanged().map(|_| ())
                })?
            }
        }
    } else {
        compile_resource_snapshot_with_source_check(&report, &workspace, &safety, || {
            sources.verify_unchanged().map(|_| ())
        })?
    };
    let summary = ScanSummary {
        mods_dir: report.mods_dir.clone(),
        package_count: report.packages.len(),
        parsed_count: report.parsed_count,
        passthrough_count: report.passthrough_count,
        total_resources: report.total_resources,
        cache_hit_count: report.cache_hit_count,
        snapshot_path: snapshot.path.clone(),
        snapshot_hash: snapshot.content_hash.clone(),
    };
    let last_scan = workspace.state.join("last-scan-summary.json");
    safety.assert_write_target(&last_scan)?;
    write_if_changed(&last_scan, &serde_json::to_vec_pretty(&summary)?)?;
    println!(
        "Manifest: {} unchanged, {} identity-only, {} reparsed ({} cache repairs), {} removed",
        manifest_stats.unchanged_packages,
        manifest_stats.metadata_updated_packages,
        manifest_stats.updated_packages,
        repair_stats.repaired_packages,
        manifest_stats.removed_packages,
    );
    println!(
        "Snapshot: {} sources, {} resources, {} unique TGIs, {} conflicts, {}",
        snapshot.source_count,
        snapshot.resource_count,
        snapshot.unique_tgi_count,
        snapshot.conflicting_tgi_count,
        if snapshot.reused {
            "reused"
        } else {
            "compiled"
        },
    );
    Ok(Prepared {
        workspace,
        safety,
        _lock: lock,
        report,
        snapshot,
        sources,
    })
}

#[derive(Debug, Serialize)]
struct ScanSummary {
    mods_dir: PathBuf,
    package_count: usize,
    parsed_count: usize,
    passthrough_count: usize,
    total_resources: usize,
    cache_hit_count: usize,
    snapshot_path: PathBuf,
    snapshot_hash: String,
}

fn doctor(mods: Option<PathBuf>, game: Option<PathBuf>, workspace: Option<PathBuf>) -> Result<()> {
    let default_mods =
        dirs::document_dir().map(|p| p.join("Electronic Arts").join("The Sims 4").join("Mods"));
    let workspace = workspace.unwrap_or_else(default_workspace);
    println!("Workspace: {}", workspace.display());
    println!(
        "Mods: {}",
        mods.or(default_mods)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "not detected".into())
    );
    match game {
        Some(path) => {
            let build = inspect_game_build(&path)?;
            println!("Game: {}", path.display());
            println!("Game build profile: {}", build.profile_id);
            println!("Executable SHA-256: {}", build.executable_sha256);
            println!("Simulation DLL: {}", build.simulation_path.display());
            println!("Simulation SHA-256: {}", build.simulation_sha256);
            if !build.known_profile {
                println!("Compatibility mode: unknown build, physical-shadow redirect only");
            }
        }
        None => println!("Game: provide --game path to TS4_x64.exe or TS4_x64_fpb.exe"),
    }
    println!("Runtime DLL: build runtime/ with scripts/build.ps1");
    Ok(())
}

fn inferred_game_install_root(game: &Path) -> Option<PathBuf> {
    // Expected layout: <The Sims 4>/Game/Bin/TS4_x64_fpb.exe.
    game.ancestors().nth(3).map(Path::to_path_buf)
}

fn default_workspace() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TS4Accelerator")
}

#[cfg(windows)]
fn launch_game(
    game: &Path,
    runtime_dll: &Path,
    config: &RuntimeConfig,
    game_build_id: &str,
    cache_policy: &str,
    game_args: &[String],
    freshness: LaunchFreshness,
) -> Result<()> {
    windows_launch::launch_suspended_and_inject(
        game,
        runtime_dll,
        config,
        game_build_id,
        cache_policy,
        game_args,
        freshness,
    )
}

#[cfg(not(windows))]
fn launch_game(
    _game: &Path,
    _runtime_dll: &Path,
    _config: &RuntimeConfig,
    _game_build_id: &str,
    _cache_policy: &str,
    _game_args: &[String],
    _freshness: LaunchFreshness,
) -> Result<()> {
    bail!("launch and injection are Windows-only; scan/build/verify remain cross-platform")
}
