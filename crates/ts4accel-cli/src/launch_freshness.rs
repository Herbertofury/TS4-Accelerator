//! Freshness checks shared by preparation, publication and suspended launch.
//!
//! The Windows file leases reject existing writers and deny subsequent writes
//! and replacement of known files. Directory leases deny directory renames;
//! they do not prevent new children. Whole-inventory enumeration and the journal
//! fence detect namespace changes observed before resume. This is deliberately
//! not a claim of an atomic snapshot of an arbitrarily changing Mods tree.

use anyhow::{bail, ensure, Context, Result};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
#[cfg(any(windows, test))]
use ts4accel_core::{commit_journal_fence, verify_journal_fence, JournalFenceResult};
use ts4accel_core::{
    inventory_from_report, scan_package_inventory, verify_inventory_metadata_unchanged,
    JournalFence, PackageInventory, ResourceConfig, ScanReport,
};

pub struct ConfigurationSnapshot {
    requested_path: PathBuf,
    canonical_path: Option<PathBuf>,
    bytes: Option<Vec<u8>>,
    _lease: Option<File>,
}

impl ConfigurationSnapshot {
    pub fn load(mods: &Path, explicit: Option<&Path>) -> Result<(ResourceConfig, Self)> {
        let requested = explicit.map_or_else(|| mods.join("Resource.cfg"), PathBuf::from);
        let requested_path = if requested.is_absolute() {
            requested
        } else {
            std::env::current_dir()?.join(requested)
        };
        let exists = match fs::symlink_metadata(&requested_path) {
            Ok(_) => true,
            Err(error) if error.kind() == ErrorKind::NotFound && explicit.is_none() => false,
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("inspect Resource.cfg: {}", requested_path.display()))
            }
        };
        let (canonical_path, bytes, lease) = if exists {
            let canonical = fs::canonicalize(&requested_path)?;
            let lease = lease_file(&canonical)?;
            let bytes = fs::read(&canonical)?;
            (Some(canonical), Some(bytes), Some(lease))
        } else {
            (None, None, None)
        };
        // Parse the same resolved file that is leased, then verify the requested
        // name still resolves there. A supplied missing configuration is fatal.
        let config = ResourceConfig::load(canonical_path.as_deref())?;
        let snapshot = Self {
            requested_path,
            canonical_path,
            bytes,
            _lease: lease,
        };
        snapshot.verify()?;
        Ok((config, snapshot))
    }

    fn verify(&self) -> Result<()> {
        match (&self.canonical_path, &self.bytes) {
            (Some(expected_path), Some(expected_bytes)) => {
                let actual_path = fs::canonicalize(&self.requested_path).context(
                    "Resource.cfg disappeared or became inaccessible during preparation",
                )?;
                ensure!(
                    actual_path == *expected_path,
                    "Resource.cfg target changed during preparation"
                );
                let bytes = fs::read(expected_path).context("recheck Resource.cfg bytes")?;
                ensure!(
                    bytes == *expected_bytes,
                    "Resource.cfg contents changed during preparation"
                );
            }
            (None, None) => match fs::symlink_metadata(&self.requested_path) {
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error).context("recheck absent Resource.cfg"),
                Ok(_) => bail!(
                    "Resource.cfg appeared during preparation; retry with its actual load rules"
                ),
            },
            _ => bail!("inconsistent Resource.cfg freshness state"),
        }
        Ok(())
    }
}

pub struct SourceFreshness {
    inventory: PackageInventory,
    resource_cfg: ResourceConfig,
    configuration: ConfigurationSnapshot,
    _leases: Vec<File>,
}

impl SourceFreshness {
    pub fn new(
        inventory: PackageInventory,
        resource_cfg: ResourceConfig,
        configuration: ConfigurationSnapshot,
    ) -> Result<Self> {
        let leases = lease_inventory(&inventory, &configuration)?;
        let result = Self {
            inventory,
            resource_cfg,
            configuration,
            _leases: leases,
        };
        // Validate after all leases have been acquired. An already-open writer
        // makes Windows lease acquisition fail instead of hiding pending USNs.
        result.verify_unchanged()?;
        Ok(result)
    }

    pub fn inventory(&self) -> &PackageInventory {
        &self.inventory
    }

    pub fn resource_cfg(&self) -> &ResourceConfig {
        &self.resource_cfg
    }

