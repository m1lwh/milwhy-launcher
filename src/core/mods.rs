use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const INSTALLED_PROJECTS_FILE: &str = ".milwhy-projects.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledProjectEntry {
    #[serde(default)]
    pub project_id: String,
    pub filename: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub title: String,
    #[serde(default = "default_project_type")]
    pub project_type: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub version_number: Option<String>,
}

pub type InstalledProjects = HashMap<String, InstalledProjectEntry>;

fn default_project_type() -> String {
    "mod".to_string()
}

pub fn subdir_for_project_type(project_type: &str) -> &'static str {
    match project_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    }
}

pub fn load_installed_projects(instance_dir: &Path) -> InstalledProjects {
    fs::read_to_string(instance_dir.join(INSTALLED_PROJECTS_FILE))
        .ok()
        .and_then(|raw| serde_json::from_str::<InstalledProjects>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_installed_projects(
    instance_dir: &Path,
    projects: &InstalledProjects,
) -> Result<(), String> {
    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    let path = instance_dir.join(INSTALLED_PROJECTS_FILE);
    let tmp = instance_dir.join(format!("{}.tmp", INSTALLED_PROJECTS_FILE));
    let raw = serde_json::to_string_pretty(projects).map_err(|e| e.to_string())?;
    fs::write(&tmp, raw).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn record_installed_project(
    instance_dir: &Path,
    projects: &mut InstalledProjects,
    entry: InstalledProjectEntry,
) -> Result<(), String> {
    projects.insert(entry.project_id.clone(), entry);
    save_installed_projects(instance_dir, projects)
}

fn normalize_name(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn meaningful_tokens(value: &str) -> Vec<String> {
    const GENERIC: &[&str] = &[
        "api",
        "lib",
        "library",
        "mod",
        "fabric",
        "forge",
        "neoforge",
        "quilt",
        "mc",
        "minecraft",
    ];
    let all: Vec<String> = value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect();
    let filtered: Vec<String> = all
        .iter()
        .filter(|part| !GENERIC.contains(&part.as_str()))
        .cloned()
        .collect();
    if filtered.is_empty() {
        all
    } else {
        filtered
    }
}

pub fn installed_project_exists(
    instance_dir: &Path,
    installed: &InstalledProjects,
    mods_list: &[ModItem],
    project_id: &str,
    slug: &str,
    title: &str,
) -> bool {
    if let Some(entry) = installed.get(project_id) {
        let dir = instance_dir.join(subdir_for_project_type(&entry.project_type));
        if dir.join(&entry.filename).is_file()
            || dir.join(format!("{}.disabled", entry.filename)).is_file()
        {
            return true;
        }
    }

    let targets: Vec<String> = [slug, title]
        .into_iter()
        .filter(|value| !value.trim().is_empty())
        .map(normalize_name)
        .filter(|value| !value.is_empty())
        .collect();
    let token_targets: Vec<Vec<String>> = [slug, title]
        .into_iter()
        .filter(|value| !value.trim().is_empty())
        .map(meaningful_tokens)
        .collect();

    mods_list.iter().any(|m| {
        let name = normalize_name(&m.display_name);
        if name.is_empty() {
            return false;
        }
        if targets.iter().any(|target| name.contains(target)) {
            return true;
        }
        token_targets
            .iter()
            .any(|tokens| !tokens.is_empty() && tokens.iter().all(|token| name.contains(token)))
    })
}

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
