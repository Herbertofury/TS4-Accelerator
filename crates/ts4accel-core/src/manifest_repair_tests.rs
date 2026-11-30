//! Synthetic-only regression tests for durable parse-cache corruption repair.
use super::*;
use crate::dbpf::{write_front_indexed_shard, ResourceEntry, ResourceKey, ShardInput};
use crate::resource_cfg::ResourceConfig;
use tempfile::{tempdir, TempDir};

struct Fixture {
    _temp: TempDir,
    mods: PathBuf,
    source: PathBuf,
    db: ManifestDb,
    baseline: ScanReport,
}

impl Fixture {
    fn new(full_hash: bool, parsed: bool) -> Result<Self> {
        let temp = tempdir()?;
        let mods = temp.path().join("Mods");
        std::fs::create_dir(&mods)?;
        let source = mods.join("Test.package");
        if parsed {
            let raw = temp.path().join("payload.raw");
            std::fs::write(&raw, b"fixture-payload")?;
            let entry = ResourceEntry {
                key: ResourceKey {
                    type_id: 1,
                    group_id: 2,
                    instance_id: 3,
                },
                source_offset: 0,
                stored_size: 15,
                uncompressed_size: 15,
                compression_type: 0,
                committed: 1,
                source_entry_index: 0,
            };
            write_front_indexed_shard(
                &source,
                &[ShardInput {
                    package_path: &raw,
                    entry: &entry,
                }],
            )?;
        } else {
            std::fs::write(&source, b"not-a-dbpf")?;
        }
        let baseline = scan_packages(&ScanOptions {
            mods_dir: mods.clone(),
            resource_cfg: ResourceConfig::load(None)?,
            full_hash,
            cache: None,
        })?;
        assert_eq!(baseline.packages.len(), 1);
        assert_eq!(baseline.packages[0].package.is_some(), parsed);
        let mut db = ManifestDb::open(temp.path().join("manifest.sqlite"))?;
        db.update_scan(&baseline)?;
        Ok(Self {
            _temp: temp,
            mods,
            source,
            db,
            baseline,
        })
    }

    fn options(&self, full_hash: bool) -> Result<ScanOptions> {
        Ok(ScanOptions {
            mods_dir: self.mods.clone(),
            resource_cfg: ResourceConfig::load(None)?,
            full_hash,
            cache: None,
        })
    }

    fn scan(&self, full_hash: bool) -> Result<CacheRepairScan> {
        self.db
            .load_cache_with_repairs()?
            .scan(self.options(full_hash)?)
    }

    fn corrupt_blob(&self) -> Result<()> {
        self.db
            .connection
            .execute("UPDATE packages SET parsed_blob=x'00'", [])?;
        Ok(())
    }

