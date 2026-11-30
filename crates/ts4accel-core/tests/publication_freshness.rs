use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::{tempdir, TempDir};
use ts4accel_core::{
    build_shadow, build_shadow_with_source_check, compile_resource_snapshot,
    compile_resource_snapshot_with_source_check, scan_packages, BuildOptions, ResourceConfig,
    SafetyPolicy, ScanOptions, ScanReport, Workspace,
};

fn fixture() -> Result<(TempDir, PathBuf, Workspace, SafetyPolicy, ScanReport)> {
    let temp = tempdir()?;
    let mods = temp.path().join("Mods");
    fs::create_dir(&mods)?;
    fs::write(mods.join("source.package"), b"opaque passthrough source")?;
    let mods = fs::canonicalize(mods)?;
    let workspace = Workspace::new(temp.path().join("Accelerator"));
    let safety = SafetyPolicy::new(&workspace.root, [mods.clone()])?;
    let report = scan(&mods)?;
    Ok((temp, mods, workspace, safety, report))
}

fn scan(mods: &Path) -> Result<ScanReport> {
    scan_packages(&ScanOptions {
        mods_dir: mods.to_path_buf(),
        resource_cfg: ResourceConfig::load(None)?,
        full_hash: true,
        cache: None,
    })
}

fn active_files(root: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut result = BTreeMap::new();
    for entry in walkdir::WalkDir::new(root) {
        let entry = entry?;
        if entry.file_type().is_file() {
            result.insert(
                entry.path().strip_prefix(root)?.to_path_buf(),
                fs::read(entry.path())?,
            );
        }
    }
    Ok(result)
}

#[test]
fn refused_shadow_publication_preserves_previous_active_generation() -> Result<()> {
    let (_temp, mods, workspace, safety, first) = fixture()?;
    let options = BuildOptions::default();
    build_shadow(&first, &workspace, &safety, &options)?;
    let before = active_files(&workspace.shadow_mods)?;
    let seal_before = fs::read(workspace.state.join("shadow-seal.json"))?;
    let plan_before = fs::read(workspace.state.join("last-plan.json"))?;
    fs::write(mods.join("added.package"), b"second opaque package")?;
    let changed = scan(&mods)?;
    let mut checked = false;
    let result = build_shadow_with_source_check(&changed, &workspace, &safety, &options, || {
        checked = true;
        assert_eq!(active_files(&workspace.shadow_mods)?, before);
        bail!("configuration changed before publish")
    });
    assert!(checked && result.is_err());
    assert_eq!(active_files(&workspace.shadow_mods)?, before);
    assert_eq!(
        fs::read(workspace.state.join("shadow-seal.json"))?,
        seal_before
    );
    assert_eq!(
        fs::read(workspace.state.join("last-plan.json"))?,
        plan_before
    );
    Ok(())
}

#[test]
fn refused_final_seal_rolls_back_active_shadow_and_preserves_previous_seal() -> Result<()> {
    let (_temp, mods, workspace, safety, first) = fixture()?;
    let options = BuildOptions::default();
    build_shadow(&first, &workspace, &safety, &options)?;
    let before = active_files(&workspace.shadow_mods)?;
    let seal_before = fs::read(workspace.state.join("shadow-seal.json"))?;
    let state_before = active_files(&workspace.state)?;
    fs::write(mods.join("added.package"), b"second opaque package")?;
    let changed = scan(&mods)?;
    let mut checks = 0;
    let result = build_shadow_with_source_check(&changed, &workspace, &safety, &options, || {
        checks += 1;
        if checks == 2 {
            bail!("source inventory changed before seal publication");
        }
        Ok(())
    });
    assert_eq!(checks, 2);
    assert!(result.is_err());
    assert_eq!(active_files(&workspace.shadow_mods)?, before);
    assert_eq!(
        fs::read(workspace.state.join("shadow-seal.json"))?,
        seal_before
    );
    assert_eq!(active_files(&workspace.state)?, state_before);
    Ok(())
}

#[test]
fn reused_shadow_still_requires_source_check_before_sealing() -> Result<()> {
    let (_temp, _mods, workspace, safety, report) = fixture()?;
    let options = BuildOptions::default();
    build_shadow(&report, &workspace, &safety, &options)?;
    let before = active_files(&workspace.shadow_mods)?;
    let seal_before = fs::read(workspace.state.join("shadow-seal.json"))?;
    let result = build_shadow_with_source_check(&report, &workspace, &safety, &options, || {
        bail!("a new source package appeared")
    });
    assert!(result.is_err());
    assert_eq!(active_files(&workspace.shadow_mods)?, before);
    assert_eq!(
        fs::read(workspace.state.join("shadow-seal.json"))?,
        seal_before
    );
    Ok(())
}

#[test]
fn refused_snapshot_publication_preserves_previous_active_pointer() -> Result<()> {
    let (_temp, mods, workspace, safety, first) = fixture()?;
    compile_resource_snapshot(&first, &workspace, &safety)?;
    let active = workspace.state.join("active-snapshot.json");
    let before = fs::read(&active)?;
    fs::write(mods.join("added.package"), b"second opaque package")?;
    let changed = scan(&mods)?;
    let mut checked = false;
    let result = compile_resource_snapshot_with_source_check(&changed, &workspace, &safety, || {
        checked = true;
        assert_eq!(fs::read(&active)?, before);
        bail!("Resource.cfg changed before active snapshot publication")
    });
    assert!(checked && result.is_err());
    assert_eq!(fs::read(active)?, before);
    Ok(())
}
