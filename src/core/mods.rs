use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ModItem {
    pub filename: String,
    pub display_name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct CrashReportItem {
    pub filename: String,
}

pub fn scan_mods(instance_dir: &Path) -> Vec<ModItem> {
    let mods_dir = instance_dir.join("mods");
    let Ok(entries) = fs::read_dir(&mods_dir) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let filename = e.file_name().to_string_lossy().to_string();
        let (enabled, display_name) = if let Some(stem) = filename.strip_suffix(".jar.disabled") {
            (false, stem.to_string())
        } else if let Some(stem) = filename.strip_suffix(".jar") {
            (true, stem.to_string())
        } else {
            continue;
        };
        let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        items.push(ModItem {
            filename,
            display_name,
            path,
            enabled,
            size_bytes,
        });
    }
    items.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
    });
    items
}

pub fn toggle_mod(item: &ModItem) -> Result<(), String> {
    let parent = item.path.parent().ok_or_else(|| "bad path".to_string())?;
    let new_name = if item.enabled {
        format!("{}.disabled", item.filename)
    } else {
        item.filename
            .strip_suffix(".disabled")
            .unwrap_or(&item.filename)
            .to_string()
    };
    fs::rename(&item.path, parent.join(new_name)).map_err(|e| e.to_string())
}

pub fn delete_mod(item: &ModItem) -> Result<(), String> {
    fs::remove_file(&item.path).map_err(|e| e.to_string())
}

pub fn scan_crash_reports(instance_dir: &Path) -> Vec<CrashReportItem> {
    let dir = instance_dir.join("crash-reports");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for e in entries.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        let filename = e.file_name().to_string_lossy().to_string();
        if !filename.ends_with(".txt") {
            continue;
        }
        list.push(CrashReportItem { filename });
    }
    list.sort_by(|a, b| b.filename.cmp(&a.filename));
    list
}
