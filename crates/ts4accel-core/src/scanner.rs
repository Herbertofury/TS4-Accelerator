use crate::dbpf::DbpfPackage;
use crate::file_identity::strong_change_token_with_hint;
use crate::resource_cfg::ResourceConfig;
use anyhow::{Context, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

pub(crate) const PARSER_CACHE_PREFIX: &str = "v6:strict-layout:";

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub mods_dir: PathBuf,
    pub resource_cfg: ResourceConfig,
    pub full_hash: bool,
    pub cache: Option<Arc<HashMap<PathBuf, CachedPackageParse>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedPackageParse {
    pub size_bytes: u64,
    pub modified_ns: u128,
    #[serde(default)]
    pub integrity_token: String,
    pub fingerprint: String,
    pub package: Option<DbpfPackage>,
    pub parse_error: Option<String>,
    pub safety_class: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageRecord {
    pub canonical_path: PathBuf,
    pub relative_path: PathBuf,
    pub priority: i32,
    pub rule_ordinal: usize,
    pub load_sequence: u64,
    pub size_bytes: u64,
    pub modified_ns: u128,
    #[serde(default)]
    pub integrity_token: String,
    pub fingerprint: String,
    pub package: Option<DbpfPackage>,
    pub parse_error: Option<String>,
    pub safety_class: String,
    #[serde(default)]
    pub cache_hit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub mods_dir: PathBuf,
    pub packages: Vec<PackageRecord>,
    pub parsed_count: usize,
    pub passthrough_count: usize,
    pub total_resources: usize,
    pub cache_hit_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackageInventoryRecord {
    pub canonical_path: PathBuf,
    pub relative_path: PathBuf,
    pub priority: i32,
    pub rule_ordinal: usize,
    pub load_sequence: u64,
    pub size_bytes: u64,
    pub modified_ns: u128,
    pub integrity_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackageInventory {
    pub mods_dir: PathBuf,
    pub packages: Vec<PackageInventoryRecord>,
}

#[derive(Debug, Clone)]
struct Candidate {
    path: PathBuf,
    relative: PathBuf,
    priority: i32,
    rule_ordinal: usize,
}

pub fn scan_packages(options: &ScanOptions) -> Result<ScanReport> {
    let (mods_dir, candidates) = discover_candidates(&options.mods_dir, &options.resource_cfg)?;

    let records: Vec<PackageRecord> = candidates
        .into_par_iter()
        .enumerate()
        .map(|(load_sequence, candidate)| {
            scan_one(
                candidate.path,
                candidate.relative,
                candidate.priority,
                candidate.rule_ordinal,
                load_sequence as u64,
                options.full_hash,
                options.cache.as_deref(),
            )
        })
        .collect::<Result<Vec<_>>>()?;

    let parsed_count = records.iter().filter(|r| r.package.is_some()).count();
    let passthrough_count = records.len() - parsed_count;
    let total_resources = records
        .iter()
        .filter_map(|r| r.package.as_ref())
        .map(|p| p.entries.len())
        .sum();
    let cache_hit_count = records.iter().filter(|record| record.cache_hit).count();
    Ok(ScanReport {
        mods_dir,
        packages: records,
        parsed_count,
        passthrough_count,
        total_resources,
        cache_hit_count,
    })
}

pub fn inventory_from_report(report: &ScanReport) -> PackageInventory {
    PackageInventory {
        mods_dir: report.mods_dir.clone(),
        packages: report
            .packages
            .iter()
            .map(|record| PackageInventoryRecord {
                canonical_path: record.canonical_path.clone(),
                relative_path: record.relative_path.clone(),
                priority: record.priority,
                rule_ordinal: record.rule_ordinal,
                load_sequence: record.load_sequence,
                size_bytes: record.size_bytes,
                modified_ns: record.modified_ns,
                integrity_token: record.integrity_token.clone(),
            })
            .collect(),
    }
}

pub fn scan_package_inventory(
    mods_dir: &Path,
    resource_cfg: &ResourceConfig,
) -> Result<PackageInventory> {
    let (mods_dir, candidates) = discover_candidates(mods_dir, resource_cfg)?;
    let packages = candidates
        .into_par_iter()
        .enumerate()
        .map(|(load_sequence, candidate)| {
            let metadata = fs::metadata(&candidate.path).with_context(|| {
                format!(
                    "read package inventory metadata: {}",
                    candidate.path.display()
                )
            })?;
            let modified_ns = metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_nanos())
                .unwrap_or_default();
            let integrity_token =
                strong_change_token_with_hint(&candidate.path, false, metadata.len())?;
            Ok(PackageInventoryRecord {
                canonical_path: candidate.path,
                relative_path: candidate.relative,
                priority: candidate.priority,
                rule_ordinal: candidate.rule_ordinal,
                load_sequence: load_sequence as u64,
                size_bytes: metadata.len(),
                modified_ns,
                integrity_token,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(PackageInventory { mods_dir, packages })
}

pub fn verify_inventory_metadata_unchanged(inventory: &PackageInventory) -> Result<usize> {
    let checked = inventory
        .packages
        .par_iter()
        .map(|record| {
            let metadata = fs::metadata(&record.canonical_path).with_context(|| {
                format!(
                    "recheck source package metadata: {}",
                    record.canonical_path.display()
                )
            })?;
            let modified_ns = metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_nanos())
                .unwrap_or_default();
            let current_token = strong_change_token_with_hint(
                &record.canonical_path,
                record.integrity_token.starts_with("blake3:"),
                metadata.len(),
            )?;
            if metadata.len() != record.size_bytes
                || modified_ns != record.modified_ns
                || current_token != record.integrity_token
            {
                anyhow::bail!(
                    "source package changed during accelerator launch preparation: {}",
                    record.canonical_path.display()
                );
            }
            Ok(())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(checked.len())
}

pub fn verify_source_metadata_unchanged(report: &ScanReport) -> Result<usize> {
    let checked = report
        .packages
        .par_iter()
        .map(|record| {
            let metadata = fs::metadata(&record.canonical_path).with_context(|| {
                format!(
                    "recheck source package metadata: {}",
                    record.canonical_path.display()
                )
            })?;
            let modified_ns = metadata
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_nanos())
                .unwrap_or_default();
            let current_token = strong_change_token_with_hint(
                &record.canonical_path,
                record.integrity_token.starts_with("blake3:"),
                metadata.len(),
            )?;
            if metadata.len() != record.size_bytes
                || modified_ns != record.modified_ns
                || current_token != record.integrity_token
            {
                anyhow::bail!(
                    "source package changed during accelerator build: {}",
                    record.canonical_path.display()
                );
            }
            Ok(())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(checked.len())
}

fn scan_one(
    path: PathBuf,
    relative_path: PathBuf,
    priority: i32,
    rule_ordinal: usize,
    load_sequence: u64,
    full_hash: bool,
    cache: Option<&HashMap<PathBuf, CachedPackageParse>>,
) -> Result<PackageRecord> {
    // `mods_dir` was canonicalized before WalkDir started and links are not
    // followed, so each candidate is already an absolute workspace-external
    // read path. Avoiding one Canonicalize/handle query per package materially
    // reduces warm scans of very large collections.
    let canonical_path = path;
    let metadata = fs::metadata(&canonical_path)?;
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
        .map(|v| v.as_nanos())
        .unwrap_or_default();
    let integrity_token =
        strong_change_token_with_hint(&canonical_path, full_hash, metadata.len())?;

    if !full_hash {
        if let Some(cached) = cache.and_then(|cache| cache.get(&canonical_path)) {
            if cached.size_bytes == metadata.len()
                && cached.modified_ns == modified_ns
                && !cached.integrity_token.is_empty()
                && cached.integrity_token == integrity_token
                && cached.fingerprint.starts_with(PARSER_CACHE_PREFIX)
            {
                return Ok(PackageRecord {
                    canonical_path,
                    relative_path,
                    priority,
                    rule_ordinal,
                    load_sequence,
                    size_bytes: cached.size_bytes,
                    modified_ns: cached.modified_ns,
                    integrity_token: cached.integrity_token.clone(),
                    fingerprint: cached.fingerprint.clone(),
                    package: cached.package.clone(),
                    parse_error: cached.parse_error.clone(),
                    safety_class: cached.safety_class.clone(),
                    cache_hit: true,
                });
            }
        }
    }

    let parsed = DbpfPackage::parse(&canonical_path);
    let (package, parse_error, safety_class, index_hash) = match parsed {
        Ok(package) if package.duplicate_keys_inside_package => {
            let hash = package.index_hash.clone();
            (
                Some(package),
                None,
                "passthrough-duplicate-tgi".to_string(),
                hash,
            )
        }
        Ok(package) => {
            let hash = package.index_hash.clone();
            (Some(package), None, "merge-safe".to_string(), hash)
        }
        Err(error) => (
            None,
            Some(format!("{error:#}")),
            "passthrough-unparsed".to_string(),
            "unparsed".to_string(),
        ),
    };

    let mut hasher = blake3::Hasher::new();
    hasher.update(PARSER_CACHE_PREFIX.as_bytes());
    hasher.update(integrity_token.as_bytes());
    hasher.update(index_hash.as_bytes());
    let fingerprint = format!("{PARSER_CACHE_PREFIX}{}", hasher.finalize().to_hex());

    Ok(PackageRecord {
        canonical_path,
        relative_path,
        priority,
        rule_ordinal,
        load_sequence,
        size_bytes: metadata.len(),
        modified_ns,
        integrity_token,
        fingerprint,
        package,
        parse_error,
        safety_class,
        cache_hit: false,
    })
}

fn discover_candidates(
    mods_dir: &Path,
    resource_cfg: &ResourceConfig,
) -> Result<(PathBuf, Vec<Candidate>)> {
    let mods_dir = fs::canonicalize(mods_dir)
        .with_context(|| format!("canonicalize Mods directory: {}", mods_dir.display()))?;
    let compiled_config = resource_cfg.compile()?;
    let mut candidates = Vec::new();
    for item in WalkDir::new(&mods_dir).follow_links(false).into_iter() {
        let item = item.with_context(|| {
            format!(
                "walk Mods directory without following links: {}",
                mods_dir.display()
            )
        })?;
        // WalkDir does not follow symlinks, but silently omitting one would
        // change the effective content of the redirected Mods view. Windows
        // junctions and other reparse points must receive the same treatment.
        if is_link_or_reparse_point(&item)? {
            anyhow::bail!(
                "unsupported symlink or reparse point in Mods tree: {}; launch without acceleration to preserve all content",
                item.path().display()
            );
        }
        if !item.file_type().is_file() {
            continue;
        }
        let path = item.path();
        if !path
            .extension()
            .map(|value| value.eq_ignore_ascii_case("package"))
            .unwrap_or(false)
        {
            continue;
        }
        let relative = path
            .strip_prefix(&mods_dir)
            .context("walked package escaped canonical Mods directory")?
            .to_path_buf();
        if let Some(placement) = compiled_config.placement_for(&relative)? {
            candidates.push(Candidate {
                path: path.to_path_buf(),
                relative,
                priority: placement.priority,
                rule_ordinal: placement.rule_ordinal,
            });
        }
    }
    candidates.sort_by(compare_candidates);
    Ok((mods_dir, candidates))
}

// Produce one deterministic weakest-to-strongest sequence. Higher
// Resource.cfg priorities are stronger. At equal priority, community-tested
// TS4 behavior places deeper paths earlier (weaker) and later alphabetical
// paths later (stronger). Exact-case tie-breaking removes filesystem-order
// dependence on unusual case-sensitive volumes.
fn compare_candidates(left: &Candidate, right: &Candidate) -> Ordering {
    left.priority
        .cmp(&right.priority)
        .then_with(|| package_depth(&right.relative).cmp(&package_depth(&left.relative)))
        .then_with(|| compare_normalized_paths(&left.relative, &right.relative))
        .then_with(|| left.rule_ordinal.cmp(&right.rule_ordinal))
}

// ASCII names dominate many large mod trees. Compare their normalized bytes
// directly instead of allocating two lowercase strings on every comparison.
// as_encoded_bytes is valid for ASCII on every supported platform, including
// Windows; non-ASCII names retain the exact existing Unicode/lossy semantics.
fn compare_normalized_paths(left: &Path, right: &Path) -> Ordering {
    let left_bytes = left.as_os_str().as_encoded_bytes();
    let right_bytes = right.as_os_str().as_encoded_bytes();
    if left_bytes.is_ascii() && right_bytes.is_ascii() {
        let slash = |byte: &u8| if *byte == b'\\' { b'/' } else { *byte };
        left_bytes
            .iter()
            .map(|byte| slash(byte).to_ascii_lowercase())
            .cmp(
                right_bytes
                    .iter()
                    .map(|byte| slash(byte).to_ascii_lowercase()),
            )
            .then_with(|| {
                left_bytes
                    .iter()
                    .map(slash)
                    .cmp(right_bytes.iter().map(slash))
            })
    } else {
        normalize_sort(left)
            .cmp(&normalize_sort(right))
            .then_with(|| normalize_exact(left).cmp(&normalize_exact(right)))
    }
}

fn is_link_or_reparse_point(entry: &walkdir::DirEntry) -> Result<bool> {
    #[cfg(windows)]
    {
        if entry.file_type().is_symlink() {
            return Ok(true);
        }
        use std::os::windows::fs::MetadataExt;
        let metadata = entry.metadata().with_context(|| {
            format!(
                "inspect Mods reparse attributes: {}",
                entry.path().display()
            )
        })?;
        Ok(metadata.file_attributes() & 0x0000_0400 != 0)
    }
    #[cfg(not(windows))]
    Ok(entry.file_type().is_symlink())
}

fn package_depth(path: &Path) -> usize {
    path.parent()
        .map(|parent| parent.components().count())
        .unwrap_or(0)
}

fn normalize_sort(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_lowercase()
}

fn normalize_exact(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_path_compare(left: &Path, right: &Path) -> Ordering {
        normalize_sort(left)
            .cmp(&normalize_sort(right))
            .then_with(|| normalize_exact(left).cmp(&normalize_exact(right)))
    }

    #[test]
    fn allocation_free_order_matches_reference_for_mixed_paths() {
        let names = [
            "A.package",
            "a.package",
            "Z.package",
            "a-b.package",
            "a_b.package",
            "Creator/Hair.package",
            "Creator\\Hair.package",
            "creator/hair.package",
            "Creator\\A Hair.package",
            "Café.package",
            "CAFÉ.package",
            "ΟΣ.package",
            "Οσ.package",
            "İ.package",
            "ı.package",
            "日本語.package",
            "🙂.package",
            "",
        ];
        for left in names {
            for right in names {
                assert_eq!(
                    compare_normalized_paths(Path::new(left), Path::new(right)),
                    reference_path_compare(Path::new(left), Path::new(right)),
                    "{left:?} vs {right:?}"
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn discovery_rejects_symlink_instead_of_omitting_content() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let mods = temp.path().join("Mods");
        fs::create_dir(&mods)?;
        let outside = temp.path().join("outside.package");
        fs::write(&outside, b"opaque mod payload")?;
        std::os::unix::fs::symlink(&outside, mods.join("linked.package"))?;
        let config = ResourceConfig::load(None)?;
        assert!(discover_candidates(&mods, &config)
            .unwrap_err()
            .to_string()
            .contains("symlink or reparse"));
        assert_eq!(fs::read(outside)?, b"opaque mod payload");
        Ok(())
    }

    #[test]
    #[ignore = "isolated release-mode performance measurement, not a correctness gate"]
    fn benchmark_path_order_equivalence() {
        use std::{hint::black_box, time::Instant};
        let source: Vec<PathBuf> = (0..50_000u64)
            .map(|i| {
                let mixed = i
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                PathBuf::from(format!(
                    "Creator_{:04}/Collection_{:03}/CC_{mixed:016X}.package",
                    mixed % 3000,
                    mixed % 71
                ))
            })
            .collect();
        let mut reference = source.clone();
        reference.sort_by(|a, b| reference_path_compare(a, b));
        let mut results = Vec::new();
        for run in 0..12 {
            let mut pair = [0.0; 2];
            for variant in if run % 2 == 0 { [0, 1] } else { [1, 0] } {
                let mut values = source.clone();
                let started = Instant::now();
                if variant == 0 {
                    values.sort_by(|a, b| reference_path_compare(a, b));
                } else {
                    values.sort_by(|a, b| compare_normalized_paths(a, b));
                }
                pair[variant] = started.elapsed().as_secs_f64() * 1000.0;
                assert_eq!(values, reference);
                black_box(&values);
            }
            results.push(pair);
        }
        println!(
            "path_order_50000_pairs_ms={}",
            serde_json::to_string(&results).unwrap()
        );
    }
    #[test]
    fn precedence_sort_is_weakest_to_strongest() {
        let mut candidates = vec![
            Candidate {
                path: PathBuf::from("C:/Mods/Z.package"),
                relative: PathBuf::from("Z.package"),
                priority: 500,
                rule_ordinal: 0,
            },
            Candidate {
                path: PathBuf::from("C:/Mods/Deep/A.package"),
                relative: PathBuf::from("Deep/A.package"),
                priority: 500,
                rule_ordinal: 1,
            },
            Candidate {
                path: PathBuf::from("C:/Mods/Low.package"),
                relative: PathBuf::from("Low.package"),
                priority: 100,
                rule_ordinal: 0,
            },
            Candidate {
                path: PathBuf::from("C:/Mods/A.package"),
                relative: PathBuf::from("A.package"),
                priority: 500,
                rule_ordinal: 0,
            },
        ];
        candidates.sort_by(compare_candidates);
        let ordered = candidates
            .into_iter()
            .map(|candidate| candidate.relative)
            .collect::<Vec<_>>();
        assert_eq!(
            ordered,
            vec![
                PathBuf::from("Low.package"),
                PathBuf::from("Deep/A.package"),
                PathBuf::from("A.package"),
                PathBuf::from("Z.package"),
            ]
        );
    }
}