    pub fn adopt_scan(&mut self, report: &ScanReport) -> Result<()> {
        let scanned = inventory_from_report(report);
        ensure_inventory_layout(&self.inventory, &scanned)?;
        // A full-hash scan intentionally changes the token algorithm on NTFS.
        // Preserve that stronger expectation for the final content recheck.
        for (before, after) in self.inventory.packages.iter().zip(&scanned.packages) {
            ensure!(
                before.integrity_token == after.integrity_token
                    || (before.integrity_token.starts_with("ntfs-usn:")
                        && after.integrity_token.starts_with("blake3:")),
                "source identity changed while scanning: {}",
                before.canonical_path.display()
            );
        }
        self.inventory = scanned;
        self.verify_unchanged()?;
        Ok(())
    }

    pub fn verify_unchanged(&self) -> Result<usize> {
        self.configuration.verify()?;
        let current = scan_package_inventory(&self.inventory.mods_dir, &self.resource_cfg)
            .context(
                "authoritative final Mods inventory failed; launch the game normally or retry",
            )?;
        ensure_inventory_layout(&self.inventory, &current)?;
        let mut requires_content_recheck = false;
        for (expected, actual) in self.inventory.packages.iter().zip(&current.packages) {
            if expected.integrity_token == actual.integrity_token {
                continue;
            }
            if expected.integrity_token.starts_with("blake3:")
                && actual.integrity_token.starts_with("ntfs-usn:")
            {
                requires_content_recheck = true;
            } else {
                bail!(
                    "source package identity changed: {}",
                    expected.canonical_path.display()
                );
            }
        }
        if requires_content_recheck {
            verify_inventory_metadata_unchanged(&self.inventory)?;
        }
        self.configuration.verify()?;
        Ok(current.packages.len())
    }
}

fn ensure_inventory_layout(expected: &PackageInventory, actual: &PackageInventory) -> Result<()> {
    ensure!(
        expected.mods_dir == actual.mods_dir && expected.packages.len() == actual.packages.len(),
        "Mods package inventory changed (added/deleted packages or root replacement); retry preparation"
    );
    for (expected, actual) in expected.packages.iter().zip(&actual.packages) {
        ensure!(
            expected.canonical_path == actual.canonical_path
                && expected.relative_path == actual.relative_path
                && expected.priority == actual.priority
                && expected.rule_ordinal == actual.rule_ordinal
                && expected.load_sequence == actual.load_sequence
                && expected.size_bytes == actual.size_bytes
                && expected.modified_ns == actual.modified_ns,
            "Mods package inventory, load order or metadata changed: {}",
            expected.canonical_path.display()
        );
    }
    Ok(())
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub struct LaunchFreshness {
    sources: SourceFreshness,
    journal_fence: Option<(PathBuf, JournalFence)>,
}

impl LaunchFreshness {
    pub fn new(sources: SourceFreshness, journal_fence: Option<(PathBuf, JournalFence)>) -> Self {
        Self {
            sources,
            journal_fence,
        }
    }

    #[cfg(any(windows, test))]
    pub fn verify_before_resume(self) -> Result<VerifiedLaunch> {
        let count = self.sources.verify_unchanged()?;
        let mut journal_diagnostic = None;
        let clean_checkpoint = if let Some((path, fence)) = self.journal_fence {
            match verify_journal_fence(fence) {
                Ok(JournalFenceResult::Clean {
                    fence,
                    records_scanned,
                }) => {
                    journal_diagnostic = Some(JournalDiagnostic::Clean(records_scanned));
                    Some((path, fence))
                }
                Ok(JournalFenceResult::Dirty(reason)) => {
                    bail!("final NTFS fence detected a Mods change; refusing accelerated resume: {reason}")
                }
                Ok(JournalFenceResult::Unsupported(reason)) => {
                    journal_diagnostic = Some(JournalDiagnostic::Unavailable(reason));
                    self.sources.verify_unchanged()?;
                    None
                }
                Err(error) => {
                    journal_diagnostic = Some(JournalDiagnostic::Failed(error));
                    self.sources.verify_unchanged()?;
                    None
                }
            }
        } else {
            None
        };
        Ok(VerifiedLaunch {
            _sources: self.sources,
            clean_checkpoint,
            package_count: count,
            journal_diagnostic,
        })
    }
}

#[cfg(any(windows, test))]
pub struct VerifiedLaunch {
    // Retain source/configuration leases until after ResumeThread succeeds.
    _sources: SourceFreshness,
    clean_checkpoint: Option<(PathBuf, JournalFence)>,
    package_count: usize,
    journal_diagnostic: Option<JournalDiagnostic>,
}

#[cfg(any(windows, test))]
enum JournalDiagnostic {
    Clean(usize),
    Unavailable(String),
    Failed(anyhow::Error),
}

#[cfg(any(windows, test))]
impl VerifiedLaunch {
    pub fn commit_after_resume(self) {
        // The caller has resumed the child. Release preparation leases before
        // optional checkpoint I/O or a potentially blocking diagnostic stream.
        drop(self._sources);
        if let Some((path, fence)) = self.clean_checkpoint {
            if let Err(error) = commit_journal_fence(&path, fence) {
                eprintln!("Warning: verified launch succeeded, but its optional journal checkpoint could not be advanced: {error:#}");
            }
        }
        match self.journal_diagnostic {
            Some(JournalDiagnostic::Clean(records_scanned)) => {
                println!("Final NTFS journal fence passed ({records_scanned} records examined)");
            }
            Some(JournalDiagnostic::Unavailable(reason)) => {
                eprintln!("NTFS fence was unavailable; the mandatory whole-inventory check was repeated before resume: {reason}");
            }
            Some(JournalDiagnostic::Failed(error)) => {
                eprintln!("NTFS fence failed; the mandatory whole-inventory check was repeated before resume: {error:#}");
            }
            None => {}
        }
        println!(
            "Final suspended-process inventory and Resource.cfg check passed ({} packages)",
            self.package_count
        );
    }
}

fn lease_file(path: &Path) -> Result<File> {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        options
            .share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).with_context(|| {
        format!(
            "cannot hold source read lease for {}; close mod editors or launch the game normally",
            path.display()
        )
    })?;
    ensure!(
        file.metadata()?.is_file(),
        "source is not a regular file: {}",
        path.display()
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        ensure!(
            file.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "source became a reparse point: {}",
            path.display()
        );
    }
    Ok(file)
}

