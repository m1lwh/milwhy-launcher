use crate::core::storage::{load_cached_manifest, save_cached_manifest};
use crate::models::version::{
    FabricLoaderEntry, ModLoader, VersionJson, VersionKind, VersionManifest, VersionSummary,
};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub const MOJANG_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FABRIC_META_BASE: &str = "https://meta.fabricmc.net/v2";

pub fn fetch_manifest() -> Result<VersionManifest, String> {
    let resp = ureq::get(MOJANG_MANIFEST_URL)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Ошибка загрузки манифеста Mojang: {}", e))?;
    let manifest: VersionManifest = resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON манифеста Mojang: {}", e))?;
    save_cached_manifest(&manifest);
    Ok(manifest)
}

pub fn load_local_manifest_cache() -> Option<VersionManifest> {
    load_cached_manifest()
}

fn detect_loader_from_json(v: &serde_json::Value) -> ModLoader {
    let main = v
        .get("mainClass")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_lowercase();
    if main.contains("fabricmc") || main.contains("fabric") {
        return ModLoader::Fabric;
    }
    if main.contains("quiltmc") || main.contains("quilt") {
        return ModLoader::Quilt;
    }
    if main.contains("neoforged") || main.contains("neoforge") {
        return ModLoader::NeoForge;
    }
    if main.contains("forge") {
        return ModLoader::Forge;
    }
    if main.contains("optifine") {
        return ModLoader::OptiFine;
    }
    if let Some(libs) = v.get("libraries").and_then(|l| l.as_array()) {
        for lib in libs {
            let name = lib
                .get("name")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_lowercase();
            if name.starts_with("net.fabricmc:") || name.contains("fabric-loader") {
                return ModLoader::Fabric;
            }
            if name.starts_with("org.quiltmc:") || name.contains("quilt-loader") {
                return ModLoader::Quilt;
            }
            if name.starts_with("net.neoforged:") {
                return ModLoader::NeoForge;
            }
            if name.starts_with("net.minecraftforge:") && !name.contains("installer") {
                return ModLoader::Forge;
            }
            if name.starts_with("optifine:") {
                return ModLoader::OptiFine;
            }
        }
    }
    ModLoader::Vanilla
}

pub fn scan_installed_versions(game_dir: &Path) -> Vec<VersionSummary> {
    let versions_dir = game_dir.join("versions");
    let Ok(entries) = fs::read_dir(&versions_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_string();
        let json_path = dir.join(format!("{}.json", id));
        if !json_path.is_file() {
            continue;
        }
        let (kind_str, release_time, json_loader) = fs::read(&json_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .map(|v| {
                let k = v
                    .get("type")
                    .and_then(|s| s.as_str())
                    .unwrap_or("release")
                    .to_string();
                let rt = v
                    .get("releaseTime")
                    .or_else(|| v.get("time"))
                    .and_then(|s| s.as_str())
                    .unwrap_or("")
                    .to_string();
                let ld = detect_loader_from_json(&v);
                (k, rt, ld)
            })
            .unwrap_or_else(|| ("release".to_string(), String::new(), ModLoader::Vanilla));

        let name_loader = ModLoader::detect(&id);
        let loader = if name_loader != ModLoader::Vanilla {
            name_loader
        } else {
            json_loader
        };
        let kind = if loader != ModLoader::Vanilla {
            VersionKind::Modified
        } else {
            VersionKind::from_str(&kind_str, &id)
        };

        out.push(VersionSummary {
            kind,
            loader,
            release_time,
            installed: true,
            is_latest_release: false,
            is_latest_snapshot: false,
            id,
        });
    }
    out.sort_by(|a, b| b.release_time.cmp(&a.release_time).then_with(|| a.id.cmp(&b.id)));
    out
}

pub fn merge_versions(
    installed: Vec<VersionSummary>,
    manifest: Option<&VersionManifest>,
) -> Vec<VersionSummary> {
    let mut merged = Vec::new();
    let mut seen = HashSet::new();

    let latest_rel = manifest.map(|m| m.latest.release.as_str()).unwrap_or("");
    let latest_snap = manifest.map(|m| m.latest.snapshot.as_str()).unwrap_or("");

    let installed_map: std::collections::HashMap<String, VersionSummary> =
        installed.into_iter().map(|v| (v.id.clone(), v)).collect();

    let mut local_only: Vec<VersionSummary> = installed_map
        .values()
        .cloned()
        .map(|mut v| {
            v.is_latest_release = v.id == latest_rel;
            v.is_latest_snapshot = v.id == latest_snap;
            v
        })
        .collect();
    local_only.sort_by(|a, b| {
        b.release_time
            .cmp(&a.release_time)
            .then_with(|| a.id.cmp(&b.id))
    });

    for v in local_only {
        seen.insert(v.id.clone());
        merged.push(v);
    }

    if let Some(m) = manifest {
        for mv in &m.versions {
            if seen.contains(&mv.id) {
                continue;
            }
            seen.insert(mv.id.clone());
            merged.push(VersionSummary {
                kind: VersionKind::from_str(&mv.kind, &mv.id),
                loader: ModLoader::detect(&mv.id),
                release_time: mv.release_time.clone(),
                installed: false,
                is_latest_release: mv.id == latest_rel,
                is_latest_snapshot: mv.id == latest_snap,
                id: mv.id.clone(),
            });
        }
    }

    merged
}

pub fn load_version_json(game_dir: &Path, version_id: &str) -> Result<VersionJson, String> {
    let p = game_dir
        .join("versions")
        .join(version_id)
        .join(format!("{}.json", version_id));
    let bytes = fs::read(&p).map_err(|e| format!("Не найден JSON версии {}: {}", version_id, e))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| format!("Ошибка разбора {}.json: {}", version_id, e))
}

