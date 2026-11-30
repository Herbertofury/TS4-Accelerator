use crate::atomic::write_if_changed;
use crate::dbpf::{
    write_front_indexed_shard, DbpfPackage, ResourceKey, ShardInput, DBPF_HEADER_SIZE,
    ENTRY_SIZE_NO_CONSTANTS,
};
use crate::file_identity::strong_change_token_with_hint;
use crate::manifest::WarmManifestSummary;
use crate::scanner::ScanReport;
use crate::{SafetyPolicy, Workspace};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct BuildOptions {
    pub max_shard_bytes: u64,
    pub max_packages_per_shard: usize,
    /// Average package count between content-defined shard boundaries.
    /// Stable path-derived anchors keep insertions and deletions local.
    pub stable_boundary_average: usize,
    pub min_packages_per_shard: usize,
    pub verify: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            max_shard_bytes: 1_500_000_000,
            max_packages_per_shard: 512,
            stable_boundary_average: 256,
            min_packages_per_shard: 32,
            verify: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedUnit {
    pub priority: i32,
    pub ordinal: usize,
    pub kind: String,
    pub source_indices: Vec<usize>,
    pub estimated_bytes: u64,
    pub content_hash: String,
    pub output_relative: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShardPlan {
    pub units: Vec<PlannedUnit>,
    pub source_package_count: usize,
    pub output_package_count: usize,
    pub format_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LoadOrderProof {
    pub source_package_count: usize,
    pub known_resource_occurrences: usize,
    pub unique_tgi_count: usize,
    pub conflicting_tgi_count: usize,
    pub verified_winner_count: usize,
    pub passthrough_unparsed_count: usize,
    pub source_order_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildReport {
    pub source_package_count: usize,
    pub output_package_count: usize,
    pub merged_source_count: usize,
    pub passthrough_source_count: usize,
    pub reused_output_count: usize,
    pub rebuilt_output_count: usize,
    pub source_resource_count: usize,
    pub output_resource_count: usize,
    pub shadow_mods: PathBuf,
    pub plan_path: PathBuf,
    pub load_order_proof_path: PathBuf,
    pub verified_override_winners: usize,
    pub conflicting_tgi_count: usize,
    pub no_op_build: bool,
}

const SHARD_FORMAT_VERSION: u32 = 6;
const SHADOW_SEAL_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SealedOutput {
    relative_path: PathBuf,
    size_bytes: u64,
    modified_ns: u128,
    integrity_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ShadowSeal {
    version: u32,
    shard_format_version: u32,
    manifest_identity: String,
    options_identity: String,
    resource_cfg_hash: String,
    outputs: Vec<SealedOutput>,
    report: BuildReport,
}

/// Reuse a fully built and previously verified physical shadow without loading
/// any cached DBPF entry vectors. This is the warm-launch bridge between the
/// lightweight package inventory and the game launcher.
pub fn load_sealed_shadow(
    summary: &WarmManifestSummary,
    workspace: &Workspace,
    safety: &SafetyPolicy,
    options: &BuildOptions,
) -> Result<Option<BuildReport>> {
    let seal_path = workspace.state.join("shadow-seal.json");
    let bytes = match fs::read(&seal_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Ok(None),
    };
    let seal: ShadowSeal = match serde_json::from_slice(&bytes) {
        Ok(seal) => seal,
        Err(_) => return Ok(None),
    };
    if seal.version != SHADOW_SEAL_VERSION
        || seal.shard_format_version != SHARD_FORMAT_VERSION
        || seal.manifest_identity != summary.manifest_identity
        || seal.options_identity != build_options_identity(options)
        || seal.report.source_package_count != summary.package_count
        || seal.report.source_resource_count != summary.total_resources
        || seal.report.output_resource_count != summary.total_resources
        || seal.report.output_package_count != seal.outputs.len()
    {
        return Ok(None);
    }

    let expected_shadow = safety.assert_write_target(&workspace.shadow_mods)?;
    let sealed_shadow = match safety.assert_write_target(&seal.report.shadow_mods) {
        Ok(path) => path,
        Err(_) => return Ok(None),
    };
    if sealed_shadow != expected_shadow {
        return Ok(None);
    }
    let expected_plan = safety.assert_write_target(workspace.state.join("last-plan.json"))?;
    let sealed_plan = match safety.assert_write_target(&seal.report.plan_path) {
        Ok(path) => path,
        Err(_) => return Ok(None),
    };
    let expected_proof =
        safety.assert_write_target(workspace.state.join("load-order-proof.json"))?;
    let sealed_proof = match safety.assert_write_target(&seal.report.load_order_proof_path) {
        Ok(path) => path,
        Err(_) => return Ok(None),
    };
    if sealed_plan != expected_plan
        || sealed_proof != expected_proof
        || !expected_plan.is_file()
        || !expected_proof.is_file()
    {
        return Ok(None);
    }

    let resource_cfg = workspace.shadow_mods.join("Resource.cfg");
    let resource_cfg_bytes = match fs::read(&resource_cfg) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(None),
    };
    if blake3::hash(&resource_cfg_bytes).to_hex().to_string() != seal.resource_cfg_hash {
        return Ok(None);
    }

    let expected_outputs = seal
        .outputs
        .iter()
        .map(|output| output.relative_path.clone())
        .collect::<HashSet<_>>();
    if expected_outputs.len() != seal.outputs.len() {
        return Ok(None);
    }
    for output in &seal.outputs {
        if !is_safe_relative_path(&output.relative_path) {
            return Ok(None);
        }
        let path = workspace.shadow_mods.join(&output.relative_path);
        let metadata = match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => metadata,
            _ => return Ok(None),
        };
        if metadata.len() != output.size_bytes
            || metadata_modified_ns(&metadata) != output.modified_ns
        {
            return Ok(None);
        }
        let token = match strong_change_token_with_hint(
            &path,
            output.integrity_token.starts_with("blake3:"),
            metadata.len(),
        ) {
            Ok(token) => token,
            Err(_) => return Ok(None),
        };
        if token != output.integrity_token {
            return Ok(None);
        }
    }
    let actual_outputs = match collect_relative_packages(&workspace.shadow_mods) {
        Ok(paths) => paths,
        Err(_) => return Ok(None),
    };
    if actual_outputs != expected_outputs {
        return Ok(None);
    }

    let mut report = seal.report;
    report.reused_output_count = report.output_package_count;
    report.rebuilt_output_count = 0;
    report.no_op_build = true;
    Ok(Some(report))
}

pub fn plan_shards(report: &ScanReport, options: &BuildOptions) -> ShardPlan {
    let mut raw_units: Vec<(i32, String, Vec<usize>, u64)> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_keys = HashSet::<ResourceKey>::new();
    let mut current_bytes = 0u64;
    let mut current_priority = None;

    fn flush_current(
        units: &mut Vec<(i32, String, Vec<usize>, u64)>,
        current: &mut Vec<usize>,
        current_bytes: &mut u64,
        current_priority: &mut Option<i32>,
    ) {
        if current.is_empty() {
            return;
        }
        let priority = current_priority.unwrap_or(500);
        units.push((
            priority,
            "shard".to_string(),
            std::mem::take(current),
            *current_bytes,
        ));
        *current_bytes = 0;
        *current_priority = None;
    }

    for (index, record) in report.packages.iter().enumerate() {
        let estimated_package_bytes = record
            .package
            .as_ref()
            .map(estimate_package_in_shard)
            .unwrap_or(record.size_bytes);
        let passthrough = record.package.is_none()
            || record
                .package
                .as_ref()
                .map(|package| package.duplicate_keys_inside_package)
                .unwrap_or(false)
            || estimated_package_bytes > options.max_shard_bytes
            || estimated_package_bytes > u32::MAX as u64;
        if passthrough {
            flush_current(
                &mut raw_units,
                &mut current,
                &mut current_bytes,
                &mut current_priority,
            );
            current_keys.clear();
            raw_units.push((
                record.priority,
                "passthrough".to_string(),
                vec![index],
                record.size_bytes,
            ));
            continue;
        }

        let package = record.package.as_ref().expect("checked above");
        let keys: HashSet<_> = package.entries.iter().map(|entry| entry.key).collect();
        let estimated = estimated_package_bytes;
        let priority_changed = current_priority
            .map(|priority| priority != record.priority)
            .unwrap_or(false);
        let conflicts = keys.iter().any(|key| current_keys.contains(key));
        let too_large = current_bytes.saturating_add(estimated) > options.max_shard_bytes;
        let too_many = current.len() >= options.max_packages_per_shard;
        let stable_boundary = current.len() >= options.min_packages_per_shard
            && is_stable_boundary(record, options.stable_boundary_average);
        if priority_changed || conflicts || too_large || too_many || stable_boundary {
            flush_current(
                &mut raw_units,
                &mut current,
                &mut current_bytes,
                &mut current_priority,
            );
            current_keys.clear();
        }
        current_priority = Some(record.priority);
        current.push(index);
        current_bytes = current_bytes.saturating_add(estimated);
        current_keys.extend(keys);
    }
    flush_current(
        &mut raw_units,
        &mut current,
        &mut current_bytes,
        &mut current_priority,
    );

    let mut priority_sequences = HashMap::<i32, usize>::new();
    let units = raw_units
        .into_iter()
        .enumerate()
        .map(
            |(ordinal, (priority, kind, source_indices, estimated_bytes))| {
                let sequence = priority_sequences.entry(priority).or_default();
                let output_relative = PathBuf::from("__TS4Accel")
                    .join(priority_directory(priority))
                    .join(format!("{:08}_{}.package", *sequence, kind));
                *sequence += 1;

                let mut hasher = blake3::Hasher::new();
                hasher.update(b"ts4accel-shard-format-v6-real-world-layout-proof");
                hasher.update(&priority.to_le_bytes());
                hasher.update(kind.as_bytes());
                for source_index in &source_indices {
                    let record = &report.packages[*source_index];
                    hasher.update(&(record.fingerprint.len() as u64).to_le_bytes());
                    hasher.update(record.fingerprint.as_bytes());
                }
                PlannedUnit {
                    priority,
                    ordinal,
                    kind,
                    source_indices,
                    estimated_bytes,
                    content_hash: hasher.finalize().to_hex().to_string(),
                    output_relative,
                }
            },
        )
        .collect::<Vec<_>>();

    ShardPlan {
        output_package_count: units.len(),
        source_package_count: report.packages.len(),
        units,
        format_version: SHARD_FORMAT_VERSION,
    }
}

fn is_stable_boundary(record: &crate::scanner::PackageRecord, average: usize) -> bool {
    if average <= 1 {
        return true;
    }
    let normalized = record
        .relative_path
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
    let hash = blake3::hash(normalized.as_bytes());
    let mut prefix = [0u8; 8];
    prefix.copy_from_slice(&hash.as_bytes()[..8]);
    (u64::from_le_bytes(prefix) % average as u64) == 0
}

fn validate_build_options(options: &BuildOptions) -> Result<()> {
    if options.max_shard_bytes == 0 {
        bail!("max_shard_bytes must be greater than zero");
    }
    if options.max_shard_bytes > u32::MAX as u64 {
        bail!(
            "max_shard_bytes cannot exceed the DBPF 32-bit address limit ({})",
            u32::MAX
        );
    }
    if options.max_packages_per_shard == 0 {
        bail!("max_packages_per_shard must be greater than zero");
    }
    if options.stable_boundary_average == 0 {
        bail!("stable_boundary_average must be greater than zero");
    }
    if options.min_packages_per_shard == 0 {
        bail!("min_packages_per_shard must be greater than zero");
    }
    if options.min_packages_per_shard > options.max_packages_per_shard {
        bail!("min_packages_per_shard cannot exceed max_packages_per_shard");
    }
    Ok(())
}

fn recover_shadow_transaction(workspace: &Workspace, safety: &SafetyPolicy) -> Result<()> {
    let active = workspace.root.join("shadow");
    let old = workspace.root.join("shadow.old");
    let next = workspace.root.join("shadow.next");
    safety.assert_write_target(&active)?;
    safety.assert_write_target(&old)?;
    safety.assert_write_target(&next)?;

    if !active.exists() && old.exists() {
        fs::rename(&old, &active).with_context(|| {
            format!(
                "restore interrupted shadow transaction: {}",
                active.display()
            )
        })?;
    }
    if next.exists() {
        fs::remove_dir_all(&next)
            .with_context(|| format!("remove incomplete shadow transaction: {}", next.display()))?;
    }
    Ok(())
}

pub fn build_shadow(
    report: &ScanReport,
    workspace: &Workspace,
    safety: &SafetyPolicy,
    options: &BuildOptions,
) -> Result<BuildReport> {
    build_shadow_with_source_check(report, workspace, safety, options, || Ok(()))
}

/// Build with an authoritative caller-owned configuration/inventory check at
/// publication boundaries. The original API remains available for callers that
/// own their source snapshot by other means.
pub fn build_shadow_with_source_check(
    report: &ScanReport,
    workspace: &Workspace,
    safety: &SafetyPolicy,
    options: &BuildOptions,
    mut check_sources: impl FnMut() -> Result<()>,
) -> Result<BuildReport> {
    validate_build_options(options)?;
    workspace.create(safety)?;
    recover_shadow_transaction(workspace, safety)?;
    let plan = plan_shards(report, options);
    let load_order_proof = prove_load_order(report, &plan)?;
    let load_order_proof_path = workspace.state.join("load-order-proof.json");
    let previous_plan = read_previous_plan(&workspace.state.join("last-plan.json"));
    let previous_by_hash: HashMap<&str, &PlannedUnit> = previous_plan
        .as_ref()
        .map(|previous| {
            previous
                .units
                .iter()
                .map(|unit| (unit.content_hash.as_str(), unit))
                .collect()
        })
        .unwrap_or_default();

    let expected_resource_cfg = render_resource_cfg(&plan);
    let equivalent_complete_shadow = previous_plan
        .as_ref()
        .map(|previous| plans_equivalent(previous, &plan))
        .unwrap_or(false)
        && shadow_generation_is_complete(&workspace.shadow_mods, &plan, &expected_resource_cfg);
    let current_summary = WarmManifestSummary {
        manifest_identity: crate::snapshot::compute_manifest_identity(report),
        package_count: report.packages.len(),
        parsed_count: report.parsed_count,
        passthrough_count: report.passthrough_count,
        total_resources: report.total_resources,
    };
    let seal_is_valid = load_sealed_shadow(&current_summary, workspace, safety, options)?.is_some();
    // Never reuse a previous physical output across shard-format versions, even
    // if its source-package fingerprints happen to match. Format changes can
    // alter DBPF index layout while preserving all semantic resources.
    let mut allow_previous_output_reuse = previous_plan_allows_output_reuse(previous_plan.as_ref());
    if equivalent_complete_shadow && seal_is_valid {
        let verified =
            !options.verify || verify_shadow(report, &plan, &workspace.shadow_mods).is_ok();
        if verified {
            let passthrough_source_count = plan
                .units
                .iter()
                .filter(|unit| unit.kind == "passthrough")
                .map(|unit| unit.source_indices.len())
                .sum::<usize>();
            safety.assert_write_target(&load_order_proof_path)?;
            crate::scanner::verify_source_metadata_unchanged(report)?;
            check_sources()?;
            write_if_changed(
                &load_order_proof_path,
                &serde_json::to_vec_pretty(&load_order_proof)?,
            )?;
            let build_report = BuildReport {
                source_package_count: report.packages.len(),
                output_package_count: plan.output_package_count,
                merged_source_count: report.packages.len() - passthrough_source_count,
                passthrough_source_count,
                reused_output_count: plan.output_package_count,
                rebuilt_output_count: 0,
                source_resource_count: report.total_resources,
                output_resource_count: report.total_resources,
                shadow_mods: workspace.shadow_mods.clone(),
                plan_path: workspace.state.join("last-plan.json"),
                load_order_proof_path: load_order_proof_path.clone(),
                verified_override_winners: load_order_proof.verified_winner_count,
                conflicting_tgi_count: load_order_proof.conflicting_tgi_count,
                no_op_build: true,
            };
            write_shadow_seal(
                &crate::snapshot::compute_manifest_identity(report),
                workspace,
                safety,
                options,
                &plan,
                &build_report,
                &mut check_sources,
            )?;
            return Ok(build_report);
        }
        // A complete-looking cache that fails byte-for-byte validation is never
        // reused. Rebuild every output into the transactional shadow.next tree.
        allow_previous_output_reuse = false;
    } else if equivalent_complete_shadow {
        // The layout looks complete but its cryptographic/USN seal is absent or
        // mismatched. Treat the entire cache as untrusted and rebuild it.
        allow_previous_output_reuse = false;
    }

    let next_root = workspace.root.join("shadow.next");
    let next_mods = next_root.join("Mods");
    safety.assert_write_target(&next_root)?;
    if next_root.exists() {
        fs::remove_dir_all(&next_root)?;
    }
    fs::create_dir_all(&next_mods)?;

    let mut output_resource_count = 0usize;
    let mut merged_source_count = 0usize;
    let mut passthrough_source_count = 0usize;
    let mut reused_output_count = 0usize;
    let mut rebuilt_output_count = 0usize;

    for unit in &plan.units {
        let output = next_mods.join(&unit.output_relative);
        safety.assert_write_target(&output)?;
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }

        let expected_resources = unit
            .source_indices
            .iter()
            .filter_map(|index| report.packages[*index].package.as_ref())
            .map(|package| package.entries.len())
            .sum::<usize>();

        let reused = allow_previous_output_reuse
            .then(|| previous_by_hash.get(unit.content_hash.as_str()))
            .flatten()
            .map(|old_unit| workspace.shadow_mods.join(&old_unit.output_relative))
            .filter(|old_path| old_path.is_file())
            .map(|old_path| reuse_file(&old_path, &output))
            .transpose()?
            .unwrap_or(false);

        if reused {
            reused_output_count += 1;
            output_resource_count += expected_resources;
            if unit.kind == "passthrough" {
                passthrough_source_count += unit.source_indices.len();
            } else {
                merged_source_count += unit.source_indices.len();
            }
            continue;
        }

        rebuilt_output_count += 1;
        if unit.kind == "passthrough" {
            let source = &report.packages[unit.source_indices[0]].canonical_path;
            fs::copy(source, &output).with_context(|| {
                format!(
                    "copy passthrough package {} -> {}",
                    source.display(),
                    output.display()
                )
            })?;
            passthrough_source_count += 1;
            output_resource_count += expected_resources;
        } else {
            let mut inputs = Vec::new();
            for source_index in &unit.source_indices {
                let record = &report.packages[*source_index];
                let package = record
                    .package
                    .as_ref()
                    .context("planned shard source is missing parsed package")?;
                for entry in &package.entries {
                    inputs.push(ShardInput {
                        package_path: &record.canonical_path,
                        entry,
                    });
                }
            }
            write_front_indexed_shard(&output, &inputs)?;
            output_resource_count += inputs.len();
            merged_source_count += unit.source_indices.len();
        }
    }

    let resource_cfg_path = next_mods.join("Resource.cfg");
    safety.assert_write_target(&resource_cfg_path)?;
    write_if_changed(&resource_cfg_path, expected_resource_cfg.as_bytes())?;

    if options.verify {
        verify_shadow(report, &plan, &next_mods)?;
    }
    crate::scanner::verify_source_metadata_unchanged(report)?;

    let active_shadow_root = workspace.root.join("shadow");
    let old_shadow_root = workspace.root.join("shadow.old");
    safety.assert_write_target(&active_shadow_root)?;
    safety.assert_write_target(&old_shadow_root)?;
    let previous_state = [
        "last-plan.json",
        "load-order-proof.json",
        "shadow-seal.json",
    ]
    .into_iter()
    .map(|name| {
        let path = workspace.state.join(name);
        safety.assert_write_target(&path)?;
        let bytes = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error).context("read previous shadow publication state"),
        };
        Ok((path, bytes))
    })
    .collect::<Result<Vec<_>>>()?;
    // The complete source set/configuration must still match after shard I/O
    // and immediately before publishing a new active generation.
    check_sources()?;
    if old_shadow_root.exists() {
        fs::remove_dir_all(&old_shadow_root)?;
    }
    if active_shadow_root.exists() {
        fs::rename(&active_shadow_root, &old_shadow_root).with_context(|| {
            format!(
                "stage previous verified shadow for rollback: {}",
                active_shadow_root.display()
            )
        })?;
    }
    if let Err(error) = fs::rename(&next_root, &active_shadow_root) {
        if old_shadow_root.exists() && !active_shadow_root.exists() {
            let _ = fs::rename(&old_shadow_root, &active_shadow_root);
        }
        return Err(error).with_context(|| {
            format!(
                "commit verified shadow transaction: {}",
                active_shadow_root.display()
            )
        });
    }

    let finalize = (|| -> Result<BuildReport> {
        let plan_path = workspace.state.join("last-plan.json");
        safety.assert_write_target(&plan_path)?;
        write_if_changed(&plan_path, &serde_json::to_vec_pretty(&plan)?)?;
        safety.assert_write_target(&load_order_proof_path)?;
        write_if_changed(
            &load_order_proof_path,
            &serde_json::to_vec_pretty(&load_order_proof)?,
        )?;

        let build_report = BuildReport {
            source_package_count: report.packages.len(),
            output_package_count: plan.output_package_count,
            merged_source_count,
            passthrough_source_count,
            reused_output_count,
            rebuilt_output_count,
            source_resource_count: report.total_resources,
            output_resource_count,
            shadow_mods: active_shadow_root.join("Mods"),
            plan_path,
            load_order_proof_path: load_order_proof_path.clone(),
            verified_override_winners: load_order_proof.verified_winner_count,
            conflicting_tgi_count: load_order_proof.conflicting_tgi_count,
            no_op_build: false,
        };
        write_shadow_seal(
            &crate::snapshot::compute_manifest_identity(report),
            workspace,
            safety,
            options,
            &plan,
            &build_report,
            &mut check_sources,
        )?;
        Ok(build_report)
    })();

    match finalize {
        Ok(build_report) => {
            if old_shadow_root.exists() {
                fs::remove_dir_all(&old_shadow_root)?;
            }
            Ok(build_report)
        }
        Err(error) => {
            let rollback = (|| -> Result<()> {
                fs::remove_dir_all(&active_shadow_root)?;
                if old_shadow_root.exists() {
                    fs::rename(&old_shadow_root, &active_shadow_root)?;
                }
                for (path, bytes) in previous_state {
                    safety.assert_write_target(&path)?;
                    if let Some(bytes) = bytes {
                        write_if_changed(&path, &bytes)?;
                    } else {
                        match fs::remove_file(&path) {
                            Ok(()) => {}
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                            Err(error) => {
                                return Err(error)
                                    .context("remove rejected shadow publication state")
                            }
                        }
                    }
                }
                Ok(())
            })();
            if let Err(rollback_error) = rollback {
                return Err(error.context(format!(
                    "shadow publication failed and rollback could not be completed: {rollback_error:#}"
                )));
            }
            Err(error).context("finalize verified shadow transaction")
        }
    }
}

