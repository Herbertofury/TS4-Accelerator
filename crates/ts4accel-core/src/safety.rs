use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyPolicy {
    workspace: PathBuf,
    protected_roots: Vec<PathBuf>,
}

impl SafetyPolicy {
    pub fn new(
        workspace: impl AsRef<Path>,
        protected_roots: impl IntoIterator<Item = PathBuf>,
    ) -> Result<Self> {
        let workspace = resolve_existing_prefix(workspace.as_ref())?;
        let protected_roots = protected_roots
            .into_iter()
            .map(|path| resolve_existing_prefix(&path))
            .collect::<Result<Vec<_>>>()?;
        for protected in &protected_roots {
            if is_within(&workspace, protected) || is_within(protected, &workspace) {
                bail!(
                    "SAFETY BLOCK: accelerator workspace intersects protected Sims 4 data: {}",
                    workspace.display()
                );
            }
        }
        Ok(Self {
            workspace,
            protected_roots,
        })
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    pub fn assert_write_target(&self, target: impl AsRef<Path>) -> Result<PathBuf> {
        let target = resolve_existing_prefix(target.as_ref())?;
        if !is_within(&target, &self.workspace) {
            bail!(
                "SAFETY BLOCK: write target is outside accelerator workspace: {}",
                target.display()
            );
        }
        for protected in &self.protected_roots {
            if is_within(&target, protected) || is_within(protected, &target) {
                bail!(
                    "SAFETY BLOCK: write target intersects protected Sims 4 data: {}",
                    target.display()
                );
            }
        }
        self.reject_symlink_escape(&target)?;
        Ok(target)
    }

    pub fn assert_read_source(&self, source: impl AsRef<Path>) -> Result<PathBuf> {
        let source = resolve_existing_prefix(source.as_ref())?;
        if !source.exists() {
            bail!("read source does not exist: {}", source.display());
        }
        Ok(source)
    }

    fn reject_symlink_escape(&self, target: &Path) -> Result<()> {
        let mut current = PathBuf::new();
        for component in target.components() {
            current.push(component.as_os_str());
            // A Windows prefix such as `\\?\C:` is incomplete until the
            // following RootDir. Never query it as a filesystem destination.
            if matches!(component, Component::Prefix(_)) {
                continue;
            }
            let meta = match fs::symlink_metadata(&current) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("inspect path safety: {}", current.display()));
                }
            };
            if is_link_or_reparse_point(&meta) {
                let resolved = fs::canonicalize(&current)?;
                if !is_within(&resolved, &self.workspace) {
                    bail!(
                        "SAFETY BLOCK: workspace symlink escapes workspace: {} -> {}",
                        current.display(),
                        resolved.display()
                    );
                }
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
fn is_link_or_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0000_0400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link_or_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

/// Resolve filesystem aliases before comparing roots, even when the intended
/// workspace does not exist yet. Windows canonicalize uses the final handle
/// path, reconciling DOS/verbatim prefixes, short names and reparse aliases.
/// Only nonexistent normal children may be appended to that verified prefix.
fn resolve_existing_prefix(path: &Path) -> Result<PathBuf> {
    // GetFullPathNameW can normalize ordinary Win32 spellings before we see
    // the missing tail. Reject ambiguous names on the original input first.
    #[cfg(windows)]
    for component in path.components() {
        if let Component::Normal(component) = component {
            validate_windows_component(component)?;
        }
    }
    let mut ancestor = std::path::absolute(path)
        .with_context(|| format!("resolve absolute safety path: {}", path.display()))?;
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(&ancestor) {
            Ok(_) => {
                // A dangling link is an error here, not an absent directory.
                let mut resolved = fs::canonicalize(&ancestor).with_context(|| {
                    format!("resolve physical safety path: {}", ancestor.display())
                })?;
                if !missing.is_empty() && !fs::metadata(&resolved)?.is_dir() {
                    bail!("SAFETY BLOCK: missing path is below a non-directory");
                }
                for component in missing.iter().rev() {
                    resolved.push(component);
                }
                return Ok(resolved);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // Do not erase '..' across an uncreated component. Creating
                // that route could modify an intermediate directory outside
                // the eventual resolved destination.
                let Some(Component::Normal(component)) = ancestor.components().next_back() else {
                    bail!(
                        "SAFETY BLOCK: cannot resolve missing path component: {}",
                        ancestor.display()
                    );
                };
                missing.push(component.to_os_string());
                if !ancestor.pop() {
                    bail!("SAFETY BLOCK: safety path has no existing filesystem ancestor");
                }
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("inspect safety path: {}", ancestor.display()));
            }
        }
    }
}

