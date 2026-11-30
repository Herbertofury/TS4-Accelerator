use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;

#[derive(Debug, Clone)]
pub struct GameBuildFingerprint {
    pub profile_id: String,
    pub executable_sha256: String,
    pub simulation_sha256: String,
    pub simulation_path: PathBuf,
    pub known_profile: bool,
}

struct KnownProfile {
    id: &'static str,
    executable_sha256: &'static str,
    simulation_sha256: &'static str,
}

const KNOWN_PROFILES: &[KnownProfile] = &[
    KnownProfile {
        id: "ts4-1.125.59.1030-sim-1.200.0.711-standard",
        executable_sha256: "8ed219270317adc91a1c76b7616d96671fe1f6c49c005052b71a55d1e5f0574a",
        simulation_sha256: "cf90cc7a30f1bacadfc2d8382b2ef1d79a34217ec09fff8b577aaffd0c11f92a",
    },
    KnownProfile {
        id: "ts4-1.125.59.1030-sim-1.200.0.711-fpb",
        executable_sha256: "392dd6078ac366a5295f059bfae0d588234b310eded040ddb4753ec41e980d32",
        simulation_sha256: "fbbaa87e5353f2ad82f63e3fdbe80c50c156df7a72289a4bfb43661384f8817b",
    },
    KnownProfile {
        id: "ts4-previous-standard",
        executable_sha256: "7972b4c79311aa705be71d3e8cf7e9032b397bacd918813aced3a298eacb4cd6",
        simulation_sha256: "9b25a90096984234f8be2bd8d1ba226b7ce023455dea0ab82b4668bae2e69820",
    },
    KnownProfile {
        id: "ts4-previous-fpb",
        executable_sha256: "da491f20604f22b1c7718c33df877566fe1cdad8f43c219f6ff33ea175ee96f8",
        simulation_sha256: "0a4afe3b1e5bce0cfe7e6734488046562a19761fdfaac752ff4e6b77ac03cffa",
    },
];

pub fn inspect_game_build(game: &Path) -> Result<GameBuildFingerprint> {
    if !game.is_file() {
        bail!("game executable not found: {}", game.display());
    }
    validate_game_filename(game)?;
    validate_pe64(game)?;

    let executable_sha256 = sha256_file(game)?;
    let fpb = game
        .file_stem()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case("TS4_x64_fpb"))
        .unwrap_or(false);
    let simulation_name = if fpb {
        "Simulation_x64_fpb.dll"
    } else {
        "Simulation_x64.dll"
    };
    let simulation_path = game
        .parent()
        .context("game executable has no parent directory")?
        .join(simulation_name);
    if !simulation_path.is_file() {
        bail!(
            "matching simulation DLL is missing: {}",
            simulation_path.display()
        );
    }
    validate_pe64(&simulation_path)?;
    let simulation_sha256 = sha256_file(&simulation_path)?;

    if let Some(profile) = KNOWN_PROFILES
        .iter()
        .find(|profile| profile.executable_sha256 == executable_sha256)
    {
        if profile.simulation_sha256 != simulation_sha256 {
            bail!(
                "mixed or partially updated Sims 4 Bin detected: executable matches profile {}, but {} has an unexpected SHA-256. Repair or finish updating the game before acceleration.",
                profile.id,
                simulation_path.display()
            );
        }
        return Ok(GameBuildFingerprint {
            profile_id: profile.id.to_string(),
            executable_sha256,
            simulation_sha256,
            simulation_path,
            known_profile: true,
        });
    }

    let profile_id = format!(
        "unknown-{}-{}",
        &executable_sha256[..16],
        &simulation_sha256[..16]
    );
    Ok(GameBuildFingerprint {
        profile_id,
        executable_sha256,
        simulation_sha256,
        simulation_path,
        known_profile: false,
    })
}

fn validate_game_filename(game: &Path) -> Result<()> {
    let name = game
        .file_name()
        .and_then(|value| value.to_str())
        .context("game executable filename is not valid Unicode")?;
    if !name.eq_ignore_ascii_case("TS4_x64.exe") && !name.eq_ignore_ascii_case("TS4_x64_fpb.exe") {
        bail!("unsupported executable name {name}; select TS4_x64.exe or TS4_x64_fpb.exe");
    }
    Ok(())
}

fn validate_pe64(path: &Path) -> Result<()> {
    let mut file = File::open(path).with_context(|| format!("open PE file: {}", path.display()))?;
    let mut dos = [0u8; 64];
    file.read_exact(&mut dos)
        .with_context(|| format!("read DOS header: {}", path.display()))?;
    if &dos[..2] != b"MZ" {
        bail!("{} is not a Windows PE file", path.display());
    }
    let pe_offset = u32::from_le_bytes(dos[0x3c..0x40].try_into().unwrap()) as u64;
    file.seek(SeekFrom::Start(pe_offset))?;
    let mut header = [0u8; 26];
    file.read_exact(&mut header)
        .with_context(|| format!("read PE header: {}", path.display()))?;
    if &header[..4] != b"PE\0\0" {
        bail!("{} has an invalid PE signature", path.display());
    }
    let machine = u16::from_le_bytes(header[4..6].try_into().unwrap());
    if machine != IMAGE_FILE_MACHINE_AMD64 {
        bail!("{} is not an x64 executable or DLL", path.display());
    }
    let optional_magic = u16::from_le_bytes(header[24..26].try_into().unwrap());
    if optional_magic != 0x20b {
        bail!("{} does not use a PE32+ optional header", path.display());
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("hash file: {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .with_context(|| format!("hash file: {}", path.display()))?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn rejects_non_ts4_filename_before_launch() -> Result<()> {
        let temp = tempdir()?;
        let path = temp.path().join("not-the-game.exe");
        fs::write(&path, b"not a pe")?;
        let error = inspect_game_build(&path).unwrap_err().to_string();
        assert!(error.contains("unsupported executable name"));
        Ok(())
    }

    #[test]
    fn current_profiles_are_distinct_and_complete() {
        assert_eq!(KNOWN_PROFILES.len(), 4);
        for profile in KNOWN_PROFILES {
            assert_eq!(profile.executable_sha256.len(), 64);
            assert_eq!(profile.simulation_sha256.len(), 64);
        }
    }
}