fn write_shadow_seal(
    manifest_identity: &str,
    workspace: &Workspace,
    safety: &SafetyPolicy,
    options: &BuildOptions,
    plan: &ShardPlan,
    report: &BuildReport,
    check_sources: &mut impl FnMut() -> Result<()>,
) -> Result<()> {
    let resource_cfg_path = workspace.shadow_mods.join("Resource.cfg");
    let resource_cfg = fs::read(&resource_cfg_path).with_context(|| {
        format!(
            "read generated Resource.cfg: {}",
            resource_cfg_path.display()
        )
    })?;
    let mut outputs = Vec::with_capacity(plan.units.len());
    for unit in &plan.units {
        let path = workspace.shadow_mods.join(&unit.output_relative);
        let metadata = fs::metadata(&path)
            .with_context(|| format!("inspect sealed shadow output: {}", path.display()))?;
        outputs.push(SealedOutput {
            relative_path: unit.output_relative.clone(),
            size_bytes: metadata.len(),
            modified_ns: metadata_modified_ns(&metadata),
            integrity_token: strong_change_token_with_hint(&path, false, metadata.len())?,
        });
    }
    let seal = ShadowSeal {
        version: SHADOW_SEAL_VERSION,
        shard_format_version: SHARD_FORMAT_VERSION,
        manifest_identity: manifest_identity.to_string(),
        options_identity: build_options_identity(options),
        resource_cfg_hash: blake3::hash(&resource_cfg).to_hex().to_string(),
        outputs,
        report: report.clone(),
    };
    let seal_path = workspace.state.join("shadow-seal.json");
    safety.assert_write_target(&seal_path)?;
    check_sources()?;
    write_if_changed(&seal_path, &serde_json::to_vec_pretty(&seal)?)?;
    Ok(())
}

