use crate::core::backups::unix_now;
use crate::core::builds::{create_loader_profile, loader_from_id, sanitize_build_name};
use crate::core::storage::load_profiles;
use crate::models::profile::{MigrationReport, ProfileOverrides};
use crate::models::version::{ModLoader, VersionManifest};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationSourceKind {
    Prism,
    MultiMc,
    CurseForge,
    Modrinth,
}

impl MigrationSourceKind {
    pub fn label(self) -> &'static str {
        match self {
            MigrationSourceKind::Prism => "Prism Launcher",
            MigrationSourceKind::MultiMc => "MultiMC",
            MigrationSourceKind::CurseForge => "CurseForge",
            MigrationSourceKind::Modrinth => "Modrinth App",
        }
    }
}

#[derive(Debug, Clone)]
pub struct MigrationInstance {
    pub source: MigrationSourceKind,
    pub source_label: String,
    pub name: String,
    pub instance_dir: PathBuf,
    pub mc_version: String,
    pub loader: ModLoader,
    pub loader_version: String,
    pub has_worlds: bool,
    pub mods: usize,
    pub resourcepacks: usize,
    pub shaderpacks: usize,
    pub worlds: usize,
}

#[derive(Debug, Clone, Default)]
pub struct MigrationImportSummary {
    pub build_id: String,
    pub report: MigrationReport,
}

fn home_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn candidate_roots(kind: MigrationSourceKind) -> Vec<PathBuf> {
    let home = home_dir();
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    if cfg!(target_os = "windows") {
        if let Ok(appdata) = std::env::var("APPDATA") {
            let base = PathBuf::from(&appdata);
            match kind {
                MigrationSourceKind::Prism => push(base.join("PrismLauncher").join("instances")),
                MigrationSourceKind::MultiMc => push(base.join("MultiMC").join("instances")),
                MigrationSourceKind::CurseForge => {
                    push(home.join("curseforge").join("minecraft").join("Instances"));
                    push(base.join("CurseForge").join("Minecraft").join("Instances"));
                }
                MigrationSourceKind::Modrinth => push(base.join("ModrinthApp").join("profiles")),
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let base = PathBuf::from(local);
            match kind {
                MigrationSourceKind::Prism => push(base.join("PrismLauncher").join("instances")),
                MigrationSourceKind::CurseForge => {
                    push(base.join("CurseForge").join("Minecraft").join("Instances"))
                }
                MigrationSourceKind::Modrinth => push(base.join("ModrinthApp").join("profiles")),
                _ => {}
            }
        }
    } else if cfg!(target_os = "macos") {
        let support = home.join("Library").join("Application Support");
        match kind {
            MigrationSourceKind::Prism => push(support.join("PrismLauncher").join("instances")),
            MigrationSourceKind::MultiMc => push(support.join("MultiMC").join("instances")),
            MigrationSourceKind::CurseForge => push(
                home.join("Documents")
                    .join("CurseForge")
                    .join("Minecraft")
                    .join("Instances"),
            ),
            MigrationSourceKind::Modrinth => push(support.join("ModrinthApp").join("profiles")),
        }
    } else {
        let data = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| home.join(".local").join("share"));
        match kind {
            MigrationSourceKind::Prism => {
                push(data.join("PrismLauncher").join("instances"));
                push(
                    home.join(".var/app")
                        .join("org.prismlauncher.PrismLauncher")
                        .join("data")
                        .join("PrismLauncher")
                        .join("instances"),
                );
            }
            MigrationSourceKind::MultiMc => {
                push(data.join("MultiMC").join("instances"));
                push(
                    home.join(".local")
                        .join("share")
                        .join("multimc")
                        .join("instances"),
                );
                push(home.join(".multimc").join("instances"));
            }
            MigrationSourceKind::CurseForge => {
                push(home.join("curseforge").join("minecraft").join("Instances"));
                push(data.join("CurseForge").join("minecraft").join("Instances"));
            }
            MigrationSourceKind::Modrinth => {
                push(data.join("ModrinthApp").join("profiles"));
                push(
                    home.join(".local")
                        .join("share")
                        .join("com.modrinth.theseus")
                        .join("profiles"),
                );
            }
        }
    }
    out
}

fn read_text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn parse_simple_json(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&read_text(path)?).ok()
}

fn parse_ini_value(text: &str, key: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case(key) {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn dir_file_count(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            let p = e.path();
            p.is_file() && !e.file_name().to_string_lossy().starts_with('.')
        })
        .count()
}