    fn payloads(&self) -> Result<(Option<Vec<u8>>, Option<String>)> {
        Ok(self.db.connection.query_row(
            "SELECT parsed_blob, parsed_json FROM packages",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }
}

#[test]
fn repair_binary_is_durable_and_rebuilds_resource_rows() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    f.db.connection
        .execute("UPDATE packages SET resource_count=99", [])?;
    f.db.connection
        .execute("UPDATE resources SET type_id=999", [])?;
    let scan = f.scan(false)?;
    assert_eq!(scan.report().cache_hit_count, 0);
    assert_eq!(scan.repairs.len(), 1);
    assert_eq!(
        scan.report().packages[0].fingerprint,
        f.baseline.packages[0].fingerprint
    );
    let stats = f.db.update_scan_with_repairs(&scan)?;
    assert_eq!(stats.repaired_packages, 1);
    assert_eq!(stats.manifest.updated_packages, 1);
    assert_eq!(stats.manifest.unchanged_packages, 0);
    let counts: (i64, i64, i64) = f.db.connection.query_row(
        "SELECT resource_count, (SELECT COUNT(*) FROM resources),
         (SELECT type_id FROM resources LIMIT 1) FROM packages",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(counts, (1, 1, 1));
    let (blob, json) = f.payloads()?;
    let decoded: crate::dbpf::DbpfPackage = bincode::deserialize(&blob.unwrap())?;
    assert_eq!(decoded.entries.len(), 1);
    assert!(json.is_none());
    let next = f.scan(false)?;
    assert_eq!(next.report().cache_hit_count, 1);
    assert!(next.repairs.is_empty());
    assert_eq!(f.db.update_scan_with_repairs(&next)?.repaired_packages, 0);
    // Reusing old provenance does not force another rewrite after repair.
    let repaired_payloads = f.payloads()?;
    assert!(f.db.update_scan_with_repairs(&scan).is_err());
    assert_eq!(f.payloads()?, repaired_payloads);
    Ok(())
}

#[test]
fn repair_corrupt_blob_does_not_fall_back_to_valid_json() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    let mut alternative = f.baseline.packages[0].package.clone().unwrap();
    alternative.index_hash = "wrong-json-package".into();
    f.db.connection.execute(
        "UPDATE packages SET parsed_blob=x'00', parsed_json=?1",
        [serde_json::to_string(&alternative)?],
    )?;
    let scan = f.scan(false)?;
    assert_eq!(scan.report().cache_hit_count, 0);
    assert_ne!(
        scan.report().packages[0]
            .package
            .as_ref()
            .unwrap()
            .index_hash,
        alternative.index_hash
    );
    assert_eq!(f.db.update_scan_with_repairs(&scan)?.repaired_packages, 1);
    assert!(f.payloads()?.1.is_none());
    assert_eq!(f.scan(false)?.report().cache_hit_count, 1);
    Ok(())
}

#[test]
fn repair_corrupt_legacy_json_is_durable() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.db.connection.execute(
        "UPDATE packages SET parsed_blob=NULL, parsed_json='{broken'",
        [],
    )?;
    let scan = f.scan(false)?;
    assert_eq!(scan.report().cache_hit_count, 0);
    assert_eq!(f.db.update_scan_with_repairs(&scan)?.repaired_packages, 1);
    assert!(f.payloads()?.0.is_some());
    assert!(f.payloads()?.1.is_none());
    assert_eq!(f.scan(false)?.report().cache_hit_count, 1);
    Ok(())
}

#[test]
fn repair_valid_json_and_binary_hits_are_not_rewritten() -> Result<()> {
    for json_only in [false, true] {
        let mut f = Fixture::new(false, true)?;
        if json_only {
            f.db.connection.execute(
                "UPDATE packages SET parsed_blob=NULL, parsed_json=?1",
                [serde_json::to_string(
                    f.baseline.packages[0].package.as_ref().unwrap(),
                )?],
            )?;
        }
        let before = f.payloads()?;
        let scan = f.scan(false)?;
        assert_eq!(scan.report().cache_hit_count, 1);
        assert!(scan.repairs.is_empty());
        let stats = f.db.update_scan_with_repairs(&scan)?;
        assert_eq!(stats.repaired_packages, 0);
        assert_eq!(stats.manifest.unchanged_packages, 1);
        assert_eq!(f.payloads()?, before);
    }
    Ok(())
}

#[test]
fn repair_full_hash_miss_does_not_force_payload_rewrite() -> Result<()> {
    // Seed with full hashing too, including on Windows where ordinary scans may
    // use an NTFS token. This isolates the equal-fingerprint branch everywhere.
    let mut f = Fixture::new(true, true)?;
    f.corrupt_blob()?;
    let before = f.payloads()?;
    let scan = f.scan(true)?;
    assert_eq!(scan.report().cache_hit_count, 0);
    assert!(scan.repairs.is_empty());
    assert_eq!(
        scan.report().packages[0].fingerprint,
        f.baseline.packages[0].fingerprint
    );
    let stats = f.db.update_scan_with_repairs(&scan)?;
    assert_eq!(stats.repaired_packages, 0);
    assert_eq!(stats.manifest.unchanged_packages, 1);
    assert_eq!(f.payloads()?, before);
    Ok(())
}

