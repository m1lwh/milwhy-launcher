use directories::ProjectDirs;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const MANIFEST_URL: &str =
    "https://github.com/m1lwh/milwhy-launcher/releases/latest/download/latest.json";
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
struct UpdateManifest {
    version: String,
    assets: std::collections::HashMap<String, UpdateAsset>,
}

#[derive(Deserialize)]
struct UpdateAsset {
    name: String,
    sha256: String,
}

fn platform_key_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("linux", "x86_64") => Some("linux-x86_64"),
        ("windows", "x86_64") => Some("windows-x86_64"),
        ("macos", "x86_64" | "aarch64") => Some("macos-universal"),
        _ => None,
    }
}

fn platform_key() -> Option<&'static str> {
    platform_key_for(std::env::consts::OS, std::env::consts::ARCH)
}

fn expected_asset_name(platform: &str) -> Option<&'static str> {
    match platform {
        "linux-x86_64" => Some("milwhy-launcher-linux-x86_64"),
        "windows-x86_64" => Some("milwhy-launcher-windows-x86_64.exe"),
        "macos-universal" => Some("milwhy-launcher-macos-universal"),
        _ => None,
    }
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn update_dir() -> Option<PathBuf> {
    ProjectDirs::from("dev", "Milwhy", "Launcher").map(|dirs| dirs.data_local_dir().join("updates"))
}

fn executable_name(version: &Version) -> String {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    format!("milwhy-launcher-{version}{suffix}")
}

fn read_manifest(agent: &ureq::Agent) -> Result<UpdateManifest, String> {
    let response = agent
        .get(MANIFEST_URL)
        .set("User-Agent", "MilwhyLauncher-Updater")
        .call()
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_MANIFEST_BYTES {
        return Err("Файл обновления слишком большой".to_string());
    }
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

fn download_asset(
    agent: &ureq::Agent,
    name: &str,
    expected_sha256: &str,
) -> Result<Vec<u8>, String> {
    let url = format!("https://github.com/m1lwh/milwhy-launcher/releases/latest/download/{name}");
    let response = agent
        .get(&url)
        .set("User-Agent", "MilwhyLauncher-Updater")
        .call()
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_ASSET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_ASSET_BYTES {
        return Err("Исполняемый файл обновления слишком большой".to_string());
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if !digest.eq_ignore_ascii_case(expected_sha256) {
        return Err("Проверка контрольной суммы обновления не прошла".to_string());
    }
    Ok(bytes)
}

fn cached_update(dir: &Path, version: &Version, sha256: &str) -> Option<PathBuf> {
    let path = dir.join(executable_name(version));
    let bytes = fs::read(&path).ok()?;
    let digest = format!("{:x}", Sha256::digest(bytes));
    digest.eq_ignore_ascii_case(sha256).then_some(path)
}

fn install_update(dir: &Path, version: &Version, bytes: &[u8]) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let path = dir.join(executable_name(version));
    let temporary = dir.join(format!("{}.download", executable_name(version)));
    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;
    }
    if path.exists() {
        fs::remove_file(&path).map_err(|error| error.to_string())?;
    }
    fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
    Ok(path)
}

fn launch(path: &Path) -> Result<bool, String> {
    let current = std::env::current_exe().map_err(|error| error.to_string())?;
    let current = current.canonicalize().unwrap_or(current);
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if current == target {
        return Ok(false);
    }
    let mut command = Command::new(path);
    if let Some(args) = std::env::args_os().skip(1).next() {
        command.arg(args);
        command.args(std::env::args_os().skip(2));
    }
    command.spawn().map_err(|error| error.to_string())?;
    Ok(true)
}

pub fn try_update_and_launch() -> Result<bool, String> {
    let Some(platform) = platform_key() else {
        return Ok(false);
    };
    let Some(dir) = update_dir() else {
        return Ok(false);
    };
    let current_version =
        Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(20))
        .build();
    let manifest = match read_manifest(&agent) {
        Ok(value) => value,
        Err(_) => return Ok(false),
    };
    let latest_version = match Version::parse(&manifest.version) {
        Ok(value) => value,
        Err(_) => return Ok(false),
    };
    if latest_version <= current_version {
        return Ok(false);
    }
    let Some(asset) = manifest.assets.get(platform) else {
        return Ok(false);
    };
    if Some(asset.name.as_str()) != expected_asset_name(platform) || !valid_sha256(&asset.sha256) {
        return Ok(false);
    }
    let cached = cached_update(&dir, &latest_version, &asset.sha256);
    let path = if let Some(path) = cached {
        path
    } else {
        let bytes = download_asset(&agent, &asset.name, &asset.sha256)?;
        install_update(&dir, &latest_version, &bytes)?
    };
    // Back up worlds and configs before switching to the updated launcher when enabled.
    let cfg = crate::core::storage::load_config();
    if cfg.backup_before_updates {
        let profiles = crate::core::storage::load_profiles();
        let pairs: Vec<(String, String)> = profiles
            .profiles
            .iter()
            .map(|(id, p)| (id.clone(), p.custom_game_dir.clone().unwrap_or_default()))
            .collect();
        crate::core::backups::backup_all_for_update(&cfg, &pairs);
    }
    launch(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_assets_are_supported() {
        assert_eq!(platform_key_for("linux", "x86_64"), Some("linux-x86_64"));
        assert_eq!(
            platform_key_for("windows", "x86_64"),
            Some("windows-x86_64")
        );
        assert_eq!(
            platform_key_for("macos", "aarch64"),
            Some("macos-universal")
        );
        assert_eq!(platform_key_for("linux", "aarch64"), None);
    }

    #[test]
    fn manifest_asset_names_and_hashes_are_restricted() {
        assert_eq!(
            expected_asset_name("windows-x86_64"),
            Some("milwhy-launcher-windows-x86_64.exe")
        );
        assert_eq!(expected_asset_name("../launcher"), None);
        assert!(valid_sha256(&"a".repeat(64)));
        assert!(!valid_sha256(&"g".repeat(64)));
        assert!(!valid_sha256("short"));
    }

    #[test]
    fn executable_names_are_versioned() {
        let version = Version::parse("0.1.4").unwrap();
        assert_eq!(
            format!("milwhy-launcher-{version}"),
            "milwhy-launcher-0.1.4"
        );
    }
}