fn dir_subdir_count(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries.flatten().filter(|e| e.path().is_dir()).count()
}

fn normalize_mc_version(raw: &str) -> String {
    let v = raw.trim();
    if let Some((_, rest)) = v.split_once("-") {
        let parts: Vec<&str> = rest.split('.').collect();
        if parts.len() >= 3 && parts[0].chars().all(|c| c.is_ascii_digit()) {
            // Fabric format 1.21.1-0.16.0 -> 1.21.1
            let head = v.split('-').next().unwrap_or(v);
            if head.matches('.').count() == 2
                && head.chars().all(|c| c.is_ascii_digit() || c == '.')
            {
                return head.to_string();
            }
        }
    }
    v.to_string()
}

fn loader_from_name(raw: &str) -> ModLoader {
    let s = raw.to_lowercase();
    if s.contains("neoforge") {
        ModLoader::NeoForge
    } else if s.contains("fabric") {
        ModLoader::Fabric
    } else if s.contains("quilt") {
        ModLoader::Quilt
    } else if s.contains("forge") {
        ModLoader::Forge
    } else if s.contains("optifine") {
        ModLoader::OptiFine
    } else {
        ModLoader::Vanilla
    }
}

fn for_ge_prism_instance(kind: MigrationSourceKind, dir: &Path) -> Option<MigrationInstance> {
    let name = dir.file_name()?.to_string_lossy().to_string();
    if !dir.is_dir() || name.starts_with('.') {
        return None;
    }
    let mc_dir = if dir.join("minecraft").is_dir() {
        dir.join("minecraft")
    } else if dir.join(".minecraft").is_dir() {
        dir.join(".minecraft")
    } else {
        dir.to_path_buf()
    };
    let cfg_text = read_text(&dir.join("instance.cfg")).unwrap_or_default();
    let mut mc_version = parse_ini_value(&cfg_text, "ManagedPackVersionName").unwrap_or_default();
    if mc_version.trim().is_empty() {
        mc_version = parse_ini_value(&cfg_text, "IntendedVersion").unwrap_or_default();
    }
    let mut loader = ModLoader::Vanilla;
    let mut loader_version = String::new();
    if let Some(pack) = parse_simple_json(&dir.join("mmc-pack.json")) {
        if let Some(components) = pack.get("components").and_then(|v| v.as_array()) {
            for comp in components {
                let uid = comp.get("uid").and_then(|v| v.as_str()).unwrap_or("");
                let version = comp
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if uid == "net.minecraft" {
                    mc_version = version;
                } else if uid.contains("fabric-loader") {
                    loader = ModLoader::Fabric;
                    loader_version = version;
                } else if uid.contains("quilt-loader") {
                    loader = ModLoader::Quilt;
                    loader_version = version;
                } else if uid.contains("neoforge") {
                    loader = ModLoader::NeoForge;
                    loader_version = version;
                } else if uid.contains("forge") && !uid.contains("neoforge") {
                    loader = ModLoader::Forge;
                    loader_version = version;
                }
            }
        }
    }
    if mc_version.trim().is_empty() {
        mc_version = normalize_mc_version(&name);
    }
    if loader_version.starts_with(&format!("{}-", mc_version)) {
        loader_version = loader_version
            .trim_start_matches(&format!("{}-", mc_version))
            .to_string();
    }
    if loader_version.is_empty() && loader != ModLoader::Vanilla {
        loader = ModLoader::Vanilla;
    }
    Some(MigrationInstance {
        source: kind,
        source_label: kind.label().to_string(),
        name,
        has_worlds: dir_subdir_count(&mc_dir.join("saves")) > 0,
        mods: dir_file_count(&mc_dir.join("mods")),
        resourcepacks: dir_file_count(&mc_dir.join("resourcepacks")),
        shaderpacks: dir_file_count(&mc_dir.join("shaderpacks")),
        worlds: dir_subdir_count(&mc_dir.join("saves")),
        instance_dir: mc_dir,
        mc_version: mc_version.trim().to_string(),
        loader,
        loader_version,
    })
}