fn build_options_identity(options: &BuildOptions) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ts4accel-build-options-v1");
    hasher.update(&options.max_shard_bytes.to_le_bytes());
    hasher.update(&(options.max_packages_per_shard as u64).to_le_bytes());
    hasher.update(&(options.stable_boundary_average as u64).to_le_bytes());
    hasher.update(&(options.min_packages_per_shard as u64).to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

fn metadata_modified_ns(metadata: &fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_nanos())
        .unwrap_or_default()
}

fn is_safe_relative_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn prove_load_order(report: &ScanReport, plan: &ShardPlan) -> Result<LoadOrderProof> {
    let flattened = plan
        .units
        .iter()
        .flat_map(|unit| unit.source_indices.iter().copied())
        .collect::<Vec<_>>();
    let expected_indices = (0..report.packages.len()).collect::<Vec<_>>();
    if flattened != expected_indices {
        bail!("accelerator plan does not preserve source package precedence order");
    }

    for unit in &plan.units {
        if unit.kind == "passthrough" {
            if unit.source_indices.len() != 1 {
                bail!("passthrough plan unit must contain exactly one source package");
            }
            continue;
        }
        let mut generated_keys = HashSet::<ResourceKey>::new();
        for source_index in &unit.source_indices {
            let record = report
                .packages
                .get(*source_index)
                .context("shard plan references a missing source package")?;
            let package = record
                .package
                .as_ref()
                .context("merge shard contains an unparsed source package")?;
            for entry in &package.entries {
                if !generated_keys.insert(entry.key) {
                    bail!(
                        "merge shard {} would contain duplicate TGI {}",
                        unit.output_relative.display(),
                        entry.key.display_hex()
                    );
                }
            }
        }
    }

    let mut expected_winners = HashMap::<ResourceKey, (usize, u32)>::new();
    let mut occurrence_counts = HashMap::<ResourceKey, usize>::new();
    let mut known_resource_occurrences = 0usize;
    let mut passthrough_unparsed_count = 0usize;
    for (source_index, record) in report.packages.iter().enumerate() {
        match &record.package {
            Some(package) => {
                for entry in &package.entries {
                    known_resource_occurrences += 1;
                    *occurrence_counts.entry(entry.key).or_default() += 1;
                    expected_winners.insert(entry.key, (source_index, entry.source_entry_index));
                }
            }
            None => passthrough_unparsed_count += 1,
        }
    }

    let mut projected_winners = HashMap::<ResourceKey, (usize, u32)>::new();
    let mut order_hasher = blake3::Hasher::new();
    order_hasher.update(b"ts4accel-load-order-proof-v1");
    for unit in &plan.units {
        order_hasher.update(&unit.priority.to_le_bytes());
        order_hasher.update(unit.output_relative.to_string_lossy().as_bytes());
        for source_index in &unit.source_indices {
            let record = &report.packages[*source_index];
            order_hasher.update(&record.load_sequence.to_le_bytes());
            order_hasher.update(record.fingerprint.as_bytes());
            if let Some(package) = &record.package {
                for entry in &package.entries {
                    projected_winners.insert(entry.key, (*source_index, entry.source_entry_index));
                }
            }
        }
    }

    if expected_winners != projected_winners {
        bail!("accelerator plan changes at least one known TGI override winner");
    }
    let conflicting_tgi_count = occurrence_counts
        .values()
        .filter(|count| **count > 1)
        .count();
    Ok(LoadOrderProof {
        source_package_count: report.packages.len(),
        known_resource_occurrences,
        unique_tgi_count: expected_winners.len(),
        conflicting_tgi_count,
        verified_winner_count: expected_winners.len(),
        passthrough_unparsed_count,
        source_order_hash: order_hasher.finalize().to_hex().to_string(),
    })
}

