use crate::process_wait::{finite_wait_millis, require_signaled};
use anyhow::{bail, Context, Result};
use std::ffi::{c_void, OsStr};
use std::fs;
use std::iter::once;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ts4accel_core::{commit_journal_fence, verify_journal_fence, JournalFence, JournalFenceResult};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::{
    CreateProcessW, CreateRemoteThread, ResumeThread, TerminateProcess, WaitForSingleObject,
    CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, PROCESS_INFORMATION, STARTUPINFOW,
};

const RUNTIME_READY_TIMEOUT: Duration = Duration::from_secs(15);
const FAILED_LAUNCH_CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);

pub fn launch_suspended_and_inject(
    game: &Path,
    runtime_dll: &Path,
    config: &crate::RuntimeConfig,
    game_build_id: &str,
    cache_policy: &str,
    arguments: &[String],
    journal_fence: Option<(PathBuf, JournalFence)>,
) -> Result<()> {
    let crate::RuntimeConfig {
        real_mods,
        shadow_mods,
        snapshot,
        workspace,
    } = config;
    if !game.is_file() {
        bail!("game executable not found: {}", game.display());
    }
    if !runtime_dll.is_file() {
        bail!("runtime DLL not found: {}", runtime_dll.display());
    }

    let session_id = create_session_id(game, workspace);
    clear_runtime_status(workspace, &session_id)?;

    let mut command = quote_windows(game.as_os_str());
    for argument in arguments {
        command.push(' ');
        command.push_str(&quote_windows(OsStr::new(argument)));
    }
    let mut command_wide: Vec<u16> = OsStr::new(&command).encode_wide().chain(once(0)).collect();
    let app_wide: Vec<u16> = game.as_os_str().encode_wide().chain(once(0)).collect();
    let working_dir = game.parent().context("game executable has no parent")?;
    let working_wide: Vec<u16> = working_dir
        .as_os_str()
        .encode_wide()
        .chain(once(0))
        .collect();

    let mut environment: Vec<(String, String)> = std::env::vars().collect();
    environment.retain(|(key, _)| {
        !key.eq_ignore_ascii_case("TS4ACCEL_REAL_MODS")
            && !key.eq_ignore_ascii_case("TS4ACCEL_SHADOW_MODS")
            && !key.eq_ignore_ascii_case("TS4ACCEL_SNAPSHOT")
            && !key.eq_ignore_ascii_case("TS4ACCEL_WORKSPACE")
            && !key.eq_ignore_ascii_case("TS4ACCEL_SESSION_ID")
            && !key.eq_ignore_ascii_case("TS4ACCEL_GAME_BUILD_ID")
            && !key.eq_ignore_ascii_case("TS4ACCEL_CACHE_POLICY")
    });
    environment.push(("TS4ACCEL_REAL_MODS".into(), real_mods.display().to_string()));
    environment.push((
        "TS4ACCEL_SHADOW_MODS".into(),
        shadow_mods.display().to_string(),
    ));
    environment.push(("TS4ACCEL_SNAPSHOT".into(), snapshot.display().to_string()));
    environment.push(("TS4ACCEL_WORKSPACE".into(), workspace.display().to_string()));
    environment.push(("TS4ACCEL_SESSION_ID".into(), session_id.clone()));
    environment.push(("TS4ACCEL_GAME_BUILD_ID".into(), game_build_id.to_string()));
    environment.push(("TS4ACCEL_CACHE_POLICY".into(), cache_policy.to_string()));
    environment.sort_by_cached_key(|entry| entry.0.to_lowercase());

    let mut environment_wide = Vec::<u16>::new();
    for (key, value) in environment {
        environment_wide.extend(OsStr::new(&format!("{key}={value}")).encode_wide());
        environment_wide.push(0);
    }
    environment_wide.push(0);

    unsafe {
        let mut startup: STARTUPINFOW = zeroed();
        startup.cb = size_of::<STARTUPINFOW>() as u32;
        let mut process: PROCESS_INFORMATION = zeroed();
        let created = CreateProcessW(
            app_wide.as_ptr(),
            command_wide.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT,
            environment_wide.as_ptr() as *const c_void,
            working_wide.as_ptr(),
            &startup,
            &mut process,
        );
        if created == 0 {
            bail!("CreateProcessW failed with error {}", GetLastError());
        }

        let launch_result = (|| -> Result<()> {
            let injection_start = Instant::now();
            inject_dll(process.hProcess, runtime_dll, RUNTIME_READY_TIMEOUT)?;
            wait_for_runtime_status(
                workspace,
                &session_id,
                RUNTIME_READY_TIMEOUT.saturating_sub(injection_start.elapsed()),
            )?;
            let clean_journal_fence = if let Some((checkpoint_path, fence)) = journal_fence {
                match verify_journal_fence(fence)? {
                    JournalFenceResult::Clean {
                        fence,
                        records_scanned,
                    } => {
                        println!(
                            "Final suspended-process NTFS fence passed ({} records examined)",
                            records_scanned
                        );
                        Some((checkpoint_path, fence))
                    }
                    JournalFenceResult::Dirty(reason) | JournalFenceResult::Unsupported(reason) => {
                        bail!(
                            "final NTFS fence refused to resume TS4 because source Mods could not be proven unchanged: {reason}"
                        );
                    }
                }
            } else {
                None
            };
            // Resume immediately after the final proof. Advancing the optional
            // checkpoint is intentionally deferred until after ResumeThread so
            // checkpoint I/O cannot widen the proof-to-resume race window.
            if ResumeThread(process.hThread) == u32::MAX {
                bail!("ResumeThread failed with error {}", GetLastError());
            }
            if let Some((checkpoint_path, fence)) = clean_journal_fence {
                if let Err(error) = commit_journal_fence(&checkpoint_path, fence) {
                    eprintln!(
                        "Warning: final NTFS fence was clean, but its optional checkpoint could not be advanced: {error:#}"
                    );
                }
            }
            println!(
                "Launched TS4 Accelerator process PID {} with runtime hooks confirmed",
                process.dwProcessId
            );
            Ok(())
        })();

        let launch_result = match launch_result {
            Err(error) => match terminate_failed_launch(process.hProcess) {
                Ok(()) => Err(error),
                Err(cleanup_error) => Err(error.context(format!(
                    "failed to confirm cleanup of suspended TS4 PID {}: {cleanup_error:#}; inspect and close that process before retrying",
                    process.dwProcessId
                ))),
            },
            success => success,
        };
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
        launch_result
    }
}