fn curseforge_instance(dir: &Path) -> Option<MigrationInstance> {
    let files = parse_simple_json(&dir.join("minecraftinstance.json"))?;
    let name = files
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| dir.file_name().map(|n| n.to_string_lossy().to_string()))?;
    let mc_version = files
        .get("gameVersion")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut loader = ModLoader::Vanilla;
    let mut loader_version = String::new();
    if let Some(base) = files.get("baseModLoader") {
        let loadername = base.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let lname = base
            .get("loaderName")
            .and_then(|v| v.as_str())
            .unwrap_or(loadername);
        let lower = format!("{} {}", loadername, lname).to_lowercase();
        if lower.contains("neoforge") {
            loader = ModLoader::NeoForge;
            loader_version = base
                .get("forgeVersion")
                .or_else(|| base.get("neoForgeVersion"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        } else if lower.contains("fabric") {
            loader = ModLoader::Fabric;
            loader_version = base
                .get("fabricVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        } else if lower.contains("quilt") {
            loader = ModLoader::Quilt;
            loader_version = base
                .get("quiltVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        } else if lower.contains("forge") {
            loader = ModLoader::Forge;
            loader_version = base
                .get("forgeVersion")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
        }
    }
    let mc_dir = if dir.join("minecraft").is_dir() {
        dir.join("minecraft")
    } else {
        dir.to_path_buf()
    };
    if mc_version.trim().is_empty() {
        return None;
    }
    Some(MigrationInstance {
        source: MigrationSourceKind::CurseForge,
        source_label: MigrationSourceKind::CurseForge.label().to_string(),
        name,
        has_worlds: dir_subdir_count(&mc_dir.join("saves")) > 0,
        mods: dir_file_count(&mc_dir.join("mods")),
        resourcepacks: dir_file_count(&mc_dir.join("resourcepacks")),
        shaderpacks: dir_file_count(&mc_dir.join("shaderpacks")),
        worlds: dir_subdir_count(&mc_dir.join("saves")),
        instance_dir: mc_dir,
        mc_version: mc_version.trim().to_string(),
        loader,
        loader_version,
    })
}

fn modrinth_instance(dir: &Path) -> Option<MigrationInstance> {
    let file = parse_simple_json(&dir.join("profile.json"));
    let name = file
        .as_ref()
        .and_then(|v| v.get("name"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| dir.file_name().map(|n| n.to_string_lossy().to_string()))?;
    let mut mc_version = file
        .as_ref()
        .and_then(|v| v.get("game_version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut loader_id_text = file
        .as_ref()
        .and_then(|v| v.get("loader"))
        .and_then(|v| v.as_str())
        .unwrap_or("vanilla")
        .to_string();
    let mut loader_version = file
        .as_ref()
        .and_then(|v| v.get("loader_version"))
        .and_then(|v| v.get("id").and_then(|x| x.as_str()).or_else(|| v.as_str()))
        .unwrap_or("")
        .to_string();
    if mc_version.is_empty() {
        return None;
    }
    if loader_version.is_empty() {
        // Older Modrinth profiles may use a profile.json in metadata; skip too specific guesses.
        loader_version = String::new();
    }
    if loader_version.is_empty() && loader_id_text != "vanilla" {
        loader_id_text = "vanilla".to_string();
    }
    let _ = &mut loader_id_text;
    let loader = loader_from_id(&loader_id_text);
    Some(MigrationInstance {
        source: MigrationSourceKind::Modrinth,
        source_label: MigrationSourceKind::Modrinth.label().to_string(),
        name,
        has_worlds: dir_subdir_count(&dir.join("saves")) > 0,
        mods: dir_file_count(&dir.join("mods")),
        resourcepacks: dir_file_count(&dir.join("resourcepacks")),
        shaderpacks: dir_file_count(&dir.join("shaderpacks")),
        worlds: dir_subdir_count(&dir.join("saves")),
        instance_dir: dir.to_path_buf(),
        mc_version: mc_version.trim().to_string(),
        loader,
        loader_version,
    })
}

pub fn scan_instances() -> Vec<MigrationInstance> {
    let mut out = Vec::new();
    for kind in [
        MigrationSourceKind::Prism,
        MigrationSourceKind::MultiMc,
        MigrationSourceKind::CurseForge,
        MigrationSourceKind::Modrinth,
    ] {
        for root in candidate_roots(kind) {
            let Ok(entries) = fs::read_dir(&root) else {
                continue;
            };
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                if let Some(inst) = match kind {
                    MigrationSourceKind::Prism | MigrationSourceKind::MultiMc => {
                        for_ge_prism_instance(kind, &dir)
                    }
                    MigrationSourceKind::CurseForge => curseforge_instance(&dir),
                    MigrationSourceKind::Modrinth => modrinth_instance(&dir),
                } {
                    if !inst.mc_version.is_empty() && out.len() < 200 {
                        out.push(inst);
                    }
                }
            }
        }
    }
    out
}

fn copy_dir_filtered(src: &Path, dst: &Path, skip_disabled: bool) -> io::Result<usize> {
    if !src.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dst)?;
    let mut count = 0usize;
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        let entries = match fs::read_dir(&from) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if skip_disabled && (name.ends_with(".disabled") || name.ends_with(".disabled.jar")) {
                continue;
            }
            let target = to.join(&name);
            if meta.is_dir() {
                fs::create_dir_all(&target)?;
                stack.push((path, target));
            } else if meta.is_file() {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(&path, &target)?;
                count += 1;
            }
        }
    }
    Ok(count)
}

fn copy_file_if_exists(src: &Path, dst: &Path) -> io::Result<bool> {
    if !src.is_file() {
        return Ok(false);
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    Ok(true)
}

pub fn import_instance(
    inst: &MigrationInstance,
    game_dir: &Path,
    custom_name: &str,
    java_bin: &Path,
    manifest: Option<&VersionManifest>,
    separate_by_version: bool,
    progress: &dyn Fn(usize, usize, String),
) -> Result<MigrationImportSummary, String> {
    progress(0, 5, "Создание профиля".to_string());
    let name = sanitize_build_name(if custom_name.trim().is_empty() {
        &inst.name
    } else {
        custom_name
    });
    let mut loader = inst.loader;
    let mut loader_version = inst.loader_version.clone();
    if loader_version.trim().is_empty() {
        loader = ModLoader::Vanilla;
    }
    let build_id = create_loader_profile(
        game_dir,
        &name,
        &inst.mc_version,
        loader,
        &loader_version,
        java_bin,
        manifest,
    )
    .map_err(|e| format!("Не удалось создать сборку {}: {}", name, e))?;

    // Resolve the actual instance directory for the new profile.
    let profiles = load_profiles();
    let target_dir = profiles
        .profiles
        .get(&build_id)
        .and_then(|p| p.custom_game_dir.clone())
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if separate_by_version {
                game_dir.join("home").join(&build_id)
            } else {
                game_dir.to_path_buf()
            }
        });
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let mut report = MigrationReport {
        source: inst.source_label.clone(),
        source_instance: inst.name.clone(),
        mc_version: inst.mc_version.clone(),
        loader: crate::core::builds::loader_id(loader).to_string(),
        imported_at: unix_now(),
        ..Default::default()
    };

    progress(1, 5, "Перенос миров".to_string());
    let src_saves = inst.instance_dir.join("saves");
    let dst_saves = target_dir.join("saves");
    fs::create_dir_all(&dst_saves).map_err(|e| e.to_string())?;
    let mut warnings = Vec::new();
    let mut world_names: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&src_saves) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let wname = entry.file_name().to_string_lossy().to_string();
            let dst = dst_saves.join(&wname);
            if dst.exists() {
                // Keep both copies instead of overwriting the user's existing world.
                let alt = dst_saves.join(format!(
                    "{}-from-{}",
                    wname,
                    sanitize_build_name(&inst.name)
                ));
                if alt.exists() {
                    report.skipped += 1;
                    continue;
                }
                match copy_dir_filtered(&p, &alt, false) {
                    Ok(_) => {
                        report.worlds += 1;
                        world_names.push(
                            alt.file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default(),
                        );
                        warnings.push(format!(
                            "Мир {} уже существовал и перенесён как копия",
                            wname
                        ));
                    }
                    Err(e) => warnings.push(format!("Мир {}: {}", wname, e)),
                }
            } else {
                match copy_dir_filtered(&p, &dst, false) {
                    Ok(_) => {
                        report.worlds += 1;
                        world_names.push(wname);
                    }
                    Err(e) => warnings.push(format!("Мир {}: {}", wname, e)),
                }
            }
        }
    }

    progress(2, 5, "Перенос модов".to_string());
    report.mods = copy_dir_filtered(
        &inst.instance_dir.join("mods"),
        &target_dir.join("mods"),
        true,
    )
    .unwrap_or(0);
    if let Ok(n) = copy_dir_filtered(
        &inst.instance_dir.join("config"),
        &target_dir.join("config"),
        false,
    ) {
        report.configs = n;
    }
    report.resourcepacks = copy_dir_filtered(
        &inst.instance_dir.join("resourcepacks"),
        &target_dir.join("resourcepacks"),
        false,
    )
    .unwrap_or(0);
    report.shaderpacks = copy_dir_filtered(
        &inst.instance_dir.join("shaderpacks"),
        &target_dir.join("shaderpacks"),
        false,
    )
    .unwrap_or(0);

    progress(3, 5, "Перенос настроек".to_string());
    for file in [
        "options.txt",
        "servers.dat",
        "optionsshaders.txt",
        "iris.properties",
    ] {
        if copy_file_if_exists(&inst.instance_dir.join(file), &target_dir.join(file))
            .unwrap_or(false)
        {
            report.configs += 1;
        }
    }
    // Keep compatibility for mods that use the legacy config folder name.
    let legacy_cfg = inst.instance_dir.join("config");
    if !legacy_cfg.is_dir() {
        let alt = inst.instance_dir.join("configs");
        if alt.is_dir() {
            if let Ok(n) = copy_dir_filtered(&alt, &target_dir.join("config"), false) {
                report.configs += n;
            }
        }
    }

    progress(4, 5, "Сохранение отчёта".to_string());
    report.warnings = warnings.into_iter().take(12).collect();
    let mut profiles = load_profiles();
    let entry = profiles
        .profiles
        .entry(build_id.clone())
        .or_insert_with(|| {
            ProfileOverrides::new(build_id.clone(), inst.mc_version.clone(), loader)
        });
    entry.migration_report = Some(report.clone());
    // Ensure worlds are preserved when launching through separate-dir mode.
    entry.custom_game_dir = Some(target_dir.to_string_lossy().to_string());
    crate::core::storage::save_profiles(&profiles);
    let _ = world_names;

    Ok(MigrationImportSummary { build_id, report })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "milwhy_migration_{}_{}_{}",
            tag,
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn prism_instance_metadata_is_parsed() {
        let root = temp_dir("prism");
        let inst = root.join("My Pack");
        fs::create_dir_all(inst.join("minecraft/saves/World")).unwrap();
        fs::create_dir_all(inst.join("minecraft/mods")).unwrap();
        fs::write(inst.join("minecraft/mods/a.jar"), b"x").unwrap();
        fs::write(inst.join("minecraft/mods/b.jar.disabled"), b"x").unwrap();
        fs::write(
            inst.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.0"}]}"#,
        )
        .unwrap();
        let found = for_ge_prism_instance(MigrationSourceKind::Prism, &inst).unwrap();
        assert_eq!(found.mc_version, "1.21.1");
        assert_eq!(found.loader, ModLoader::Fabric);
        assert_eq!(found.loader_version, "0.16.0");
        assert_eq!(found.mods, 2);
        assert_eq!(found.worlds, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn curseforge_instance_metadata_is_parsed() {
        let root = temp_dir("cf");
        let inst = root.join("CF Pack");
        fs::create_dir_all(inst.join("minecraft/saves/World")).unwrap();
        fs::write(
            inst.join("minecraftinstance.json"),
            r#"{"name":"CF Pack","gameVersion":"1.20.1","baseModLoader":{"name":"forge-47.2.0","forgeVersion":"47.2.0"}}"#,
        )
        .unwrap();
        let found = curseforge_instance(&inst).unwrap();
        assert_eq!(found.mc_version, "1.20.1");
        assert_eq!(found.loader, ModLoader::Forge);
        assert_eq!(found.loader_version, "47.2.0");
        assert_eq!(found.worlds, 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_skips_disabled_mods_and_preserves_worlds() {
        let root = temp_dir("copy");
        let src = root.join("src");
        fs::create_dir_all(src.join("mods")).unwrap();
        fs::create_dir_all(src.join("saves/World/region")).unwrap();
        fs::write(src.join("mods/a.jar"), b"a").unwrap();
        fs::write(src.join("mods/b.jar.disabled"), b"b").unwrap();
        fs::write(src.join("saves/World/level.dat"), b"lvl").unwrap();
        fs::write(src.join("saves/World/region/r.mca"), b"reg").unwrap();
        let dst = root.join("dst");
        let n = copy_dir_filtered(&src.join("mods"), &dst.join("mods"), true).unwrap();
        assert_eq!(n, 1);
        assert!(dst.join("mods/a.jar").is_file());
        assert!(!dst.join("mods/b.jar.disabled").exists());
        let w =
            copy_dir_filtered(&src.join("saves/World"), &dst.join("saves/World"), false).unwrap();
        assert_eq!(w, 2);
        assert_eq!(fs::read(dst.join("saves/World/level.dat")).unwrap(), b"lvl");
        let _ = fs::remove_dir_all(&root);
    }
}