#[cfg(windows)]
fn lease_inventory(
    inventory: &PackageInventory,
    config: &ConfigurationSnapshot,
) -> Result<Vec<File>> {
    use std::collections::BTreeSet;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    // Deny renaming/replacing each known ancestor as well as the files. Sharing
    // directory writes is necessary for ordinary read-only traversal; it means
    // new children remain possible and must be checked by enumeration/journal.
    let mut directories = BTreeSet::new();
    for path in inventory
        .packages
        .iter()
        .map(|p| &p.canonical_path)
        .chain(config.canonical_path.iter())
        .chain(std::iter::once(&inventory.mods_dir))
    {
        let first = if path == &inventory.mods_dir {
            Some(path.as_path())
        } else {
            path.parent()
        };
        if let Some(first) = first {
            for directory in first.ancestors() {
                if directory.parent().is_some() {
                    directories.insert(directory.to_path_buf());
                }
            }
        }
    }
    let mut leases = Vec::with_capacity(
        directories.len() + inventory.packages.len() + usize::from(config.canonical_path.is_some()),
    );
    for directory in directories {
        let handle = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&directory)
            .with_context(|| {
                format!(
                    "cannot hold source directory lease: {}",
                    directory.display()
                )
            })?;
        let metadata = handle.metadata()?;
        ensure!(
            metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "source directory is not a regular directory: {}",
            directory.display()
        );
        leases.push(handle);
    }
    // The first configuration lease predates the ancestor leases. Re-open the
    // current leaf only after those ancestors are protected, so a parent rename
    // cannot leave us protecting an old file while verifying its replacement.
    if let Some(path) = &config.canonical_path {
        leases.push(lease_file(path)?);
    }
    for package in &inventory.packages {
        leases.push(lease_file(&package.canonical_path)?);
    }
    Ok(leases)
}

