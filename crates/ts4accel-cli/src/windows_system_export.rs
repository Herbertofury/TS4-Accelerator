//! Resolve the system loader from mapped image regions, not a loader-list or
//! same-address assumption. This remains gated on native Windows acceptance.
use crate::remote_module::{
    next_region, parse_image_header, require_span, resolve_export, ImageIdentity,
};
use anyhow::{ensure, Context, Result};
use std::{
    collections::HashSet,
    ffi::c_void,
    mem::{size_of, zeroed},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{GetLastError, HANDLE},
    System::{
        Diagnostics::Debug::ReadProcessMemory,
        Memory::{
            VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_IMAGE, PAGE_EXECUTE,
            PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD,
            PAGE_NOACCESS,
        },
        ProcessStatus::GetMappedFileNameW,
        SystemInformation::{GetNativeSystemInfo, SYSTEM_INFO},
        Threading::{GetCurrentProcess, IsWow64Process2},
    },
};

unsafe fn native_x64(process: HANDLE) -> Result<()> {
    let mut process_machine = 0;
    let mut native_machine = 0;
    ensure!(
        IsWow64Process2(process, &mut process_machine, &mut native_machine) != 0,
        "cannot verify process architecture: Win32 error {}",
        GetLastError()
    );
    ensure!(process_machine == 0 && native_machine == 0x8664,
        "loader resolution requires native x64 processes; emulated/cross-architecture injection is disabled");
    Ok(())
}

unsafe fn query(process: HANDLE, address: usize) -> Result<MEMORY_BASIC_INFORMATION> {
    let mut region: MEMORY_BASIC_INFORMATION = zeroed();
    ensure!(
        VirtualQueryEx(
            process,
            address as *const c_void,
            &mut region,
            size_of::<MEMORY_BASIC_INFORMATION>()
        ) == size_of::<MEMORY_BASIC_INFORMATION>(),
        "cannot query process image region at {address:#x}: Win32 error {}",
        GetLastError()
    );
    Ok(region)
}

unsafe fn mapped_name(process: HANDLE, address: usize) -> Result<String> {
    let mut path = vec![0u16; 32768];
    let count = GetMappedFileNameW(
        process,
        address as *const c_void,
        path.as_mut_ptr(),
        path.len() as u32,
    ) as usize;
    ensure!(
        count != 0 && count < path.len(),
        "mapped image path is unavailable or truncated: Win32 error {}",
        GetLastError()
    );
    String::from_utf16(&path[..count]).context("mapped image path has invalid UTF-16")
}

unsafe fn read_exact(process: HANDLE, address: usize, bytes: &mut [u8]) -> Result<()> {
    let mut read = 0;
    ensure!(
        ReadProcessMemory(
            process,
            address as *const c_void,
            bytes.as_mut_ptr().cast(),
            bytes.len(),
            &mut read
        ) != 0
            && read == bytes.len(),
        "cannot verify mapped image bytes at {address:#x}: Win32 error {}",
        GetLastError()
    );
    Ok(())
}

unsafe fn identity(process: HANDLE, base: usize, path: String) -> Result<ImageIdentity> {
    // System image headers must fit this bounded readable header page. Larger
    // or malformed headers decline injection rather than guessing a layout.
    let mut header = [0u8; 4096];
    read_exact(process, base, &mut header)?;
    let (machine, timestamp, image_size) = parse_image_header(&header)?;
    ensure!(
        image_size >= header.len() as u32,
        "mapped system image size is invalid"
    );
    Ok(ImageIdentity {
        canonical_path: path,
        base: base as u64,
        size: image_size.into(),
        machine,
        timestamp,
    })
}

fn executable(region: &MEMORY_BASIC_INFORMATION) -> bool {
    region.State == MEM_COMMIT
        && region.Type == MEM_IMAGE
        && region.Protect & (PAGE_GUARD | PAGE_NOACCESS) == 0
        && region.Protect
            & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
            != 0
}