#[test]
fn repair_absent_payload_is_a_hit_and_fresh_passthrough_can_be_repaired() -> Result<()> {
    let mut f = Fixture::new(false, false)?;
    let hit = f.scan(false)?;
    assert_eq!(hit.report().cache_hit_count, 1);
    assert!(hit.repairs.is_empty());
    f.corrupt_blob()?;
    let scan = f.scan(false)?;
    assert_eq!(scan.report().cache_hit_count, 0);
    assert!(scan.report().packages[0].package.is_none());
    assert_eq!(f.db.update_scan_with_repairs(&scan)?.repaired_packages, 1);
    assert_eq!(f.payloads()?, (None, None));
    let count: i64 =
        f.db.connection
            .query_row("SELECT COUNT(*) FROM resources", [], |r| r.get(0))?;
    assert_eq!(count, 0);
    assert_eq!(f.scan(false)?.report().cache_hit_count, 1);
    Ok(())
}

#[test]
fn repair_changed_source_uses_ordinary_update_and_deleted_source_is_not_repaired() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    let loaded = f.db.load_cache_with_repairs()?;
    std::fs::write(&f.source, b"changed-source")?;
    let scan = loaded.scan(f.options(false)?)?;
    assert!(scan.repairs.is_empty());
    assert_ne!(
        scan.report().packages[0].fingerprint,
        f.baseline.packages[0].fingerprint
    );
    let stats = f.db.update_scan_with_repairs(&scan)?;
    assert_eq!(stats.repaired_packages, 0);
    assert_eq!(stats.manifest.updated_packages, 1);
    f.corrupt_blob()?;
    let loaded = f.db.load_cache_with_repairs()?;
    std::fs::remove_file(&f.source)?;
    let scan = loaded.scan(f.options(false)?)?;
    assert!(scan.repairs.is_empty());
    assert!(scan.report().packages.is_empty());
    let stats = f.db.update_scan_with_repairs(&scan)?;
    assert_eq!(stats.repaired_packages, 0);
    assert_eq!(stats.manifest.removed_packages, 1);
    Ok(())
}

#[test]
fn repair_stale_encoding_provenance_cannot_force_rewrite() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    let scan = f.scan(false)?;
    assert_eq!(scan.repairs.len(), 1);
    // Simulate another cache writer replacing the encoding after our scan.
    let replacement = bincode::serialize(f.baseline.packages[0].package.as_ref().unwrap())?;
    f.db.connection
        .execute("UPDATE packages SET parsed_blob=?1", [replacement])?;
    let before = f.payloads()?;
    assert!(f.db.update_scan_with_repairs(&scan).is_err());
    assert_eq!(f.payloads()?, before);
    Ok(())
}

#[test]
fn repair_rejects_ineligible_loaded_identity_and_parser_version() -> Result<()> {
    for update in [
        "UPDATE packages SET integrity_token=''",
        "UPDATE packages SET integrity_token='different-token'",
        "UPDATE packages SET size_bytes=size_bytes+1",
        "UPDATE packages SET modified_ns='different-time'",
        "UPDATE packages SET fingerprint='v5:strong-identity:old'",
        "UPDATE packages SET fingerprint='v6:strict-layout:different-fingerprint'",
    ] {
        let mut f = Fixture::new(false, true)?;
        f.corrupt_blob()?;
        f.db.connection.execute(update, [])?;
        let scan = f.scan(false)?;
        assert!(scan.repairs.is_empty(), "{update}");
        assert_eq!(
            f.db.update_scan_with_repairs(&scan)?.repaired_packages,
            0,
            "{update}"
        );
    }
    Ok(())
}