fn render_resource_cfg(plan: &ShardPlan) -> String {
    let mut output = String::new();
    let mut current_priority = None;
    for unit in &plan.units {
        if current_priority != Some(unit.priority) {
            output.push_str(&format!("Priority {}\r\n", unit.priority));
            current_priority = Some(unit.priority);
        }
        let relative = unit.output_relative.to_string_lossy().replace('\\', "/");
        output.push_str("PackedFile ");
        output.push_str(&relative);
        output.push_str("\r\n");
    }
    output
}

fn previous_plan_allows_output_reuse(previous: Option<&ShardPlan>) -> bool {
    previous
        .map(|plan| plan.format_version == SHARD_FORMAT_VERSION)
        .unwrap_or(false)
}

fn plans_equivalent(previous: &ShardPlan, next: &ShardPlan) -> bool {
    previous.format_version == next.format_version
        && previous.source_package_count == next.source_package_count
        && previous.output_package_count == next.output_package_count
        && previous.units.len() == next.units.len()
        && previous.units.iter().zip(&next.units).all(|(left, right)| {
            left.priority == right.priority
                && left.ordinal == right.ordinal
                && left.kind == right.kind
                && left.source_indices == right.source_indices
                && left.content_hash == right.content_hash
                && left.output_relative == right.output_relative
        })
}