unsafe fn terminate_failed_launch(process: HANDLE) -> Result<()> {
    let terminated = TerminateProcess(process, 1);
    let terminate_error = if terminated == 0 {
        Some(GetLastError())
    } else {
        None
    };
    let status = WaitForSingleObject(process, finite_wait_millis(FAILED_LAUNCH_CLEANUP_TIMEOUT));
    let result = require_signaled(status, GetLastError(), "failed-launch process termination");
    if let Some(error) = terminate_error {
        // A process already exited may reject TerminateProcess; its signaled
        // handle is sufficient proof that no suspended child remains.
        result.with_context(|| format!("TerminateProcess failed with error {error}"))
    } else {
        result
    }
}

unsafe fn inject_dll(process: HANDLE, runtime_dll: &Path, timeout: Duration) -> Result<()> {
    let started = Instant::now();
    let dll_wide: Vec<u16> = runtime_dll
        .as_os_str()
        .encode_wide()
        .chain(once(0))
        .collect();
    let bytes = dll_wide.len() * size_of::<u16>();
    let remote = VirtualAllocEx(
        process,
        null_mut(),
        bytes,
        MEM_COMMIT | MEM_RESERVE,
        PAGE_READWRITE,
    );
    if remote.is_null() {
        bail!("VirtualAllocEx failed with error {}", GetLastError());
    }

    let mut remote_thread_may_be_running = false;
    let result = (|| -> Result<()> {
        let mut written = 0usize;
        if WriteProcessMemory(
            process,
            remote,
            dll_wide.as_ptr() as *const c_void,
            bytes,
            &mut written,
        ) == 0
            || written != bytes
        {
            bail!("WriteProcessMemory failed with error {}", GetLastError());
        }

        let kernel_name: Vec<u16> = OsStr::new("kernel32.dll")
            .encode_wide()
            .chain(once(0))
            .collect();
        let kernel = GetModuleHandleW(kernel_name.as_ptr());
        if kernel.is_null() {
            bail!(
                "GetModuleHandleW(kernel32.dll) failed with error {}",
                GetLastError()
            );
        }
        let load_library = GetProcAddress(kernel, c"LoadLibraryW".as_ptr().cast());
        let Some(load_library) = load_library else {
            bail!("GetProcAddress(LoadLibraryW) failed");
        };

        let remote_loader = crate::windows_system_export::resolve_loader_address(
            process,
            load_library as usize,
            timeout.saturating_sub(started.elapsed()),
        )
        .context("cannot safely resolve LoadLibraryW in the suspended child")?;
        let start: unsafe extern "system" fn(*mut c_void) -> u32 =
            std::mem::transmute(remote_loader);
        anyhow::ensure!(
            started.elapsed() < timeout,
            "runtime DLL injection deadline expired before remote thread creation"
        );
        let remote_thread =
            CreateRemoteThread(process, null(), 0, Some(start), remote, 0, null_mut());
        if remote_thread.is_null() {
            bail!("CreateRemoteThread failed with error {}", GetLastError());
        }

        remote_thread_may_be_running = true;
        let status = WaitForSingleObject(
            remote_thread,
            finite_wait_millis(timeout.saturating_sub(started.elapsed())),
        );
        let wait_error = GetLastError();
        if status == 0 {
            remote_thread_may_be_running = false;
        }
        CloseHandle(remote_thread);
        require_signaled(status, wait_error, "remote runtime DLL load")?;
        // GetExitCodeThread is only DWORD-wide, so it cannot prove an x64
        // HMODULE. The session-specific readiness handshake proves activation.
        Ok(())
    })();

    // A timed-out loader may still dereference its argument. Leave allocation
    // reclamation to bounded whole-process cleanup, never free it underneath
    // an in-flight remote thread.
    if !remote_thread_may_be_running && VirtualFreeEx(process, remote, 0, MEM_RELEASE) == 0 {
        let error = GetLastError();
        return match result {
            Ok(()) => Err(anyhow::anyhow!(
                "VirtualFreeEx failed to release DLL path with error {error}"
            )),
            Err(original) => {
                Err(original.context(format!("VirtualFreeEx also failed with error {error}")))
            }
        };
    }
    result
}