#[test]
fn repair_transaction_rechecks_current_identity_and_unselected_json() -> Result<()> {
    for update in [
        "UPDATE packages SET integrity_token='new-token'",
        "UPDATE packages SET size_bytes=size_bytes+1",
        "UPDATE packages SET modified_ns='new-time'",
        "UPDATE packages SET parsed_json='new-encoding'",
    ] {
        let mut f = Fixture::new(false, true)?;
        f.corrupt_blob()?;
        let scan = f.scan(false)?;
        assert_eq!(scan.repairs.len(), 1);
        f.db.connection.execute(update, [])?;
        let before = f.payloads()?;
        let identity_before: (i64, String, String) = f.db.connection.query_row(
            "SELECT size_bytes, modified_ns, integrity_token FROM packages",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert!(f.db.update_scan_with_repairs(&scan).is_err(), "{update}");
        assert_eq!(f.payloads()?, before, "{update}");
        let identity_after: (i64, String, String) = f.db.connection.query_row(
            "SELECT size_bytes, modified_ns, integrity_token FROM packages",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(identity_after, identity_before, "{update}");
    }
    Ok(())
}

#[test]
fn repair_resource_failure_rolls_back_package_and_resources_together() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    f.db.connection
        .execute("UPDATE packages SET resource_count=99", [])?;
    f.db.connection
        .execute("UPDATE resources SET type_id=999", [])?;
    let before = f.payloads()?;
    f.db.connection.execute_batch(
        "CREATE TRIGGER fail_repair BEFORE INSERT ON resources BEGIN
         SELECT RAISE(ABORT, 'injected resource failure'); END;",
    )?;
    let scan = f.scan(false)?;
    assert!(f.db.update_scan_with_repairs(&scan).is_err());
    assert_eq!(f.payloads()?, before);
    let state: (i64, i64, i64) = f.db.connection.query_row(
        "SELECT resource_count, (SELECT COUNT(*) FROM resources),
         (SELECT type_id FROM resources LIMIT 1) FROM packages",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    assert_eq!(state, (99, 1, 999));
    f.db.connection.execute_batch("DROP TRIGGER fail_repair;")?;
    assert_eq!(f.db.update_scan_with_repairs(&scan)?.repaired_packages, 1);
    Ok(())
}

#[test]
fn repair_extra_source_fence_rejects_changed_source() -> Result<()> {
    let f = Fixture::new(false, true)?;
    verify_repair_source(&f.baseline.packages[0])?;
    std::fs::write(&f.source, b"changed-after-parse")?;
    assert!(verify_repair_source(&f.baseline.packages[0]).is_err());
    Ok(())
}

#[test]
fn repair_changed_current_fingerprint_aborts_without_overwriting_newer_row() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    let scan = f.scan(false)?;
    f.db.connection.execute(
        "UPDATE packages SET fingerprint='v6:strict-layout:newer-row'",
        [],
    )?;
    let before = f.payloads()?;
    assert!(f.db.update_scan_with_repairs(&scan).is_err());
    let fingerprint: String =
        f.db.connection
            .query_row("SELECT fingerprint FROM packages", [], |r| r.get(0))?;
    assert_eq!(fingerprint, "v6:strict-layout:newer-row");
    assert_eq!(f.payloads()?, before);
    Ok(())
}

#[test]
fn repair_deleted_current_row_aborts_without_recreating_it() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    let scan = f.scan(false)?;
    f.db.connection
        .execute_batch("DELETE FROM resources; DELETE FROM packages;")?;
    assert!(f.db.update_scan_with_repairs(&scan).is_err());
    let count: i64 =
        f.db.connection
            .query_row("SELECT COUNT(*) FROM packages", [], |r| r.get(0))?;
    assert_eq!(count, 0);
    Ok(())
}

// Whole-row snapshots ensure unrelated updates, insertions, removals, and resource
// rewrites cannot leak out when any intended repair target becomes stale.
type SqlRows = Vec<Vec<rusqlite::types::Value>>;

fn manifest_rows(connection: &Connection) -> Result<(SqlRows, SqlRows)> {
    fn rows(connection: &Connection, sql: &str) -> Result<SqlRows> {
        let mut statement = connection.prepare(sql)?;
        let columns = statement.column_count();
        let rows = statement.query_map([], |row| {
            (0..columns).map(|column| row.get(column)).collect()
        })?;
        Ok(rows.collect::<rusqlite::Result<SqlRows>>()?)
    }
    Ok((
        rows(connection, "SELECT * FROM packages ORDER BY package_id")?,
        rows(connection, "SELECT * FROM resources ORDER BY resource_id")?,
    ))
}