fn shadow_generation_is_complete(mods: &Path, plan: &ShardPlan, resource_cfg: &str) -> bool {
    if fs::read(mods.join("Resource.cfg")).ok().as_deref() != Some(resource_cfg.as_bytes()) {
        return false;
    }
    let expected = plan
        .units
        .iter()
        .map(|unit| unit.output_relative.clone())
        .collect::<HashSet<_>>();
    collect_relative_packages(mods)
        .map(|actual| actual == expected)
        .unwrap_or(false)
}

fn collect_relative_packages(root: &Path) -> Result<HashSet<PathBuf>> {
    let mut packages = HashSet::new();
    for item in WalkDir::new(root).follow_links(false).into_iter() {
        let item = item.with_context(|| format!("walk generated shadow: {}", root.display()))?;
        if !item.file_type().is_file()
            || !item
                .path()
                .extension()
                .map(|extension| extension.eq_ignore_ascii_case("package"))
                .unwrap_or(false)
        {
            continue;
        }
        let relative = item
            .path()
            .strip_prefix(root)
            .context("generated package escaped shadow root")?
            .to_path_buf();
        if !is_safe_relative_path(&relative) || !packages.insert(relative) {
            bail!("invalid or duplicate generated package path");
        }
    }
    Ok(packages)
}