#[cfg(windows)]
fn validate_windows_component(component: &std::ffi::OsStr) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let units: Vec<u16> = component.encode_wide().collect();
    let invalid = units.is_empty()
        || matches!(units.last(), Some(0x20 | 0x2e))
        || units.iter().any(|unit| {
            *unit < 32
                || [b'<', b'>', b':', b'"', b'|', b'?', b'*', b'/']
                    .iter()
                    .any(|invalid| *unit == u16::from(*invalid))
        });
    // Do not accept names whose ordinary Win32 interpretation differs from
    // their verbatim spelling, including device names and stream aliases.
    let stem: Vec<u16> = units
        .iter()
        .copied()
        .take_while(|unit| *unit != u16::from(b'.'))
        .map(|unit| {
            if (65..=90).contains(&unit) {
                unit + 32
            } else {
                unit
            }
        })
        .collect();
    let reserved = ["con", "prn", "aux", "nul"]
        .iter()
        .any(|name| stem == name.encode_utf16().collect::<Vec<_>>())
        || (stem.len() == 4
            && (stem[..3] == [99, 111, 109] || stem[..3] == [108, 112, 116])
            && ((49..=57).contains(&stem[3]) || [0xb9, 0xb2, 0xb3].contains(&stem[3])));
    if invalid || reserved {
        bail!(
            "SAFETY BLOCK: ambiguous Windows path component: {}",
            component.to_string_lossy()
        );
    }
    Ok(())
}