#[cfg(not(windows))]
fn lease_inventory(
    _inventory: &PackageInventory,
    _config: &ConfigurationSnapshot,
) -> Result<Vec<File>> {
    // Ordinary POSIX read handles do not deny writers. Portable build checks use
    // content identities; injection is Windows-only.
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(windows))]
    use std::fs::FileTimes;
    use tempfile::{tempdir, TempDir};

    fn fixture() -> Result<(TempDir, PathBuf)> {
        let temp = tempdir()?;
        let mods = temp.path().join("Mods");
        fs::create_dir(&mods)?;
        fs::write(mods.join("one.package"), b"package original payload")?;
        Ok((temp, fs::canonicalize(mods)?))
    }

    fn capture(mods: &Path, cfg: Option<&Path>) -> Result<SourceFreshness> {
        let (config, snapshot) = ConfigurationSnapshot::load(mods, cfg)?;
        let inventory = scan_package_inventory(mods, &config)?;
        SourceFreshness::new(inventory, config, snapshot)
    }

    #[test]
    fn missing_journal_still_verifies_complete_sources() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let sources = capture(&mods, None)?;
        LaunchFreshness::new(sources, None)
            .verify_before_resume()?
            .commit_after_resume();
        Ok(())
    }

    #[test]
    fn new_package_without_a_journal_refuses_resume() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let sources = capture(&mods, None)?;
        fs::write(mods.join("new.package"), b"new source")?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[test]
    fn new_nested_directory_package_refuses_resume() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let sources = capture(&mods, None)?;
        fs::create_dir(mods.join("nested"))?;
        fs::write(mods.join("nested/new.package"), b"new source")?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[test]
    fn previously_missing_default_config_refuses_resume() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let sources = capture(&mods, None)?;
        fs::write(
            mods.join("Resource.cfg"),
            "Priority 900\nPackedFile *.package\n",
        )?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[test]
    fn explicit_missing_config_never_uses_defaults() -> Result<()> {
        let (_temp, mods) = fixture()?;
        assert!(ConfigurationSnapshot::load(&mods, Some(&mods.join("absent.cfg"))).is_err());
        Ok(())
    }

    #[cfg(not(windows))]
    #[test]
    fn same_size_mutation_with_restored_timestamp_refuses_resume() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let source = mods.join("one.package");
        let before = fs::metadata(&source)?.modified()?;
        let sources = capture(&mods, None)?;
        fs::write(&source, b"package modified payload")?;
        File::options()
            .write(true)
            .open(&source)?
            .set_times(FileTimes::new().set_modified(before))?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[cfg(not(windows))]
    #[test]
    fn deletion_or_rename_refuses_resume() -> Result<()> {
        for rename in [false, true] {
            let (_temp, mods) = fixture()?;
            let sources = capture(&mods, None)?;
            if rename {
                fs::rename(mods.join("one.package"), mods.join("renamed.package"))?;
            } else {
                fs::remove_file(mods.join("one.package"))?;
            }
            assert!(LaunchFreshness::new(sources, None)
                .verify_before_resume()
                .is_err());
        }
        Ok(())
    }

    #[cfg(not(windows))]
    #[test]
    fn external_config_byte_change_refuses_resume() -> Result<()> {
        let (temp, mods) = fixture()?;
        let cfg = temp.path().join("external.cfg");
        fs::write(&cfg, "Priority 500\nPackedFile *.package\n")?;
        let sources = capture(&mods, Some(&cfg))?;
        fs::write(&cfg, "Priority 900\nPackedFile *.package\n")?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[cfg(not(windows))]
    #[test]
    fn deleted_config_refuses_resume() -> Result<()> {
        let (_temp, mods) = fixture()?;
        fs::write(mods.join("Resource.cfg"), "PackedFile *.package\n")?;
        let sources = capture(&mods, None)?;
        fs::remove_file(mods.join("Resource.cfg"))?;
        assert!(LaunchFreshness::new(sources, None)
            .verify_before_resume()
            .is_err());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn external_config_lease_rejects_writes_and_replacement() -> Result<()> {
        let (temp, mods) = fixture()?;
        let cfg = temp.path().join("external.cfg");
        fs::write(&cfg, "PackedFile *.package\n")?;
        let sources = capture(&mods, Some(&cfg))?;
        assert!(File::options().write(true).open(&cfg).is_err());
        assert!(fs::remove_file(&cfg).is_err());
        drop(sources);
        assert!(File::options().write(true).open(&cfg).is_ok());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn configuration_replacement_is_leased_after_ancestor_protection() -> Result<()> {
        let (temp, mods) = fixture()?;
        let current = temp.path().join("external.cfg");
        let previous = temp.path().join("previous.cfg");
        let bytes = "PackedFile *.package\n";
        fs::write(&current, bytes)?;
        fs::write(&previous, bytes)?;
        let (config, mut snapshot) = ConfigurationSnapshot::load(&mods, Some(&current))?;
        // Model the initial handle surviving an ancestor rebind: path and bytes
        // still match, but that old handle protects a different file object.
        snapshot._lease = Some(lease_file(&previous)?);
        assert!(File::options().write(true).open(&current).is_ok());
        let inventory = scan_package_inventory(&mods, &config)?;
        let sources = SourceFreshness::new(inventory, config, snapshot)?;
        assert!(File::options().write(true).open(&current).is_err());
        assert!(fs::remove_file(&current).is_err());
        drop(sources);
        assert!(File::options().write(true).open(&current).is_ok());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn source_leases_reject_writes_delete_and_rename() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let source = mods.join("one.package");
        let sources = capture(&mods, None)?;
        assert!(File::options().write(true).open(&source).is_err());
        assert!(fs::remove_file(&source).is_err());
        assert!(fs::rename(&source, mods.join("renamed.package")).is_err());
        drop(sources);
        assert!(File::options().write(true).open(&source).is_ok());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn already_open_writer_prevents_accelerated_preparation() -> Result<()> {
        let (_temp, mods) = fixture()?;
        let writer = File::options().write(true).open(mods.join("one.package"))?;
        assert!(capture(&mods, None).is_err());
        drop(writer);
        assert!(capture(&mods, None).is_ok());
        Ok(())
    }
}