fn priority_directory(priority: i32) -> String {
    if priority < 0 {
        format!("N{:010}", -(priority as i64))
    } else {
        format!("P{:010}", priority as u32)
    }
}

fn verify_shadow(report: &ScanReport, plan: &ShardPlan, shadow_mods: &Path) -> Result<()> {
    let mut parsed_resource_count = 0usize;
    let mut package_count = 0usize;
    for unit in &plan.units {
        let output = shadow_mods.join(&unit.output_relative);
        if !output.is_file() {
            bail!("shadow verification failed: missing {}", output.display());
        }
        package_count += 1;

        let expected_entries = unit
            .source_indices
            .iter()
            .flat_map(|index| {
                let record = &report.packages[*index];
                record
                    .package
                    .as_ref()
                    .into_iter()
                    .flat_map(move |package| {
                        package.entries.iter().map(move |entry| (record, entry))
                    })
            })
            .collect::<Vec<_>>();

        match DbpfPackage::parse(&output) {
            Ok(package) => {
                if unit.kind != "passthrough" && package.duplicate_keys_inside_package {
                    bail!(
                        "shadow verification failed for {}: generated merge shard contains duplicate TGIs",
                        output.display()
                    );
                }
                parsed_resource_count = parsed_resource_count
                    .checked_add(package.entries.len())
                    .context("shadow resource count overflow")?;
                if package.entries.len() != expected_entries.len() {
                    bail!(
                        "shadow verification failed for {}: expected {} resources, parsed {}",
                        output.display(),
                        expected_entries.len(),
                        package.entries.len()
                    );
                }

                let mut output_file = File::open(&output).with_context(|| {
                    format!(
                        "open generated package for byte verification: {}",
                        output.display()
                    )
                })?;
                let mut source_files = HashMap::<PathBuf, File>::new();
                for (position, (actual, (record, expected))) in package
                    .entries
                    .iter()
                    .zip(expected_entries.iter())
                    .enumerate()
                {
                    if actual.key != expected.key
                        || actual.stored_size != expected.stored_size
                        || actual.uncompressed_size != expected.uncompressed_size
                        || actual.compression_type != expected.compression_type
                        || actual.committed != expected.committed
                    {
                        bail!(
                            "shadow verification failed for {} resource {} ({}): index metadata differs from source {}",
                            output.display(),
                            position,
                            expected.key.display_hex(),
                            record.canonical_path.display()
                        );
                    }
                    let source_file = match source_files.entry(record.canonical_path.clone()) {
                        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::hash_map::Entry::Vacant(entry) => {
                            entry.insert(File::open(&record.canonical_path).with_context(|| {
                                format!(
                                    "open source package for byte verification: {}",
                                    record.canonical_path.display()
                                )
                            })?)
                        }
                    };
                    if !ranges_equal(
                        source_file,
                        expected.source_offset as u64,
                        &mut output_file,
                        actual.source_offset as u64,
                        expected.stored_size as u64,
                    )? {
                        bail!(
                            "shadow verification failed for {} resource {} ({}): compressed payload differs from source {}",
                            output.display(),
                            position,
                            expected.key.display_hex(),
                            record.canonical_path.display()
                        );
                    }
                }
            }
            Err(error) if unit.kind == "passthrough" => {
                let source = &report.packages[unit.source_indices[0]];
                if source.package.is_some() {
                    return Err(error).with_context(|| {
                        format!("verify parsed passthrough DBPF: {}", output.display())
                    });
                }
                if !files_equal(&source.canonical_path, &output)? {
                    bail!(
                        "shadow verification failed: unparsed passthrough output {} differs from source {}",
                        output.display(),
                        source.canonical_path.display()
                    );
                }
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("verify output DBPF: {}", output.display()));
            }
        }
    }
    if package_count != plan.output_package_count {
        bail!(
            "shadow verification failed: expected {} package files, checked {}",
            plan.output_package_count,
            package_count
        );
    }
    if parsed_resource_count != report.total_resources {
        bail!(
            "shadow verification failed: expected {} known resources, parsed {}",
            report.total_resources,
            parsed_resource_count
        );
    }
    Ok(())
}

