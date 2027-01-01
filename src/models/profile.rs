use crate::models::version::ModLoader;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MigrationReport {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_instance: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub imported_at: u64,
    #[serde(default)]
    pub worlds: usize,
    #[serde(default)]
    pub mods: usize,
    #[serde(default)]
    pub resourcepacks: usize,
    #[serde(default)]
    pub shaderpacks: usize,
    #[serde(default)]
    pub configs: usize,
    #[serde(default)]
    pub skipped: usize,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BuildHistoryEntry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub archive_path: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileOverrides {
    pub id: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub mc_version: Option<String>,
    #[serde(default)]
    pub loader_name: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub custom_memory_mb: Option<u32>,
    #[serde(default)]
    pub custom_java_path: Option<String>,
    #[serde(default)]
    pub custom_width: Option<u32>,
    #[serde(default)]
    pub custom_height: Option<u32>,
    #[serde(default)]
    pub custom_fullscreen: Option<bool>,
    #[serde(default)]
    pub custom_jvm_args: Option<String>,
    #[serde(default)]
    pub custom_game_args: Option<String>,
    #[serde(default)]
    pub custom_game_dir: Option<String>,
    #[serde(default)]
    pub custom_icon_path: Option<String>,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub migration_report: Option<MigrationReport>,
}

impl ProfileOverrides {
    pub fn new(id: String, mc_version: String, loader: ModLoader) -> Self {
        Self {
            id,
            display_name: None,
            mc_version: Some(mc_version),
            loader_name: Some(loader_to_slug(loader).to_string()),
            notes: String::new(),
            custom_memory_mb: None,
            custom_java_path: None,
            custom_width: None,
            custom_height: None,
            custom_fullscreen: None,
            custom_jvm_args: None,
            custom_game_args: None,
            custom_game_dir: None,
            custom_icon_path: None,
            playtime_secs: 0,
            migration_report: None,
        }
    }

    pub fn loader(&self) -> ModLoader {
        match self.loader_name.as_deref().unwrap_or("") {
            "fabric" => ModLoader::Fabric,
            "forge" => ModLoader::Forge,
            "neoforge" => ModLoader::NeoForge,
            "quilt" => ModLoader::Quilt,
            "optifine" => ModLoader::OptiFine,
            _ => ModLoader::detect(&self.id),
        }
    }

    pub fn infer_mc_version(&self) -> String {
        if let Some(mc) = &self.mc_version {
            if !mc.trim().is_empty() {
                return mc.clone();
            }
        }
        infer_mc_from_id(&self.id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default)]
    pub builds: Vec<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilesStore {
    pub profiles: HashMap<String, ProfileOverrides>,
    pub folders: Vec<BuildFolder>,
    #[serde(default)]
    pub build_history: HashMap<String, Vec<BuildHistoryEntry>>,
}

impl ProfilesStore {
    pub fn folder_of(&self, build_id: &str) -> Option<&BuildFolder> {
        self.folders
            .iter()
            .find(|f| f.builds.iter().any(|b| b == build_id))
    }

    pub fn folder_mut(&mut self, folder_id: &str) -> Option<&mut BuildFolder> {
        self.folders.iter_mut().find(|f| f.id == folder_id)
    }

    pub fn remove_build_from_folders(&mut self, build_id: &str) {
        for folder in &mut self.folders {
            folder.builds.retain(|b| b != build_id);
        }
    }

    pub fn total_playtime_secs(&self) -> u64 {
        self.profiles.values().map(|p| p.playtime_secs).sum()
    }

    pub fn build_playtime_secs(&self, id: &str) -> u64 {
        self.profiles.get(id).map(|p| p.playtime_secs).unwrap_or(0)
    }
}

pub fn format_playtime(secs: u64) -> String {
    if secs < 60 {
        return "0 мин".to_string();
    }
    let total_mins = secs / 60;
    let hours = total_mins / 60;
    let mins = total_mins % 60;
    if hours == 0 {
        format!("{} мин", mins)
    } else if mins == 0 {
        format!("{} ч", hours)
    } else {
        format!("{} ч {} мин", hours, mins)
    }
}

pub fn loader_to_slug(loader: ModLoader) -> &'static str {
    match loader {
        ModLoader::Vanilla => "vanilla",
        ModLoader::Fabric => "fabric",
        ModLoader::Forge => "forge",
        ModLoader::NeoForge => "neoforge",
        ModLoader::Quilt => "quilt",
        ModLoader::OptiFine => "optifine",
    }
}

pub fn infer_mc_from_id(id: &str) -> String {
    for tok in id.split(&[' ', '-', '_'][..]) {
        let mut chars = tok.chars();
        if let Some(first) = chars.next() {
            if first.is_ascii_digit() && tok.contains('.') {
                return tok.to_string();
            }
        }
    }
    id.to_string()
}
