use crate::identity::ManifestIdentityHasher;
use crate::scanner::{
    scan_packages, CachedPackageParse, PackageInventory, PackageInventoryRecord, PackageRecord,
    ScanOptions, ScanReport,
};
use anyhow::{Context, Result};
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, Default)]
pub struct ManifestUpdateStats {
    pub unchanged_packages: usize,
    pub metadata_updated_packages: usize,
    pub updated_packages: usize,
    pub removed_packages: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarmManifestSummary {
    pub manifest_identity: String,
    pub package_count: usize,
    pub parsed_count: usize,
    pub passthrough_count: usize,
    pub total_resources: usize,
}

/// Cache-load provenance. Fields are private so callers cannot invent a repair.
/// The original eager loader and scan/report APIs remain available unchanged.
pub struct RepairableParseCache {
    cache: HashMap<PathBuf, CachedPackageParse>,
    rejected: HashMap<PathBuf, RejectedEncoding>,
}

struct RejectedEncoding {
    size_bytes: i64,
    modified_ns: String,
    integrity_token: String,
    fingerprint: String,
    parsed_blob: Option<Vec<u8>>,
    parsed_json: Option<String>,
}

/// An immutable report paired with explicit, verified fresh-parse provenance.
/// This is transient process state, never serialized into a ScanReport.
pub struct CacheRepairScan {
    report: ScanReport,
    repairs: HashMap<PathBuf, RejectedEncoding>,
}

pub struct CacheRepairUpdateStats {
    /// Repairs count as full updates here, preserving existing reuse decisions.
    pub manifest: ManifestUpdateStats,
    pub repaired_packages: usize,
}

impl RepairableParseCache {
    /// Uses this load's cache; replaces options.cache. Full-hash scans never repair.
    pub fn scan(self, mut options: ScanOptions) -> Result<CacheRepairScan> {
        options.cache = Some(std::sync::Arc::new(self.cache));
        let report = scan_packages(&options)?;
        let mut rejected = self.rejected;
        let mut repairs = HashMap::new();
        if !options.full_hash {
            for record in &report.packages {
                if let Some(rejection) = rejected.remove(&record.canonical_path) {
                    if !record.cache_hit && rejection.matches_record(record) {
                        // A corruption-only extra fence brackets the fresh parse.
                        // A mismatch/read failure aborts, never publishes a repair.
                        verify_repair_source(record)?;
                        repairs.insert(record.canonical_path.clone(), rejection);
                    }
                }
            }
        }
        Ok(CacheRepairScan { report, repairs })
    }
}

impl CacheRepairScan {
    pub fn report(&self) -> &ScanReport {
        &self.report
    }

    pub fn into_report(self) -> ScanReport {
        self.report
    }
}

impl RejectedEncoding {
    fn matches_record(&self, record: &PackageRecord) -> bool {
        self.size_bytes.max(0) as u64 == record.size_bytes
            && self.modified_ns.parse::<u128>().unwrap_or_default() == record.modified_ns
            && !self.integrity_token.is_empty()
            && self.integrity_token == record.integrity_token
            && self
                .fingerprint
                .starts_with(crate::scanner::PARSER_CACHE_PREFIX)
            && self.fingerprint == record.fingerprint
    }
}

fn verify_repair_source(record: &PackageRecord) -> Result<()> {
    let metadata = std::fs::metadata(&record.canonical_path)?;
    let modified_ns = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|value| value.as_nanos())
        .unwrap_or_default();
    let token = crate::file_identity::strong_change_token_with_hint(
        &record.canonical_path,
        false,
        metadata.len(),
    )?;
    anyhow::ensure!(
        metadata.len() == record.size_bytes
            && modified_ns == record.modified_ns
            && token == record.integrity_token,
        "source changed during cache repair: {}",
        record.canonical_path.display()
    );
    Ok(())
}

pub struct ManifestDb {
    connection: Connection,
}