fn ranges_equal(
    left: &mut File,
    left_offset: u64,
    right: &mut File,
    right_offset: u64,
    length: u64,
) -> Result<bool> {
    left.seek(SeekFrom::Start(left_offset))?;
    right.seek(SeekFrom::Start(right_offset))?;
    let mut remaining = length;
    // Preserve full byte-for-byte verification while avoiding two 1 MiB
    // zero-filled allocations for every tiny resource. Large payloads retain
    // the existing bounded streaming behavior; zero-length entries allocate
    // nothing and the loop remains empty.
    let buffer_size = usize::try_from(length.min(1024 * 1024))?;
    let mut left_buffer = vec![0u8; buffer_size];
    let mut right_buffer = vec![0u8; buffer_size];
    while remaining > 0 {
        let amount = usize::try_from(remaining.min(left_buffer.len() as u64))?;
        left.read_exact(&mut left_buffer[..amount])?;
        right.read_exact(&mut right_buffer[..amount])?;
        if left_buffer[..amount] != right_buffer[..amount] {
            return Ok(false);
        }
        remaining -= amount as u64;
    }
    Ok(true)
}

fn files_equal(left: &Path, right: &Path) -> Result<bool> {
    let left_metadata = fs::metadata(left)?;
    let right_metadata = fs::metadata(right)?;
    if left_metadata.len() != right_metadata.len() {
        return Ok(false);
    }
    let mut left_file = File::open(left)?;
    let mut right_file = File::open(right)?;
    ranges_equal(&mut left_file, 0, &mut right_file, 0, left_metadata.len())
}

fn read_previous_plan(path: &Path) -> Option<ShardPlan> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn reuse_file(source: &Path, destination: &Path) -> Result<bool> {
    match fs::hard_link(source, destination) {
        Ok(()) => Ok(true),
        Err(_) => {
            fs::copy(source, destination)?;
            Ok(true)
        }
    }
}