pub enum LoaderResolution {
    Verified(usize),
    // Only a complete, successful native-x64 image scan can return this state.
    // Identity, memory-query, executable-span and timeout errors remain errors.
    MissingImage,
}

pub unsafe fn resolve_loader_address(
    process: HANDLE,
    local_address: usize,
    timeout: Duration,
) -> Result<LoaderResolution> {
    let started = Instant::now();
    let current = GetCurrentProcess();
    native_x64(current)?;
    native_x64(process)?;
    let local_region = query(current, local_address)?;
    ensure!(
        executable(&local_region) && !local_region.AllocationBase.is_null(),
        "local LoadLibraryW is not in an executable system image"
    );
    let local_base = local_region.AllocationBase as usize;
    let local_path = mapped_name(current, local_base)?;
    let filename = local_path.rsplit('\\').next().unwrap_or_default();
    ensure!(
        filename.eq_ignore_ascii_case("kernel32.dll")
            || filename.eq_ignore_ascii_case("kernelbase.dll"),
        "LoadLibraryW resolves outside supported system loader images"
    );
    let local = identity(current, local_base, local_path)?;
    let mut information: SYSTEM_INFO = zeroed();
    GetNativeSystemInfo(&mut information);
    let mut cursor = information.lpMinimumApplicationAddress as usize;
    let maximum = information.lpMaximumApplicationAddress as usize;
    ensure!(
        cursor < maximum,
        "system application address bounds are invalid"
    );
    let mut seen_images = HashSet::new();
    let mut matching = None;
    while cursor <= maximum {
        ensure!(
            started.elapsed() < timeout,
            "remote system-image verification exceeded launch timeout"
        );
        let region = query(process, cursor)?;
        let next = usize::try_from(next_region(
            cursor as u64,
            region.BaseAddress as u64,
            region.RegionSize as u64,
        )?)?;
        if region.State == MEM_COMMIT
            && region.Type == MEM_IMAGE
            && !region.AllocationBase.is_null()
            && seen_images.insert(region.AllocationBase as usize)
        {
            let base = region.AllocationBase as usize;
            let path = mapped_name(process, base)?;
            if path.eq_ignore_ascii_case(&local.canonical_path) {
                ensure!(
                    matching.is_none(),
                    "multiple mapped images match the system loader; injection declined"
                );
                matching = Some(identity(process, base, path)?);
            }
        }
        cursor = next;
    }
    ensure!(
        started.elapsed() < timeout,
        "remote system-image verification exceeded launch timeout"
    );
    let Some(remote) = matching else {
        return Ok(LoaderResolution::MissingImage);
    };
    let address = usize::try_from(resolve_export(&local, &remote, local_address as u64)?)?;
    let remote_region = query(process, address)?;
    ensure!(
        executable(&remote_region) && remote_region.AllocationBase as u64 == remote.base,
        "resolved remote loader address is not executable within the verified image"
    );
    // A hotpatch/redirect or differing mapped image must fail closed. No local
    // address is ever reused as a remote pointer merely because it looks valid.
    let mut local_code = [0u8; 16];
    let mut remote_code = [0u8; 16];
    require_span(local.base, local.size, local_address as u64, 16)?;
    require_span(remote.base, remote.size, address as u64, 16)?;
    require_span(
        local_region.BaseAddress as u64,
        local_region.RegionSize as u64,
        local_address as u64,
        16,
    )?;
    require_span(
        remote_region.BaseAddress as u64,
        remote_region.RegionSize as u64,
        address as u64,
        16,
    )?;
    read_exact(current, local_address, &mut local_code)?;
    read_exact(process, address, &mut remote_code)?;
    ensure!(
        local_code == remote_code,
        "local/remote system loader entry bytes differ; injection declined"
    );
    ensure!(
        started.elapsed() < timeout,
        "remote system-image verification exceeded launch timeout"
    );
    Ok(LoaderResolution::Verified(address))
}