impl ManifestDb {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let connection = Connection::open(path.as_ref())
            .with_context(|| format!("open manifest database: {}", path.as_ref().display()))?;
        let this = Self { connection };
        this.migrate()?;
        Ok(this)
    }

    pub fn load_cache(&self) -> Result<HashMap<PathBuf, CachedPackageParse>> {
        Ok(self.load_cache_with_repairs()?.cache)
    }

    pub fn load_cache_with_repairs(&self) -> Result<RepairableParseCache> {
        let mut statement = self.connection.prepare(
            "SELECT canonical_path, size_bytes, modified_ns, integrity_token, fingerprint, parsed_blob, parsed_json, parse_error, safety_class FROM packages",
        )?;
        let rows = statement.query_map([], |row| {
            let canonical_path: String = row.get(0)?;
            let size_bytes: i64 = row.get(1)?;
            let modified_ns: String = row.get(2)?;
            let integrity_token: String = row.get(3)?;
            let fingerprint: String = row.get(4)?;
            let parsed_blob: Option<Vec<u8>> = row.get(5)?;
            let parsed_json: Option<String> = row.get(6)?;
            let parse_error: Option<String> = row.get(7)?;
            let safety_class: String = row.get(8)?;
            Ok((
                canonical_path,
                size_bytes,
                modified_ns,
                integrity_token,
                fingerprint,
                parsed_blob,
                parsed_json,
                parse_error,
                safety_class,
            ))
        })?;

        let mut cache = HashMap::new();
        let mut rejected = HashMap::new();
        for row in rows {
            let (
                path,
                size,
                modified,
                integrity_token,
                fingerprint,
                parsed_blob,
                parsed_json,
                parse_error,
                safety_class,
            ) = row?;
            if !fingerprint.starts_with(crate::scanner::PARSER_CACHE_PREFIX) {
                continue;
            }
            // Blob precedence is strict, even if JSON would decode successfully.
            let decoded = match (&parsed_blob, &parsed_json) {
                (Some(blob), _) => bincode::deserialize(blob).map(Some).map_err(|_| ()),
                (None, Some(json)) => serde_json::from_str(json).map(Some).map_err(|_| ()),
                (None, None) => Ok(None),
            };
            let package = match decoded {
                Ok(package) => package,
                Err(()) => {
                    rejected.insert(
                        PathBuf::from(path),
                        RejectedEncoding {
                            size_bytes: size,
                            modified_ns: modified,
                            integrity_token,
                            fingerprint,
                            parsed_blob,
                            parsed_json,
                        },
                    );
                    continue;
                }
            };
            cache.insert(
                PathBuf::from(path),
                CachedPackageParse {
                    size_bytes: size.max(0) as u64,
                    modified_ns: modified.parse().unwrap_or_default(),
                    integrity_token,
                    fingerprint,
                    package,
                    parse_error,
                    safety_class,
                },
            );
        }
        Ok(RepairableParseCache { cache, rejected })
    }

    /// Load the source inventory without deserializing cached DBPF indexes.
    /// This is a stored expectation, not evidence that the source is unchanged.
    /// Callers must compare its summary with the sealed output and revalidate
    /// the complete live inventory before using those outputs.
    pub fn load_inventory(&self, canonical_mods: &Path) -> Result<PackageInventory> {
        anyhow::ensure!(
            canonical_mods.is_absolute(),
            "manifest inventory root must be absolute"
        );
        let mut statement = self.connection.prepare(
            "SELECT canonical_path, relative_path, priority, rule_ordinal, load_sequence, \
             size_bytes, modified_ns, integrity_token FROM packages ORDER BY load_sequence ASC",
        )?;
        let mut rows = statement.query([])?;
        let mut packages = Vec::new();
        while let Some(row) = rows.next()? {
            let canonical_path = PathBuf::from(row.get::<_, String>(0)?);
            let relative_path = PathBuf::from(row.get::<_, String>(1)?);
            anyhow::ensure!(
                !relative_path.as_os_str().is_empty()
                    && relative_path
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)))
                    && canonical_path == canonical_mods.join(&relative_path),
                "manifest package path does not belong to the expected Mods root: {}",
                canonical_path.display()
            );
            let load_sequence =
                u64::try_from(row.get::<_, i64>(4)?).context("invalid manifest load sequence")?;
            anyhow::ensure!(
                load_sequence == packages.len() as u64,
                "manifest load sequence is not contiguous and unique"
            );
            let integrity_token = row.get::<_, String>(7)?;
            anyhow::ensure!(
                integrity_token.starts_with("blake3:") || integrity_token.starts_with("ntfs-usn:"),
                "manifest source identity is missing or unsupported"
            );
            packages.push(PackageInventoryRecord {
                canonical_path,
                relative_path,
                priority: row.get(2)?,
                rule_ordinal: usize::try_from(row.get::<_, i64>(3)?)
                    .context("invalid manifest rule ordinal")?,
                load_sequence,
                size_bytes: u64::try_from(row.get::<_, i64>(5)?)
                    .context("invalid manifest package size")?,
                modified_ns: row
                    .get::<_, String>(6)?
                    .parse()
                    .context("invalid manifest modification time")?,
                integrity_token,
            });
        }
        Ok(PackageInventory {
            mods_dir: canonical_mods.to_path_buf(),
            packages,
        })
    }

    pub fn match_inventory(
        &self,
        inventory: &PackageInventory,
    ) -> Result<Option<WarmManifestSummary>> {
        #[derive(Debug)]
        struct Row {
            canonical_path: String,
            relative_path: String,
            priority: i32,
            rule_ordinal: u64,
            load_sequence: u64,
            size_bytes: u64,
            modified_ns: u128,
            integrity_token: String,
            fingerprint: String,
            safety_class: String,
            parse_error: Option<String>,
            resource_count: usize,
        }

        let mut statement = self.connection.prepare(
            r#"
            SELECT canonical_path, relative_path, priority, rule_ordinal,
                   load_sequence, size_bytes, modified_ns, integrity_token, fingerprint,
                   safety_class, parse_error, resource_count
            FROM packages
            ORDER BY load_sequence ASC
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            let rule_ordinal = row.get::<_, i64>(3)?;
            let load_sequence = row.get::<_, i64>(4)?;
            let size_bytes = row.get::<_, i64>(5)?;
            let resource_count = row.get::<_, i64>(11)?;
            Ok(Row {
                canonical_path: row.get(0)?,
                relative_path: row.get(1)?,
                priority: row.get(2)?,
                rule_ordinal: rule_ordinal.max(0) as u64,
                load_sequence: load_sequence.max(0) as u64,
                size_bytes: size_bytes.max(0) as u64,
                modified_ns: row.get::<_, String>(6)?.parse::<u128>().unwrap_or_default(),
                integrity_token: row.get(7)?,
                fingerprint: row.get(8)?,
                safety_class: row.get(9)?,
                parse_error: row.get(10)?,
                resource_count: resource_count.max(0) as usize,
            })
        })?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        if rows.len() != inventory.packages.len() {
            return Ok(None);
        }

        let mut total_resources = 0usize;
        let mut parsed_count = 0usize;
        for (row, current) in rows.iter().zip(&inventory.packages) {
            if !row
                .fingerprint
                .starts_with(crate::scanner::PARSER_CACHE_PREFIX)
                || row.canonical_path.as_str() != current.canonical_path.to_string_lossy().as_ref()
                || row.relative_path.as_str() != current.relative_path.to_string_lossy().as_ref()
                || row.priority != current.priority
                || row.rule_ordinal != current.rule_ordinal as u64
                || row.load_sequence != current.load_sequence
                || row.size_bytes != current.size_bytes
                || row.modified_ns != current.modified_ns
                || row.integrity_token != current.integrity_token
            {
                return Ok(None);
            }
            total_resources = total_resources
                .checked_add(row.resource_count)
                .context("manifest resource count overflow")?;
            if row.parse_error.is_none() {
                parsed_count += 1;
            }
        }

        let mut identity = ManifestIdentityHasher::new(rows.len(), total_resources);
        for row in &rows {
            identity.add_package(
                &row.canonical_path,
                row.priority,
                row.rule_ordinal,
                row.load_sequence,
                row.size_bytes,
                row.modified_ns,
                &row.integrity_token,
                &row.fingerprint,
                &row.safety_class,
                row.parse_error.as_deref(),
            );
        }
        let manifest_identity = identity.finish();
        Ok(Some(WarmManifestSummary {
            manifest_identity,
            package_count: rows.len(),
            parsed_count,
            passthrough_count: rows.len() - parsed_count,
            total_resources,
        }))
    }

    pub fn update_scan(&mut self, report: &ScanReport) -> Result<ManifestUpdateStats> {
        let transaction = self.connection.transaction()?;
        let stats = update_report(&transaction, report)?;
        transaction.commit()?;
        Ok(stats)
    }

    pub fn update_scan_with_repairs(
        &mut self,
        scan: &CacheRepairScan,
    ) -> Result<CacheRepairUpdateStats> {
        let transaction = self.connection.transaction()?;
        let mut repair_paths = HashSet::new();
        for record in &scan.report.packages {
            let Some(rejection) = scan.repairs.get(&record.canonical_path) else {
                continue;
            };
            // Report/provenance fields are private, but keep these checks local
            // to the write boundary too. Query the current transactional row,
            // including both exact encodings, rather than trusting a loaded ID.
            anyhow::ensure!(
                !record.cache_hit && rejection.matches_record(record),
                "invalid cache repair provenance: {}",
                record.canonical_path.display()
            );
            let still_rejected: bool = transaction.query_row(
                "SELECT EXISTS(SELECT 1 FROM packages WHERE canonical_path=?1
                 AND size_bytes=?2 AND modified_ns=?3 AND integrity_token=?4
                 AND fingerprint=?5 AND parsed_blob IS ?6 AND parsed_json IS ?7)",
                params![
                    record.canonical_path.to_string_lossy().as_ref(),
                    rejection.size_bytes,
                    &rejection.modified_ns,
                    &rejection.integrity_token,
                    &rejection.fingerprint,
                    rejection.parsed_blob.as_deref(),
                    rejection.parsed_json.as_deref(),
                ],
                |row| row.get(0),
            )?;
            // Do not fall through to ordinary update_report on a stale target:
            // its normal full-update branch could overwrite a newer row.
            anyhow::ensure!(
                still_rejected,
                "cache repair target changed; reload and rescan: {}",
                record.canonical_path.display()
            );
            repair_paths.insert(record.canonical_path.clone());
        }
        let manifest = update_report_with_repairs(&transaction, &scan.report, &repair_paths)?;
        transaction.commit()?;
        Ok(CacheRepairUpdateStats {
            manifest,
            repaired_packages: repair_paths.len(),
        })
    }

    pub fn replace_scan(&mut self, report: &ScanReport) -> Result<()> {
        self.update_scan(report).map(|_| ())
    }

    fn migrate(&self) -> Result<()> {
        self.connection.execute_batch(
            r#"
            PRAGMA journal_mode=WAL;
            PRAGMA synchronous=NORMAL;
            PRAGMA foreign_keys=ON;
            PRAGMA temp_store=MEMORY;

            CREATE TABLE IF NOT EXISTS packages (
              package_id INTEGER PRIMARY KEY,
              canonical_path TEXT NOT NULL UNIQUE,
              relative_path TEXT NOT NULL,
              priority INTEGER NOT NULL,
              rule_ordinal INTEGER NOT NULL,
              load_sequence INTEGER NOT NULL,
              size_bytes INTEGER NOT NULL,
              modified_ns TEXT NOT NULL,
              integrity_token TEXT NOT NULL DEFAULT '',
              fingerprint TEXT NOT NULL,
              safety_class TEXT NOT NULL,
              parse_error TEXT,
              resource_count INTEGER NOT NULL DEFAULT 0,
              parsed_blob BLOB,
              parsed_json TEXT
            );

            CREATE TABLE IF NOT EXISTS resources (
              resource_id INTEGER PRIMARY KEY,
              package_id INTEGER NOT NULL,
              source_entry_index INTEGER NOT NULL,
              type_id INTEGER NOT NULL,
              group_id INTEGER NOT NULL,
              instance_id TEXT NOT NULL,
              source_offset INTEGER NOT NULL,
              stored_size INTEGER NOT NULL,
              uncompressed_size INTEGER NOT NULL,
              compression_type INTEGER NOT NULL,
              FOREIGN KEY(package_id) REFERENCES packages(package_id)
            );

            CREATE INDEX IF NOT EXISTS idx_resources_tgi
            ON resources(type_id, group_id, instance_id);
            CREATE INDEX IF NOT EXISTS idx_resources_package
            ON resources(package_id);
            "#,
        )?;
        let _ = self
            .connection
            .execute("ALTER TABLE packages ADD COLUMN parsed_blob BLOB", []);
        let _ = self
            .connection
            .execute("ALTER TABLE packages ADD COLUMN parsed_json TEXT", []);
        let has_integrity_token = {
            let mut statement = self.connection.prepare("PRAGMA table_info(packages)")?;
            let names = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            names.iter().any(|name| name == "integrity_token")
        };
        if !has_integrity_token {
            self.connection.execute(
                "ALTER TABLE packages ADD COLUMN integrity_token TEXT NOT NULL DEFAULT ''",
                [],
            )?;
        }
        let has_resource_count = {
            let mut statement = self.connection.prepare("PRAGMA table_info(packages)")?;
            let names = statement
                .query_map([], |row| row.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            names.iter().any(|name| name == "resource_count")
        };
        if !has_resource_count {
            self.connection.execute(
                "ALTER TABLE packages ADD COLUMN resource_count INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
            self.connection.execute(
                r#"
                UPDATE packages
                SET resource_count = (
                    SELECT COUNT(*) FROM resources
                    WHERE resources.package_id = packages.package_id
                )
                "#,
                [],
            )?;
        }
        Ok(())
    }
}

fn update_report(tx: &Transaction<'_>, report: &ScanReport) -> Result<ManifestUpdateStats> {
    update_report_with_repairs(tx, report, &HashSet::new())
}

fn update_report_with_repairs(
    tx: &Transaction<'_>,
    report: &ScanReport,
    repair_paths: &HashSet<PathBuf>,
) -> Result<ManifestUpdateStats> {
    #[derive(Debug)]
    struct ExistingPackage {
        package_id: i64,
        relative_path: String,
        priority: i32,
        rule_ordinal: i64,
        load_sequence: i64,
        size_bytes: i64,
        modified_ns: String,
        integrity_token: String,
        fingerprint: String,
        safety_class: String,
        parse_error: Option<String>,
    }

    let mut existing = HashMap::<String, ExistingPackage>::new();
    {
        let mut statement = tx.prepare(
            r#"
            SELECT package_id, canonical_path, relative_path, priority, rule_ordinal,
                   load_sequence, size_bytes, modified_ns, integrity_token, fingerprint, safety_class,
                   parse_error
            FROM packages
            "#,
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                ExistingPackage {
                    package_id: row.get(0)?,
                    relative_path: row.get(2)?,
                    priority: row.get(3)?,
                    rule_ordinal: row.get(4)?,
                    load_sequence: row.get(5)?,
                    size_bytes: row.get(6)?,
                    modified_ns: row.get(7)?,
                    integrity_token: row.get(8)?,
                    fingerprint: row.get(9)?,
                    safety_class: row.get(10)?,
                    parse_error: row.get(11)?,
                },
            ))
        })?;
        for row in rows {
            let (path, package) = row?;
            existing.insert(path, package);
        }
    }

    let mut seen = HashSet::<String>::with_capacity(report.packages.len());
    let mut stats = ManifestUpdateStats::default();

    for record in &report.packages {
        let canonical_path = record.canonical_path.to_string_lossy().to_string();
        let relative_path = record.relative_path.to_string_lossy().to_string();
        let modified_ns = record.modified_ns.to_string();
        seen.insert(canonical_path.clone());

        if let Some(previous) = existing.get(&canonical_path) {
            if previous.fingerprint == record.fingerprint
                && !repair_paths.contains(&record.canonical_path)
            {
                let placement_unchanged = previous.relative_path == relative_path
                    && previous.priority == record.priority
                    && previous.rule_ordinal == record.rule_ordinal as i64
                    && previous.load_sequence == record.load_sequence as i64
                    && previous.size_bytes == record.size_bytes as i64
                    && previous.modified_ns == modified_ns
                    && previous.integrity_token == record.integrity_token
                    && previous.safety_class == record.safety_class
                    && previous.parse_error.as_deref() == record.parse_error.as_deref();
                if placement_unchanged {
                    stats.unchanged_packages += 1;
                    continue;
                }

                tx.execute(
                    r#"
                    UPDATE packages
                    SET relative_path=?2, priority=?3, rule_ordinal=?4, load_sequence=?5,
                        size_bytes=?6, modified_ns=?7, integrity_token=?8, safety_class=?9, parse_error=?10
                    WHERE canonical_path=?1
                    "#,
                    params![
                        &canonical_path,
                        &relative_path,
                        record.priority,
                        record.rule_ordinal as i64,
                        record.load_sequence as i64,
                        record.size_bytes as i64,
                        &modified_ns,
                        &record.integrity_token,
                        &record.safety_class,
                        record.parse_error.as_deref(),
                    ],
                )?;
                stats.metadata_updated_packages += 1;
                continue;
            }
        }

        let parsed_blob = record
            .package
            .as_ref()
            .map(bincode::serialize)
            .transpose()
            .context("encode DBPF metadata cache")?;
        tx.execute(
            r#"
            INSERT INTO packages (
                canonical_path, relative_path, priority, rule_ordinal, load_sequence,
                size_bytes, modified_ns, integrity_token, fingerprint, safety_class, parse_error,
                resource_count, parsed_blob, parsed_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, NULL)
            ON CONFLICT(canonical_path) DO UPDATE SET
                relative_path=excluded.relative_path,
                priority=excluded.priority,
                rule_ordinal=excluded.rule_ordinal,
                load_sequence=excluded.load_sequence,
                size_bytes=excluded.size_bytes,
                modified_ns=excluded.modified_ns,
                integrity_token=excluded.integrity_token,
                fingerprint=excluded.fingerprint,
                safety_class=excluded.safety_class,
                parse_error=excluded.parse_error,
                resource_count=excluded.resource_count,
                parsed_blob=excluded.parsed_blob,
                parsed_json=NULL
            "#,
            params![
                &canonical_path,
                &relative_path,
                record.priority,
                record.rule_ordinal as i64,
                record.load_sequence as i64,
                record.size_bytes as i64,
                &modified_ns,
                &record.integrity_token,
                &record.fingerprint,
                &record.safety_class,
                record.parse_error.as_deref(),
                record
                    .package
                    .as_ref()
                    .map(|package| package.entries.len() as i64)
                    .unwrap_or(0),
                parsed_blob,
            ],
        )?;

        let package_id: i64 = tx.query_row(
            "SELECT package_id FROM packages WHERE canonical_path = ?1",
            [&canonical_path],
            |row| row.get(0),
        )?;
        tx.execute("DELETE FROM resources WHERE package_id = ?1", [package_id])?;

        if let Some(package) = &record.package {
            let mut insert = tx.prepare_cached(
                "INSERT INTO resources (package_id, source_entry_index, type_id, group_id, instance_id, source_offset, stored_size, uncompressed_size, compression_type) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for entry in &package.entries {
                insert.execute(params![
                    package_id,
                    entry.source_entry_index as i64,
                    entry.key.type_id as i64,
                    entry.key.group_id as i64,
                    format!("{:016X}", entry.key.instance_id),
                    entry.source_offset as i64,
                    entry.stored_size as i64,
                    entry.uncompressed_size as i64,
                    entry.compression_type as i64,
                ])?;
            }
        }
        stats.updated_packages += 1;
    }

    let removed = existing
        .iter()
        .filter(|(path, _)| !seen.contains(*path))
        .map(|(_, package)| package.package_id)
        .collect::<Vec<_>>();
    for package_id in &removed {
        tx.execute("DELETE FROM resources WHERE package_id = ?1", [package_id])?;
        tx.execute("DELETE FROM packages WHERE package_id = ?1", [package_id])?;
    }
    stats.removed_packages = removed.len();
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbpf::{DbpfHeader, DbpfPackage, ResourceEntry, ResourceKey};
    use crate::scanner::{PackageInventoryRecord, PackageRecord};
    use crate::snapshot::compute_manifest_identity;
    use tempfile::tempdir;

    fn sample_report() -> ScanReport {
        let path = PathBuf::from("C:/Mods/Test.package");
        ScanReport {
            mods_dir: PathBuf::from("C:/Mods"),
            packages: vec![PackageRecord {
                canonical_path: path.clone(),
                relative_path: PathBuf::from("Test.package"),
                priority: 500,
                rule_ordinal: 0,
                load_sequence: 0,
                size_bytes: 256,
                modified_ns: 123,
                integrity_token: "blake3:test".into(),
                fingerprint: "v6:strict-layout:test".into(),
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
                        key: ResourceKey {
                            type_id: 1,
                            group_id: 2,
                            instance_id: 3,
                        },
                        source_offset: 132,
                        stored_size: 16,
                        uncompressed_size: 16,
                        compression_type: 0,
                        committed: 1,
                        source_entry_index: 0,
                    }],
                    index_hash: "test-index".into(),
                    duplicate_keys_inside_package: false,
                }),
                parse_error: None,
                safety_class: "merge-safe".into(),
                cache_hit: false,
            }],
            parsed_count: 1,
            passthrough_count: 0,
            total_resources: 1,
            cache_hit_count: 0,
        }
    }

    fn inventory_for(report: &ScanReport) -> PackageInventory {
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

    #[test]
    fn inventory_identity_matches_full_scan_identity() -> Result<()> {
        let temp = tempdir()?;
        let report = sample_report();
        let mut db = ManifestDb::open(temp.path().join("manifest.sqlite"))?;
        db.update_scan(&report)?;
        let summary = db
            .match_inventory(&inventory_for(&report))?
            .ok_or_else(|| anyhow::anyhow!("expected warm manifest match"))?;
        assert_eq!(summary.package_count, 1);
        assert_eq!(summary.total_resources, 1);
        assert_eq!(
            summary.manifest_identity,
            compute_manifest_identity(&report)
        );
        Ok(())
    }

    #[test]
    fn stored_inventory_is_scoped_to_the_expected_root_without_decoding_indexes() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path().canonicalize()?;
        let mut report = sample_report();
        report.mods_dir = root.clone();
        report.packages[0].canonical_path = root.join("Test.package");
        let mut db = ManifestDb::open(temp.path().join("manifest.sqlite"))?;
        db.update_scan(&report)?;
        db.connection
            .execute("UPDATE packages SET parsed_blob=x'00'", [])?;
        assert_eq!(db.load_inventory(&root)?, inventory_for(&report));
        assert!(db.load_inventory(&root.join("different-mods")).is_err());
        Ok(())
    }

    #[test]
    fn stored_inventory_rejects_corrupt_paths_numbers_and_identity() -> Result<()> {
        let temp = tempdir()?;
        let root = temp.path().canonicalize()?;
        let mut report = sample_report();
        report.mods_dir = root.clone();
        report.packages[0].canonical_path = root.join("Test.package");
        for (index, change) in [
            "relative_path='../Test.package'",
            "relative_path=''",
            "rule_ordinal=-1",
            "load_sequence=1",
            "load_sequence=-1",
            "size_bytes=-1",
            "modified_ns='not-a-time'",
            "integrity_token=''",
        ]
        .into_iter()
        .enumerate()
        {
            let mut db = ManifestDb::open(temp.path().join(format!("manifest-{index}.sqlite")))?;
            db.update_scan(&report)?;
            db.connection
                .execute(&format!("UPDATE packages SET {change}"), [])?;
            assert!(
                db.load_inventory(&root).is_err(),
                "accepted corrupt row: {change}"
            );
        }
        Ok(())
    }

    #[test]
    fn cache_loader_skips_obsolete_and_corrupt_parsed_rows() -> Result<()> {
        let temp = tempdir()?;
        let report = sample_report();
        let mut db = ManifestDb::open(temp.path().join("manifest.sqlite"))?;
        db.update_scan(&report)?;

        db.connection.execute(
            "UPDATE packages SET fingerprint='v5:strong-identity:obsolete', parsed_blob=x'00'",
            [],
        )?;
        assert!(db.load_cache()?.is_empty());

        db.connection.execute(
            "UPDATE packages SET fingerprint=?1, parsed_blob=x'00'",
            params![crate::scanner::PARSER_CACHE_PREFIX],
        )?;
        assert!(db.load_cache()?.is_empty());
        Ok(())
    }

    #[test]
    fn inventory_rejects_obsolete_parser_cache_format() -> Result<()> {
        let temp = tempdir()?;
        let report = sample_report();
        let mut db = ManifestDb::open(temp.path().join("manifest.sqlite"))?;
        db.update_scan(&report)?;
        db.connection
            .execute("UPDATE packages SET fingerprint='v3:obsolete'", [])?;
        assert!(db.match_inventory(&inventory_for(&report))?.is_none());
        Ok(())
    }
}

#[cfg(test)]
#[path = "manifest_repair_tests.rs"]
mod repair_tests;
