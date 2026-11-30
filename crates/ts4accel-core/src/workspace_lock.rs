use crate::{SafetyPolicy, Workspace};
use anyhow::{bail, Context, Result};
use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// Holds the exclusive preparation lock for as long as a scan/build/launch
/// transaction is active. OS byte-range locks are released automatically if
/// the accelerator process crashes.
pub struct WorkspaceLock {
    file: File,
}

impl WorkspaceLock {
    pub fn acquire(workspace: &Workspace, safety: &SafetyPolicy) -> Result<Self> {
        let path = workspace.state.join("prepare.lock");
        safety.assert_write_target(&path)?;
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .with_context(|| format!("open workspace preparation lock: {}", path.display()))?;
        file.try_lock_exclusive().map_err(|error| {
            anyhow::anyhow!(
                "another TS4 Accelerator preparation is already using this workspace ({}): {error}",
                path.display()
            )
        })?;

        assert_private_mutable_lock(&file)?;
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        let started_ns = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        writeln!(file, "pid={}", std::process::id())?;
        writeln!(file, "started_ns={started_ns}")?;
        file.sync_all()?;
        Ok(Self { file })
    }

    /// Refuse to mutate or rebuild the shadow while a launched game process is
    /// still holding the runtime lease.
    pub fn assert_no_live_game(workspace: &Workspace, safety: &SafetyPolicy) -> Result<()> {
        let path = workspace.state.join("game-running.lock");
        safety.assert_write_target(&path)?;
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .with_context(|| format!("open game runtime lease: {}", path.display()))?;
        if file.try_lock_exclusive().is_err() {
            bail!(
                "The Sims 4 is still running through this accelerator workspace. Close the game before scanning, rebuilding, or launching again."
            );
        }
        FileExt::unlock(&file)?;
        Ok(())
    }
}

/// Validate the opened object, not a second path lookup, before mutating lock
/// metadata. Existing hardlinks can alias protected originals despite a safe
/// workspace path. This check does not sandbox hostile concurrent filesystem
/// changes; the workspace must remain under the operator's control.
fn assert_private_mutable_lock(file: &File) -> Result<()> {
    let metadata = file.metadata().context("inspect opened preparation lock")?;
    anyhow::ensure!(
        metadata.is_file(),
        "SAFETY BLOCK: preparation lock is not a regular file"
    );
    anyhow::ensure!(
        opened_link_count(file, &metadata)? == 1,
        "SAFETY BLOCK: preparation lock has multiple or unknown hardlinks"
    );
    Ok(())
}

#[cfg(unix)]
fn opened_link_count(_file: &File, metadata: &std::fs::Metadata) -> Result<u64> {
    use std::os::unix::fs::MetadataExt;
    Ok(metadata.nlink())
}

#[cfg(windows)]
fn opened_link_count(file: &File, _metadata: &std::fs::Metadata) -> Result<u64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) } == 0 {
        return Err(std::io::Error::last_os_error()).context("inspect preparation lock hardlinks");
    }
    Ok(u64::from(info.nNumberOfLinks))
}

#[cfg(not(any(unix, windows)))]
fn opened_link_count(_file: &File, _metadata: &std::fs::Metadata) -> Result<u64> {
    anyhow::bail!("SAFETY BLOCK: lock hardlink inspection is unsupported on this platform")
}

impl Drop for WorkspaceLock {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn preparation_lock_rejects_hardlinked_protected_bytes() -> Result<()> {
        let temp = tempdir()?;
        let protected = temp.path().join("Mods");
        std::fs::create_dir(&protected)?;
        let source = protected.join("original.package");
        let original = b"original mod bytes must remain unchanged";
        std::fs::write(&source, original)?;
        let workspace = Workspace::new(temp.path().join("workspace"));
        let safety = SafetyPolicy::new(&workspace.root, vec![protected])?;
        workspace.create(&safety)?;
        std::fs::hard_link(&source, workspace.state.join("prepare.lock"))?;
        let result = WorkspaceLock::acquire(&workspace, &safety);
        assert_eq!(std::fs::read(&source)?, original);
        assert!(result.is_err(), "aliased mutable lock must be rejected");
        Ok(())
    }

    #[test]
    fn preparation_lock_is_exclusive_and_recovers_on_drop() -> Result<()> {
        let temp = tempdir()?;
        let workspace = Workspace::new(temp.path().join("workspace"));
        let safety = SafetyPolicy::new(&workspace.root, Vec::new())?;
        workspace.create(&safety)?;
        let first = WorkspaceLock::acquire(&workspace, &safety)?;
        assert!(WorkspaceLock::acquire(&workspace, &safety).is_err());
        drop(first);
        let _second = WorkspaceLock::acquire(&workspace, &safety)?;
        Ok(())
    }
}