fn is_within(path: &Path, root: &Path) -> bool {
    if cfg!(windows) {
        let path = path.to_string_lossy().replace('/', "\\").to_lowercase();
        let root = root
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        path == root || path.starts_with(&(root + "\\"))
    } else {
        path == root || path.starts_with(root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn blocks_writes_outside_workspace() -> Result<()> {
        let temp = tempdir()?;
        let workspace = temp.path().join("workspace");
        let protected = temp.path().join("Mods");
        fs::create_dir_all(&workspace)?;
        fs::create_dir_all(&protected)?;
        let policy = SafetyPolicy::new(&workspace, vec![protected.clone()])?;
        assert!(policy
            .assert_write_target(workspace.join("cache/a.bin"))
            .is_ok());
        assert!(policy
            .assert_write_target(protected.join("bad.package"))
            .is_err());
        assert!(policy
            .assert_write_target(temp.path().join("other/bad.bin"))
            .is_err());
        Ok(())
    }

    #[test]
    fn blocks_workspace_that_contains_protected_data() -> Result<()> {
        let temp = tempdir()?;
        let protected = temp.path().join("The Sims 4");
        fs::create_dir_all(&protected)?;
        assert!(SafetyPolicy::new(temp.path(), vec![protected]).is_err());
        Ok(())
    }

    #[test]
    fn allows_absent_workspace_without_creating_it_during_validation() -> Result<()> {
        let temp = tempdir()?;
        let workspace = temp.path().join("new").join("workspace");
        let protected = temp.path().join("UserData");
        fs::create_dir(&protected)?;
        let policy = SafetyPolicy::new(&workspace, vec![fs::canonicalize(protected)?])?;
        assert!(!workspace.exists());
        crate::Workspace::new(&workspace).create(&policy)?;
        let destination = policy.assert_write_target(workspace.join("cache/new.bin"))?;
        assert_eq!(
            destination,
            fs::canonicalize(&workspace)?.join("cache/new.bin")
        );
        Ok(())
    }

    #[test]
    fn refuses_non_directory_existing_prefix() -> Result<()> {
        let temp = tempdir()?;
        let file = temp.path().join("file");
        fs::write(&file, b"preserve")?;
        assert!(SafetyPolicy::new(file.join("workspace"), Vec::new()).is_err());
        assert_eq!(fs::read(file)?, b"preserve");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn blocks_raw_workspace_inside_canonical_game_installation() -> Result<()> {
        let temp = tempdir()?;
        let canonical = fs::canonicalize(temp.path())?;
        let value = canonical.to_string_lossy();
        let ordinary = if let Some(unc) = value.strip_prefix(r"\\?\UNC\") {
            PathBuf::from(format!(r"\\{unc}"))
        } else {
            PathBuf::from(
                value
                    .strip_prefix(r"\\?\")
                    .context("expected Windows canonical prefix")?,
            )
        };
        let workspace = ordinary.join("Workspace");
        // This is the original failing native-launcher layout: the inferred
        // installation root contains the prospective workspace.
        fs::create_dir_all(ordinary.join("Game/Bin"))?;
        assert!(SafetyPolicy::new(&workspace, vec![canonical]).is_err());
        assert!(!workspace.exists());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn blocks_windows_short_path_form_of_protected_root() -> Result<()> {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;
        let temp = tempdir()?;
        let long = temp.path().join("Long protected installation name");
        fs::create_dir(&long)?;
        let input: Vec<u16> = long.as_os_str().encode_wide().chain(Some(0)).collect();
        let required = unsafe { GetShortPathNameW(input.as_ptr(), std::ptr::null_mut(), 0) };
        anyhow::ensure!(
            required > 0,
            "GetShortPathNameW: {}",
            std::io::Error::last_os_error()
        );
        let mut buffer = vec![0u16; required as usize];
        let written = unsafe { GetShortPathNameW(input.as_ptr(), buffer.as_mut_ptr(), required) };
        anyhow::ensure!(
            written > 0 && written < required,
            "GetShortPathNameW length changed"
        );
        buffer.truncate(written as usize);
        let alias = PathBuf::from(std::ffi::OsString::from_wide(&buffer));
        // Windows can return unchanged components when 8.3 generation is
        // disabled. The returned form must still share the canonical identity.
        assert!(SafetyPolicy::new(alias.join("Workspace"), vec![fs::canonicalize(long)?]).is_err());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn refuses_ambiguous_uncreated_windows_children() -> Result<()> {
        let temp = tempdir()?;
        let policy = SafetyPolicy::new(temp.path(), Vec::new())?;
        for name in [
            "cache.",
            "cache ",
            "cache:stream",
            "NUL.package",
            "COM1",
            "lpt\u{b2}",
        ] {
            assert!(
                policy.assert_write_target(temp.path().join(name)).is_err(),
                "{name}"
            );
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn blocks_workspace_alias_to_protected_data_and_dangling_aliases() -> Result<()> {
        use std::os::unix::fs::symlink;
        let temp = tempdir()?;
        let protected = temp.path().join("UserData");
        fs::create_dir(&protected)?;
        let alias = temp.path().join("alias");
        symlink(&protected, &alias)?;
        assert!(SafetyPolicy::new(alias.join("new-workspace"), vec![protected]).is_err());
        let dangling = temp.path().join("dangling");
        symlink(temp.path().join("absent"), &dangling)?;
        assert!(SafetyPolicy::new(&dangling, Vec::new()).is_err());
        assert!(!temp.path().join("absent").exists());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn rechecks_current_alias_destination_before_each_write() -> Result<()> {
        use std::os::unix::fs::symlink;
        let temp = tempdir()?;
        let workspace = temp.path().join("workspace");
        let protected = temp.path().join("UserData");
        fs::create_dir(&workspace)?;
        fs::create_dir(&protected)?;
        let alias = temp.path().join("alias");
        symlink(&workspace, &alias)?;
        let policy = SafetyPolicy::new(&alias, vec![protected.clone()])?;
        assert!(policy
            .assert_write_target(alias.join("cache/file.bin"))
            .is_ok());
        fs::remove_file(&alias)?;
        symlink(&protected, &alias)?;
        assert!(policy
            .assert_write_target(alias.join("cache/file.bin"))
            .is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn blocks_workspace_symlink_escape() -> Result<()> {
        use std::os::unix::fs::symlink;

        let temp = tempdir()?;
        let workspace = temp.path().join("workspace");
        let outside = temp.path().join("outside");
        fs::create_dir_all(&workspace)?;
        fs::create_dir_all(&outside)?;
        symlink(&outside, workspace.join("escape"))?;
        let policy = SafetyPolicy::new(&workspace, Vec::<PathBuf>::new())?;
        assert!(policy
            .assert_write_target(workspace.join("escape").join("bad.bin"))
            .is_err());
        Ok(())
    }
}
