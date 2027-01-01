use crate::models::account::AccountsStore;
use crate::models::config::LauncherConfig;
use crate::models::profile::ProfilesStore;
use crate::models::version::VersionManifest;
use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub fn config_dir() -> PathBuf {
    directories::ProjectDirs::from("dev", "milwhy", "milwhy-launcher")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".milwhy-launcher"))
}

pub fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("dev", "milwhy", "milwhy-launcher")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".milwhy-launcher/data"))
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn accounts_path() -> PathBuf {
    config_dir().join("accounts.json")
}

pub fn manifest_cache_path() -> PathBuf {
    data_dir().join("version_manifest_v2.json")
}

pub fn authlib_injector_path() -> PathBuf {
    data_dir().join("authlib-injector.jar")
}

pub fn skins_cache_dir() -> PathBuf {
    data_dir().join("skins")
}

pub fn profiles_path() -> PathBuf {
    config_dir().join("profiles.json")
}

pub fn mod_icons_cache_dir() -> PathBuf {
    data_dir().join("mod_icons")
}

pub fn avatars_cache_dir() -> PathBuf {
    data_dir().join("avatars")
}

pub fn build_icons_cache_dir() -> PathBuf {
    data_dir().join("build_icons")
}

pub fn import_build_icon(
    build_id: &str,
    src: &Path,
) -> Result<(String, usize, usize, Vec<u8>), String> {
    let bytes = fs::read(src).map_err(|e| format!("Не удалось прочитать иконку: {}", e))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Неподдерживаемый формат изображения: {}", e))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let side = w.min(h);
    let x0 = (w - side) / 2;
    let y0 = (h - side) / 2;
    let cropped = image::imageops::crop_imm(&img, x0, y0, side, side).to_image();
    let resized = image::imageops::resize(&cropped, 96, 96, image::imageops::FilterType::Triangle);

    let dir = build_icons_cache_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe_id: String = build_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let dest = dir.join(format!("{}.png", safe_id));
    resized.save(&dest).map_err(|e| e.to_string())?;
    Ok((
        dest.to_string_lossy().to_string(),
        96,
        96,
        resized.into_raw(),
    ))
}

pub fn pick_image_file() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Выберите фото профиля",
                "--file-filter=Изображения | *.png *.jpg *.jpeg *.PNG *.JPG *.JPEG",
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

pub fn pick_archive_file() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Выберите архив сборки",
                "--file-filter=Сборки Minecraft | *.mrpack *.zip *.MRPACK *.ZIP",
                "--file-filter=Все файлы | *",
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

pub fn pick_texture_file(kind: &str) -> Option<PathBuf> {
    let (title, filter) = match kind {
        "skin" => ("Выберите скин", "PNG | *.png *.PNG"),
        "cape" => ("Выберите плащ (PNG 64x32)", "PNG | *.png *.PNG"),
        _ => ("Выберите GIF-плащ", "GIF | *.gif *.GIF"),
    };
    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("zenity")
            .args([
                "--file-selection",
                &format!("--title={title}"),
                &format!("--file-filter={filter}"),
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    let _ = (title, filter);
    None
}

pub fn import_custom_avatar(
    account_id: &str,
    src: &Path,
) -> Result<(String, usize, usize, Vec<u8>), String> {
    let bytes = fs::read(src).map_err(|e| format!("Не удалось прочитать фото: {}", e))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("Неподдерживаемый формат фото: {}", e))?
        .to_rgba8();
    let (w, h) = img.dimensions();
    let side = w.min(h);
    let x0 = (w - side) / 2;
    let y0 = (h - side) / 2;
    let cropped = image::imageops::crop_imm(&img, x0, y0, side, side).to_image();
    let resized = image::imageops::resize(&cropped, 96, 96, image::imageops::FilterType::Triangle);

    let dir = avatars_cache_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let safe_id: String = account_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let dest = dir.join(format!("{}.png", safe_id));
    resized.save(&dest).map_err(|e| e.to_string())?;
    Ok((
        dest.to_string_lossy().to_string(),
        96,
        96,
        resized.into_raw(),
    ))
}

pub fn load_avatar_rgba(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let bytes = fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w as usize, h as usize, img.into_raw()))
}

pub fn load_profiles() -> ProfilesStore {
    load_json(&profiles_path()).unwrap_or_default()
}

pub fn save_profiles(store: &ProfilesStore) {
    let _ = save_json_atomic(&profiles_path(), store);
}

pub fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn save_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let tmp = path.with_extension("tmp");
    let data = serde_json::to_vec_pretty(value).map_err(|e| format!("serialize: {}", e))?;
    fs::write(&tmp, data).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {}", path.display(), e))?;
    Ok(())
}

pub fn load_config() -> LauncherConfig {
    load_json(&config_path()).unwrap_or_default()
}

pub fn save_config(cfg: &LauncherConfig) {
    let _ = save_json_atomic(&config_path(), cfg);
}

pub fn load_accounts() -> AccountsStore {
    load_json(&accounts_path()).unwrap_or_default()
}

pub fn save_accounts(store: &AccountsStore) {
    let _ = save_json_atomic(&accounts_path(), store);
}

pub fn load_cached_manifest() -> Option<VersionManifest> {
    load_json(&manifest_cache_path())
}

pub fn save_cached_manifest(manifest: &VersionManifest) {
    let _ = save_json_atomic(&manifest_cache_path(), manifest);
}

pub fn total_system_ram_mb() -> u32 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    if let Some(kb_str) = rest.split_whitespace().next() {
                        if let Ok(kb) = kb_str.parse::<u64>() {
                            return (kb / 1024).clamp(1024, 131072) as u32;
                        }
                    }
                }
            }
        }
    }
    8192
}

pub fn launcher_rss_mb() -> f32 {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = fs::read_to_string("/proc/self/status") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kb_str) = rest.split_whitespace().next() {
                        if let Ok(kb) = kb_str.parse::<f32>() {
                            return kb / 1024.0;
                        }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut info: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        info.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, info.cb) != 0 {
            return info.WorkingSetSize as f32 / (1024.0 * 1024.0);
        }
    }
    #[cfg(target_os = "macos")]
    unsafe {
        let mut info: libc::rusage_info_v0 = std::mem::zeroed();
        let buf = std::ptr::addr_of_mut!(info).cast();
        if libc::proc_pid_rusage(std::process::id() as i32, libc::RUSAGE_INFO_V0, buf) == 0 {
            return info.ri_phys_footprint as f32 / (1024.0 * 1024.0);
        }
    }
    0.0
}

pub fn open_path_in_os(path: &Path) {
    let _ = fs::create_dir_all(path);
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{} B", bytes)
    }
}