#[test]
fn repair_second_connection_stale_target_aborts_every_mixed_report_write() -> Result<()> {
    for delete_target in [false, true] {
        let mut f = Fixture::new(false, true)?;
        for name in ["AChanged.package", "BDeleted.package", "ZRepair.package"] {
            std::fs::copy(&f.source, f.mods.join(name))?;
        }
        let baseline = scan_packages(&f.options(false)?)?;
        assert_eq!(baseline.packages.len(), 4);
        f.db.update_scan(&baseline)?;
        f.db.connection.execute(
            "UPDATE packages SET parsed_blob=x'00'
             WHERE relative_path IN ('Test.package', 'ZRepair.package')",
            [],
        )?;
        let loaded = f.db.load_cache_with_repairs()?;
        std::fs::write(f.mods.join("AChanged.package"), b"changed-package")?;
        std::fs::remove_file(f.mods.join("BDeleted.package"))?;
        std::fs::copy(&f.source, f.mods.join("CNew.package"))?;
        let scan = loaded.scan(f.options(false)?)?;
        assert_eq!(scan.report().packages.len(), 4);
        assert_eq!(scan.repairs.len(), 2);
        // This is a distinct SQLite connection, not an edit through the updater.
        let writer = ManifestDb::open(f._temp.path().join("manifest.sqlite"))?;
        let journal_mode: String =
            writer
                .connection
                .query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        assert_eq!(journal_mode, "wal");
        if delete_target {
            writer.connection.execute_batch(
                "BEGIN IMMEDIATE;
                 DELETE FROM resources WHERE package_id IN (
                    SELECT package_id FROM packages WHERE relative_path='ZRepair.package'
                 );
                 DELETE FROM packages WHERE relative_path='ZRepair.package';
                 COMMIT;",
            )?;
        } else {
            writer.connection.execute(
                "UPDATE packages SET fingerprint='v6:strict-layout:second-connection'
                 WHERE relative_path='ZRepair.package'",
                [],
            )?;
        }
        let before = manifest_rows(&f.db.connection)?;
        let changes_before: i64 =
            f.db.connection
                .query_row("SELECT total_changes()", [], |row| row.get(0))?;
        let error =
            f.db.update_scan_with_repairs(&scan)
                .err()
                .expect("the second connection changed an intended repair target");
        assert!(error
            .to_string()
            .contains("cache repair target changed; reload and rescan:"));
        let changes_after: i64 =
            f.db.connection
                .query_row("SELECT total_changes()", [], |row| row.get(0))?;
        assert_eq!(
            changes_after, changes_before,
            "no writes may even be attempted"
        );
        assert_eq!(manifest_rows(&f.db.connection)?, before);
        assert_eq!(manifest_rows(&writer.connection)?, before);
    }
    Ok(())
}

#[test]
fn repair_second_connection_write_lock_rolls_back_and_retry_repairs() -> Result<()> {
    let mut f = Fixture::new(false, true)?;
    f.corrupt_blob()?;
    let scan = f.scan(false)?;
    assert_eq!(scan.repairs.len(), 1);
    let writer = ManifestDb::open(f._temp.path().join("manifest.sqlite"))?;
    f.db.connection.busy_timeout(std::time::Duration::ZERO)?;
    let before = manifest_rows(&f.db.connection)?;
    writer.connection.execute_batch("BEGIN IMMEDIATE;")?;
    let error =
        f.db.update_scan_with_repairs(&scan)
            .err()
            .expect("another connection holds the SQLite write lock");
    assert!(
        matches!(
            error.downcast_ref::<rusqlite::Error>(),
            Some(rusqlite::Error::SqliteFailure(details, _))
                if details.code == rusqlite::ErrorCode::DatabaseBusy
        ),
        "{error:#}"
    );
    assert_eq!(manifest_rows(&f.db.connection)?, before);
    writer.connection.execute_batch("ROLLBACK;")?;
    assert_eq!(manifest_rows(&writer.connection)?, before);
    let stats = f.db.update_scan_with_repairs(&scan)?;
    assert_eq!(stats.repaired_packages, 1);
    assert_eq!(stats.manifest.updated_packages, 1);
    assert_eq!(f.scan(false)?.report().cache_hit_count, 1);
    Ok(())
}