fn create_session_id(game: &Path, workspace: &Path) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"ts4accel-session-v1");
    hasher.update(&std::process::id().to_le_bytes());
    hasher.update(
        &SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            .to_le_bytes(),
    );
    hasher.update(game.as_os_str().to_string_lossy().as_bytes());
    hasher.update(workspace.as_os_str().to_string_lossy().as_bytes());
    hasher.finalize().to_hex()[..24].to_string()
}

fn clear_runtime_status(workspace: &Path, session_id: &str) -> Result<()> {
    let state = workspace.join("state");
    fs::create_dir_all(&state)
        .with_context(|| format!("create runtime state directory: {}", state.display()))?;
    for suffix in ["ready", "failed"] {
        let path = state.join(format!("runtime-{session_id}.{suffix}"));
        match fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("clear stale runtime status: {}", path.display()));
            }
        }
    }
    Ok(())
}

fn wait_for_runtime_status(workspace: &Path, session_id: &str, timeout: Duration) -> Result<()> {
    let ready = workspace
        .join("state")
        .join(format!("runtime-{session_id}.ready"));
    let failed = workspace
        .join("state")
        .join(format!("runtime-{session_id}.failed"));
    let start = Instant::now();
    while start.elapsed() < timeout {
        if ready.is_file() {
            return Ok(());
        }
        if failed.is_file() {
            let detail = fs::read_to_string(&failed).unwrap_or_else(|_| "unknown failure".into());
            bail!("accelerator runtime refused to activate: {}", detail.trim());
        }
        thread::sleep(Duration::from_millis(20));
    }
    bail!(
        "accelerator runtime did not confirm hook activation within {} seconds",
        timeout.as_secs()
    )
}

fn quote_windows(value: &OsStr) -> String {
    let text = value.to_string_lossy();
    if !text.contains([' ', '\t', '"']) {
        return text.into_owned();
    }

    let mut output = String::from("\"");
    let mut backslashes = 0usize;
    for ch in text.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                output.push_str(&"\\".repeat(backslashes * 2 + 1));
                output.push('"');
                backslashes = 0;
            }
            _ => {
                output.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
                output.push(ch);
            }
        }
    }
    output.push_str(&"\\".repeat(backslashes * 2));
    output.push('"');
    output
}