fn estimate_package_in_shard(package: &DbpfPackage) -> u64 {
    let payload: u64 = package
        .entries
        .iter()
        .map(|entry| entry.stored_size as u64 + 3)
        .sum();
    DBPF_HEADER_SIZE as u64
        + 4
        + package.entries.len() as u64 * ENTRY_SIZE_NO_CONSTANTS as u64
        + payload
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbpf::{DbpfHeader, ResourceEntry};
    use crate::scanner::PackageRecord;

    #[test]
    fn range_verification_covers_empty_small_and_multichunk_payloads() -> Result<()> {
        for length in [
            0usize,
            1,
            26,
            1024 * 1024,
            1024 * 1024 + 1,
            3 * 1024 * 1024 + 17,
        ] {
            let temp = tempfile::tempdir()?;
            let left_path = temp.path().join("left");
            let right_path = temp.path().join("right");
            let payload = (0..length)
                .map(|index| (index % 251) as u8)
                .collect::<Vec<_>>();
            let mut left = vec![0xa5; 17];
            left.extend_from_slice(&payload);
            let mut right = vec![0x5a; 31];
            right.extend_from_slice(&payload);
            fs::write(&left_path, &left)?;
            fs::write(&right_path, &right)?;
            assert!(
                ranges_equal(
                    &mut File::open(&left_path)?,
                    17,
                    &mut File::open(&right_path)?,
                    31,
                    length as u64
                )?,
                "length {length}"
            );
            if length != 0 {
                *right.last_mut().unwrap() ^= 1;
                fs::write(&right_path, &right)?;
                assert!(
                    !ranges_equal(
                        &mut File::open(&left_path)?,
                        17,
                        &mut File::open(&right_path)?,
                        31,
                        length as u64
                    )?,
                    "tail corruption at length {length}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn range_verification_rejects_truncation_on_either_side() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let short_path = temp.path().join("short");
        let full_path = temp.path().join("full");
        fs::write(&short_path, [1u8; 7])?;
        fs::write(&full_path, [1u8; 8])?;
        for (left, right) in [(&short_path, &full_path), (&full_path, &short_path)] {
            assert!(
                ranges_equal(&mut File::open(left)?, 0, &mut File::open(right)?, 0, 8).is_err()
            );
        }
        Ok(())
    }

    fn record(sequence: u64, priority: i32, key: ResourceKey) -> PackageRecord {
        let path = PathBuf::from(format!("C:/Mods/{sequence}.package"));
        PackageRecord {
            canonical_path: path.clone(),
            relative_path: PathBuf::from(format!("{sequence}.package")),
            priority,
            rule_ordinal: 0,
            load_sequence: sequence,
            size_bytes: 256,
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
                    stored_size: 16,
                    uncompressed_size: 16,
                    compression_type: 0,
                    committed: 1,
                    source_entry_index: 0,
                }],
                index_hash: format!("hash-{sequence}"),
                duplicate_keys_inside_package: false,
            }),
            parse_error: None,
            safety_class: "merge-safe".into(),
            cache_hit: false,
        }
    }

    #[test]
    fn conflicting_packages_are_never_placed_in_the_same_shard() {
        let key = ResourceKey {
            type_id: 1,
            group_id: 2,
            instance_id: 3,
        };
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![record(0, 500, key), record(1, 500, key)],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let plan = plan_shards(&report, &BuildOptions::default());
        assert_eq!(plan.units.len(), 2);
        assert_eq!(plan.units[0].source_indices, vec![0]);
        assert_eq!(plan.units[1].source_indices, vec![1]);
    }

    #[test]
    fn output_paths_use_reserved_namespace_and_distinct_signed_priorities() {
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![
                record(
                    0,
                    500,
                    ResourceKey {
                        type_id: 1,
                        group_id: 1,
                        instance_id: 1,
                    },
                ),
                record(
                    1,
                    -500,
                    ResourceKey {
                        type_id: 2,
                        group_id: 2,
                        instance_id: 2,
                    },
                ),
            ],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let plan = plan_shards(&report, &BuildOptions::default());
        assert!(plan
            .units
            .iter()
            .all(|unit| unit.output_relative.starts_with("__TS4Accel")));
        assert_ne!(
            plan.units[0].output_relative.parent(),
            plan.units[1].output_relative.parent()
        );
    }
    #[test]
    fn generated_resource_cfg_uses_only_explicit_paths() {
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![
                record(
                    0,
                    100,
                    ResourceKey {
                        type_id: 1,
                        group_id: 1,
                        instance_id: 1,
                    },
                ),
                record(
                    1,
                    500,
                    ResourceKey {
                        type_id: 2,
                        group_id: 2,
                        instance_id: 2,
                    },
                ),
            ],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let plan = plan_shards(&report, &BuildOptions::default());
        let cfg = render_resource_cfg(&plan);
        assert!(!cfg.contains('*'));
        assert!(cfg.contains("PackedFile __TS4Accel/"));
        assert!(cfg.find("Priority 100").unwrap() < cfg.find("Priority 500").unwrap());
    }

    #[test]
    fn shard_content_hash_is_stable_when_load_sequences_are_renumbered() {
        let mut report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![
                record(
                    0,
                    500,
                    ResourceKey {
                        type_id: 1,
                        group_id: 1,
                        instance_id: 1,
                    },
                ),
                record(
                    1,
                    500,
                    ResourceKey {
                        type_id: 2,
                        group_id: 2,
                        instance_id: 2,
                    },
                ),
            ],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let options = BuildOptions {
            max_packages_per_shard: 1024,
            stable_boundary_average: usize::MAX,
            min_packages_per_shard: usize::MAX,
            ..BuildOptions::default()
        };
        let first = plan_shards(&report, &options);
        report.packages[0].load_sequence = 100;
        report.packages[1].load_sequence = 101;
        let second = plan_shards(&report, &options);
        assert_eq!(first.units.len(), second.units.len());
        assert_eq!(first.units[0].content_hash, second.units[0].content_hash);
    }

    #[test]
    fn prior_shard_format_cannot_reuse_physical_outputs() {
        let current = ShardPlan {
            units: Vec::new(),
            source_package_count: 0,
            output_package_count: 0,
            format_version: SHARD_FORMAT_VERSION,
        };
        let stale = ShardPlan {
            format_version: SHARD_FORMAT_VERSION - 1,
            ..current.clone()
        };
        assert!(previous_plan_allows_output_reuse(Some(&current)));
        assert!(!previous_plan_allows_output_reuse(Some(&stale)));
        assert!(!previous_plan_allows_output_reuse(None));
    }

    #[test]
    fn generated_package_inventory_rejects_unexpected_extra_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let expected = temp
            .path()
            .join("__TS4Accel/P0000000500/00000000_shard.package");
        fs::create_dir_all(
            expected
                .parent()
                .ok_or_else(|| anyhow::anyhow!("expected parent"))?,
        )?;
        fs::write(&expected, b"one")?;
        let first = collect_relative_packages(temp.path())?;
        assert_eq!(first.len(), 1);
        fs::write(temp.path().join("unexpected.package"), b"two")?;
        let second = collect_relative_packages(temp.path())?;
        assert_eq!(second.len(), 2);
        Ok(())
    }

    #[test]
    fn load_order_proof_preserves_conflict_winner() -> Result<()> {
        let duplicate = ResourceKey {
            type_id: 7,
            group_id: 8,
            instance_id: 9,
        };
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![record(0, 500, duplicate), record(1, 500, duplicate)],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let plan = plan_shards(&report, &BuildOptions::default());
        let proof = prove_load_order(&report, &plan)?;
        assert_eq!(proof.conflicting_tgi_count, 1);
        assert_eq!(proof.unique_tgi_count, 1);
        assert_eq!(proof.verified_winner_count, 1);
        Ok(())
    }
    #[test]
    fn load_order_proof_rejects_duplicate_tgis_inside_generated_shard() {
        let duplicate = ResourceKey {
            type_id: 0x1111,
            group_id: 0x2222,
            instance_id: 0x3333,
        };
        let report = ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![record(0, 500, duplicate), record(1, 500, duplicate)],
            parsed_count: 2,
            passthrough_count: 0,
            total_resources: 2,
            cache_hit_count: 0,
        };
        let plan = ShardPlan {
            units: vec![PlannedUnit {
                priority: 500,
                ordinal: 0,
                kind: "shard".to_string(),
                source_indices: vec![0, 1],
                estimated_bytes: 512,
                content_hash: "invalid-test-plan".to_string(),
                output_relative: PathBuf::from("__TS4Accel/P0000000500/00000000_shard.package"),
            }],
            source_package_count: 2,
            output_package_count: 1,
            format_version: SHARD_FORMAT_VERSION,
        };
        let error = prove_load_order(&report, &plan)
            .expect_err("duplicate TGI inside generated shard was accepted");
        assert!(format!("{error:#}").contains("would contain duplicate TGI"));
    }

    #[test]
    fn build_options_reject_impossible_or_ambiguous_limits() {
        let options = BuildOptions {
            max_shard_bytes: 0,
            ..BuildOptions::default()
        };
        assert!(validate_build_options(&options).is_err());
        let options = BuildOptions {
            max_shard_bytes: u32::MAX as u64 + 1,
            ..BuildOptions::default()
        };
        assert!(validate_build_options(&options).is_err());
        let defaults = BuildOptions::default();
        let options = BuildOptions {
            min_packages_per_shard: defaults.max_packages_per_shard + 1,
            ..defaults
        };
        assert!(validate_build_options(&options).is_err());
    }

    #[test]
    fn interrupted_shadow_swap_restores_last_known_good_tree() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let workspace = Workspace::new(temp.path().join("workspace"));
        let safety = SafetyPolicy::new(&workspace.root, Vec::<PathBuf>::new())?;
        workspace.create(&safety)?;
        let old_mods = workspace.root.join("shadow.old/Mods");
        fs::create_dir_all(&old_mods)?;
        fs::write(old_mods.join("Resource.cfg"), b"known-good")?;
        let next_mods = workspace.root.join("shadow.next/Mods");
        fs::create_dir_all(&next_mods)?;
        fs::write(next_mods.join("Resource.cfg"), b"incomplete")?;

        recover_shadow_transaction(&workspace, &safety)?;

        assert_eq!(
            fs::read(workspace.shadow_mods.join("Resource.cfg"))?,
            b"known-good"
        );
        assert!(!workspace.root.join("shadow.old").exists());
        assert!(!workspace.root.join("shadow.next").exists());
        Ok(())
    }
}