fn ensure_version_json_file(
    game_dir: &Path,
    version_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<(), String> {
    let json_path = game_dir
        .join("versions")
        .join(version_id)
        .join(format!("{}.json", version_id));
    if json_path.is_file() {
        return Ok(());
    }
    let url = manifest
        .and_then(|m| m.versions.iter().find(|v| v.id == version_id))
        .map(|v| v.url.clone())
        .ok_or_else(|| format!("URL манифеста для {} не найден (обновите список)", version_id))?;
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Ошибка загрузки {}.json: {}", version_id, e))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("Ошибка чтения {}.json: {}", version_id, e))?;
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&json_path, text).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn resolve_version_json(
    game_dir: &Path,
    version_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<(VersionJson, Option<VersionJson>), String> {
    let mut chain: Vec<VersionJson> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut next_id = version_id.to_string();
    while seen.insert(next_id.clone()) {
        ensure_version_json_file(game_dir, &next_id, manifest)?;
        let json = load_version_json(game_dir, &next_id)?;
        let parent_id = json.inherits_from.clone();
        chain.push(json);
        match parent_id {
            Some(id) if !id.trim().is_empty() => next_id = id,
            _ => break,
        }
    }
    if chain.is_empty() {
        return Err(format!("Пустой JSON версии {}", version_id));
    }
    if chain.len() == 1 {
        return Ok((chain.remove(0), None));
    }
    let root = chain.pop().unwrap();
    let mut child = chain.remove(0);
    // Flatten multi-level inheritance (alias -> loader -> vanilla) into the
    // child profile plus the root vanilla profile, so classpath, assets and
    // launch arguments include every level.
    for mid in chain {
        merge_parent_layer(&mut child, &mid);
    }
    child.inherits_from = Some(root.id.clone());
    Ok((child, Some(root)))
}

fn merge_parent_layer(child: &mut VersionJson, parent: &VersionJson) {
    if child.main_class.is_none() {
        child.main_class = parent.main_class.clone();
    }
    if child.minecraft_arguments.is_none() {
        child.minecraft_arguments = parent.minecraft_arguments.clone();
    }
    if let Some(parent_args) = parent.arguments.as_ref() {
        if let Some(child_args) = child.arguments.as_mut() {
            let mut game = parent_args.game.clone();
            game.extend(std::mem::take(&mut child_args.game));
            child_args.game = game;
            let mut jvm = parent_args.jvm.clone();
            jvm.extend(std::mem::take(&mut child_args.jvm));
            child_args.jvm = jvm;
        } else {
            child.arguments = Some(parent_args.clone());
        }
    }
    if !parent.libraries.is_empty() {
        child.libraries.extend(parent.libraries.iter().cloned());
    }
    if child.asset_index.is_none() {
        child.asset_index = parent.asset_index.clone();
    }
    if child.assets.is_none() {
        child.assets = parent.assets.clone();
    }
    if child.downloads.is_none() {
        child.downloads = parent.downloads.clone();
    }
    if child.java_version.is_none() {
        child.java_version = parent.java_version.clone();
    }
    if child.logging.is_none() {
        child.logging = parent.logging.clone();
    }
    if child.jar.is_none() {
        child.jar = parent.jar.clone();
    }
}

pub fn fetch_fabric_loaders_for_game(game_version: &str) -> Result<Vec<String>, String> {
    let url = format!("{}/versions/loader/{}", FABRIC_META_BASE, game_version);
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Fabric Meta недоступен для {}: {}", game_version, e))?;
    let entries: Vec<FabricLoaderEntry> = resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON Fabric Meta: {}", e))?;
    let mut versions: Vec<String> = entries
        .into_iter()
        .map(|e| {
            if e.loader.stable {
                e.loader.version
            } else {
                format!("{} (beta)", e.loader.version)
            }
        })
        .collect();
    if versions.is_empty() {
        return Err(format!("Нет доступных Fabric Loader для {}", game_version));
    }
    versions.truncate(20);
    Ok(versions)
}

pub fn install_fabric_profile_named(
    game_dir: &Path,
    game_version: &str,
    loader_version: &str,
    custom_id: Option<&str>,
) -> Result<String, String> {
    let clean_loader = loader_version.split_whitespace().next().unwrap_or(loader_version);
    let url = format!(
        "{}/versions/loader/{}/{}/profile/json",
        FABRIC_META_BASE, game_version, clean_loader
    );
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Не удалось загрузить Fabric профиль: {}", e))?;
    let mut json_val: serde_json::Value = resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON Fabric профиля: {}", e))?;

    let friendly_id = custom_id
        .map(str::to_string)
        .unwrap_or_else(|| format!("Fabric {}", game_version));
    json_val["id"] = serde_json::Value::String(friendly_id.clone());
    if json_val.get("type").is_none() {
        json_val["type"] = serde_json::Value::String("modified".to_string());
    }

    let dir = game_dir.join("versions").join(&friendly_id);
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {}", dir.display(), e))?;
    let target = dir.join(format!("{}.json", friendly_id));
    let data = serde_json::to_vec_pretty(&json_val).map_err(|e| e.to_string())?;
    fs::write(&target, data).map_err(|e| format!("write {}: {}", target.display(), e))?;
    Ok(friendly_id)
}

pub fn create_vanilla_custom_profile(
    game_dir: &Path,
    mc_version: &str,
    custom_id: &str,
    manifest: Option<&VersionManifest>,
) -> Result<String, String> {
    let base_dir = game_dir.join("versions").join(mc_version);
    let base_json = base_dir.join(format!("{}.json", mc_version));
    if !base_json.is_file() {
        let url = manifest
            .and_then(|m| m.versions.iter().find(|v| v.id == mc_version))
            .map(|v| v.url.clone())
            .ok_or_else(|| format!("Версия {} не найдена в манифесте Mojang", mc_version))?;
        let resp = ureq::get(&url)
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
            .map_err(|e| e.to_string())?;
        let text = resp.into_string().map_err(|e| e.to_string())?;
        fs::create_dir_all(&base_dir).map_err(|e| e.to_string())?;
        fs::write(&base_json, text).map_err(|e| e.to_string())?;
    }
    let dir = game_dir.join("versions").join(custom_id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let wrapper = serde_json::json!({
        "id": custom_id,
        "inheritsFrom": mc_version,
        "type": "release",
        "releaseTime": chrono::Utc::now().to_rfc3339(),
        "time": chrono::Utc::now().to_rfc3339()
    });
    fs::write(
        dir.join(format!("{}.json", custom_id)),
        serde_json::to_vec_pretty(&wrapper).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(custom_id.to_string())
}

pub fn delete_version(game_dir: &Path, version_id: &str) -> Result<(), String> {
    let dir = game_dir.join("versions").join(version_id);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("Не удалось удалить {}: {}", version_id, e))?;
    }
    Ok(())
}
