use crate::core::storage::data_dir;
use crate::models::config::LauncherConfig;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const BACKUP_ITEMS: [&str; 4] = ["saves", "config", "options.txt", "servers.dat"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct BackupInfo {
    pub id: String,
    pub build_id: String,
    pub created_at: u64,
    pub reason: String,
    pub path: String,
    pub size_bytes: u64,
    pub worlds: usize,
    pub has_config: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RestoreSummary {
    pub worlds: usize,
    pub config_files: usize,
    pub files: usize,
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn safe_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches(['.', '_']).to_string();
    if trimmed.is_empty() {
        "instance".to_string()
    } else {
        trimmed.chars().take(96).collect()
    }
}

fn backups_root() -> PathBuf {
    data_dir().join("backups")
}

pub fn exports_dir() -> PathBuf {
    data_dir().join("exports")
}

fn backup_id() -> String {
    let now = chrono::Local::now();
    format!(
        "{}-{:03}",
        now.format("%Y%m%d-%H%M%S"),
        now.timestamp_subsec_millis()
    )
}

fn copy_file(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(src, dst)?;
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<(usize, usize)> {
    let mut files = 0usize;
    let mut dirs = 0usize;
    fs::create_dir_all(dst)?;
    dirs += 1;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        let target = dst.join(entry.file_name());
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let (f, d) = copy_dir_recursive(&path, &target)?;
            files += f;
            dirs += d;
        } else if meta.is_file() {
            copy_file(&path, &target)?;
            files += 1;
        }
    }
    Ok((files, dirs))
}

fn remove_path(path: &Path) -> io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(path)?;
    if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn dir_stats(path: &Path) -> (u64, usize, usize) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut worlds = 0usize;
    let mut stack = vec![(path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if depth == 0 && dir == path {
                    worlds += 1;
                }
                stack.push((p, depth + 1));
            } else if meta.is_file() {
                bytes = bytes.saturating_add(meta.len());
                files += 1;
            }
        }
    }
    (bytes, files, worlds)
}

pub fn instance_has_backup_content(instance_dir: &Path) -> bool {
    if !instance_dir.is_dir() {
        return false;
    }
    let saves = instance_dir.join("saves");
    if fs::read_dir(&saves)
        .map(|mut it| it.next().is_some())
        .unwrap_or(false)
    {
        return true;
    }
    let config = instance_dir.join("config");
    if fs::read_dir(&config)
        .map(|mut it| it.next().is_some())
        .unwrap_or(false)
    {
        return true;
    }
    instance_dir.join("options.txt").is_file() || instance_dir.join("servers.dat").is_file()
}

fn write_manifest(dir: &Path, info: &BackupInfo) -> Result<(), String> {
    let raw = serde_json::to_vec_pretty(info).map_err(|e| e.to_string())?;
    fs::write(dir.join("manifest.json"), raw).map_err(|e| e.to_string())
}

pub fn create_backup_in(
    root: &Path,
    instance_dir: &Path,
    build_id: &str,
    reason: &str,
    keep: u32,
) -> Result<BackupInfo, String> {
    if !instance_dir.is_dir() {
        return Err("Папка сборки не найдена".to_string());
    }
    let build_root = root.join(safe_component(build_id));
    let id = backup_id();
    let dest = build_root.join(&id);
    fs::create_dir_all(&dest).map_err(|e| format!("Не удалось создать бэкап: {}", e))?;
    for item in BACKUP_ITEMS {
        let src = instance_dir.join(item);
        let target = dest.join(item);
        if src.is_dir() {
            copy_dir_recursive(&src, &target)
                .map_err(|e| format!("Не удалось скопировать {}: {}", item, e))?;
        } else if src.is_file() {
            copy_file(&src, &target)
                .map_err(|e| format!("Не удалось скопировать {}: {}", item, e))?;
        }
    }
    let (size_bytes, _, worlds) = dir_stats(&dest.join("saves"));
    let config_files = dir_stats(&dest.join("config")).1;
    let info = BackupInfo {
        id: id.clone(),
        build_id: build_id.to_string(),
        created_at: unix_now(),
        reason: reason.to_string(),
        path: dest.to_string_lossy().to_string(),
        size_bytes,
        worlds,
        has_config: config_files > 0 || dest.join("options.txt").is_file(),
    };
    write_manifest(&dest, &info)?;
    prune_backups_in(root, build_id, keep.max(1))?;
    Ok(info)
}

pub fn create_backup(
    instance_dir: &Path,
    build_id: &str,
    reason: &str,
    keep: u32,
) -> Result<BackupInfo, String> {
    create_backup_in(&backups_root(), instance_dir, build_id, reason, keep)
}

pub fn list_backups_in(root: &Path, build_id: &str) -> Vec<BackupInfo> {
    let build_root = root.join(safe_component(build_id));
    let Ok(entries) = fs::read_dir(&build_root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest = path.join("manifest.json");
        let Ok(raw) = fs::read(&manifest) else {
            continue;
        };
        if let Ok(mut info) = serde_json::from_slice::<BackupInfo>(&raw) {
            info.path = path.to_string_lossy().to_string();
            out.push(info);
        }
    }
    out.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id))
    });
    out
}

pub fn list_backups(build_id: &str) -> Vec<BackupInfo> {
    list_backups_in(&backups_root(), build_id)
}

pub fn prune_backups_in(root: &Path, build_id: &str, keep: u32) -> Result<(), String> {
    let list = list_backups_in(root, build_id);
    for info in list.into_iter().skip(keep as usize) {
        remove_path(Path::new(&info.path))
            .map_err(|e| format!("Не удалось удалить старый бэкап: {}", e))?;
    }
    Ok(())
}

fn restore_from_dir(backup_dir: &Path, instance_dir: &Path) -> Result<RestoreSummary, String> {
    if !backup_dir.is_dir() {
        return Err("Бэкап не найден".to_string());
    }
    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    let mut summary = RestoreSummary::default();
    for item in BACKUP_ITEMS {
        let src = backup_dir.join(item);
        let dst = instance_dir.join(item);
        if !src.exists() {
            continue;
        }
        remove_path(&dst).map_err(|e| format!("Не удалось очистить {}: {}", item, e))?;
        if src.is_dir() {
            let (files, _) = copy_dir_recursive(&src, &dst)
                .map_err(|e| format!("Не удалось восстановить {}: {}", item, e))?;
            summary.files += files;
            if item == "saves" {
                summary.worlds = fs::read_dir(&dst)
                    .map(|it| it.flatten().filter(|e| e.path().is_dir()).count())
                    .unwrap_or(0);
            } else if item == "config" {
                summary.config_files = files;
            }
        } else {
            copy_file(&src, &dst)
                .map_err(|e| format!("Не удалось восстановить {}: {}", item, e))?;
            summary.files += 1;
        }
    }
    Ok(summary)
}

pub fn restore_backup(backup_dir: &Path, instance_dir: &Path) -> Result<RestoreSummary, String> {
    let root = backups_root();
    let root = root.canonicalize().unwrap_or(root);
    let backup = backup_dir
        .canonicalize()
        .map_err(|_| "Бэкап не найден".to_string())?;
    if !backup.starts_with(&root) {
        return Err("Недопустимый путь бэкапа".to_string());
    }
    restore_from_dir(&backup, instance_dir)
}

fn add_dir_to_zip(
    zip: &mut ZipWriter<File>,
    base: &Path,
    prefix: &str,
    options: SimpleFileOptions,
) -> Result<usize, String> {
    let mut count = 0usize;
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rel_dir = dir
            .strip_prefix(base)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let name = if rel_dir.is_empty() {
                format!("{}{}", prefix, rel)
            } else {
                format!("{}{}/{}", prefix, rel_dir, rel)
            };
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let mut input = File::open(&path).map_err(|e| e.to_string())?;
                zip.start_file(name, options)
                    .map_err(|e| format!("Ошибка архива: {}", e))?;
                io::copy(&mut input, zip).map_err(|e| format!("Ошибка архива: {}", e))?;
                count += 1;
            }
        }
    }
    Ok(count)
}

pub fn export_world_archive_to(
    instance_dir: &Path,
    world_name: &str,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let world = world_name.trim();
    if world.is_empty() || world.contains(['/', '\\', ':']) || world == "." || world == ".." {
        return Err("Недопустимое имя мира".to_string());
    }
    let src = instance_dir.join("saves").join(world);
    if !src.is_dir() {
        return Err(format!("Мир {} не найден", world));
    }
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = out_dir.join(format!("{}-{}.zip", safe_component(world), stamp));
    let file = File::create(&dest).map_err(|e| format!("Не удалось создать архив: {}", e))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let count = add_dir_to_zip(&mut zip, &src, &format!("saves/{}/", world), options)?;
    if count == 0 {
        let _ = fs::remove_file(&dest);
        return Err("Мир пуст".to_string());
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(dest)
}

pub fn export_world_archive(instance_dir: &Path, world_name: &str) -> Result<PathBuf, String> {
    export_world_archive_to(instance_dir, world_name, &exports_dir())
}

pub fn list_worlds(instance_dir: &Path) -> Vec<String> {
    let saves = instance_dir.join("saves");
    let Ok(entries) = fs::read_dir(&saves) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    out.sort();
    out
}

pub fn backup_all_for_update(cfg: &LauncherConfig, profiles: &[(String, String)]) -> usize {
    let mut count = 0usize;
    let game_dir = cfg.game_dir_path();
    let mut seen = std::collections::HashSet::new();
    for (id, custom_dir) in profiles {
        if !seen.insert(id.clone()) {
            continue;
        }
        let dir = if custom_dir.trim().is_empty() {
            cfg.instance_dir(id)
        } else {
            PathBuf::from(custom_dir)
        };
        if !instance_has_backup_content(&dir) {
            continue;
        }
        if create_backup(&dir, id, "Перед обновлением", cfg.backup_keep).is_ok() {
            count += 1;
        }
    }
    // Also cover installed versions that do not have an explicit profile entry yet.
    for version in crate::core::mojang::scan_installed_versions(&game_dir) {
        if !seen.insert(version.id.clone()) {
            continue;
        }
        let dir = cfg.instance_dir(&version.id);
        if !instance_has_backup_content(&dir) {
            continue;
        }
        if create_backup(&dir, &version.id, "Перед обновлением", cfg.backup_keep).is_ok()
        {
            count += 1;
        }
    }
    count
}

pub fn extract_world_archive(archive_path: &Path, instance_dir: &Path) -> Result<usize, String> {
    let file = File::open(archive_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный архив: {}", e))?;
    let mut extracted = 0usize;
    let saves_root = instance_dir.join("saves");
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения архива: {}", e))?;
        let rel = entry
            .enclosed_name()
            .ok_or_else(|| "Архив содержит недопустимый путь".to_string())?;
        if !rel.starts_with("saves") || rel.components().count() < 2 {
            continue;
        }
        let target = instance_dir.join(&rel);
        let name = entry.name().map_err(|e| e.to_string())?.to_string();
        if name.ends_with('/') {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&target).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        extracted += 1;
    }
    if extracted == 0 {
        return Err("В архиве не найдено папки saves".to_string());
    }
    let _ = saves_root;
    Ok(extracted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "milwhy_backups_{}_{}_{}",
            tag,
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn backup_restore_and_prune_keep_multiple_copies() {
        let root = temp_root("basic");
        let inst = root.join("instance");
        fs::create_dir_all(inst.join("saves/World1/region")).unwrap();
        fs::write(inst.join("saves/World1/level.dat"), b"world-v1").unwrap();
        fs::write(inst.join("saves/World1/region/r.0.0.mca"), b"region").unwrap();
        fs::create_dir_all(inst.join("config")).unwrap();
        fs::write(inst.join("config/mod.toml"), b"a=1").unwrap();
        fs::write(inst.join("options.txt"), b"lang:ru_ru").unwrap();

        let store = root.join("store");
        let first = create_backup_in(&store, &inst, "Fabric 1.21", "Перед обновлением", 2).unwrap();
        assert_eq!(first.worlds, 1);
        assert!(first.has_config);
        assert!(Path::new(&first.path)
            .join("saves/World1/level.dat")
            .is_file());

        fs::write(inst.join("saves/World1/level.dat"), b"corrupted").unwrap();
        fs::write(inst.join("config/mod.toml"), b"broken").unwrap();
        let summary = restore_from_dir(Path::new(&first.path), &inst).unwrap();
        assert_eq!(summary.worlds, 1);
        assert_eq!(summary.config_files, 1);
        assert_eq!(
            fs::read(inst.join("saves/World1/level.dat")).unwrap(),
            b"world-v1"
        );
        assert_eq!(fs::read(inst.join("config/mod.toml")).unwrap(), b"a=1");

        let mut ids = vec![first.id.clone()];
        for i in 0..3 {
            let delay_id = format!("{}-{}", backup_id(), i);
            let dest = store.join("Fabric_1.21").join(&delay_id);
            fs::create_dir_all(&dest).unwrap();
            let info = BackupInfo {
                id: delay_id.clone(),
                build_id: "Fabric 1.21".to_string(),
                created_at: first.created_at + i + 1,
                reason: "test".to_string(),
                path: dest.to_string_lossy().to_string(),
                ..Default::default()
            };
            write_manifest(&dest, &info).unwrap();
            ids.push(delay_id);
        }
        prune_backups_in(&store, "Fabric 1.21", 2).unwrap();
        let left = list_backups_in(&store, "Fabric 1.21");
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].created_at, first.created_at + 3);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn world_archive_roundtrip_and_invalid_names() {
        let root = temp_root("world");
        let inst = root.join("instance");
        fs::create_dir_all(inst.join("saves/My World/region")).unwrap();
        fs::write(inst.join("saves/My World/level.dat"), b"level").unwrap();
        fs::write(inst.join("saves/My World/region/r.mca"), b"region").unwrap();
        assert!(export_world_archive_to(&inst, "../evil", &root.join("out")).is_err());
        assert!(export_world_archive_to(&inst, "missing", &root.join("out")).is_err());
        let zip_path = export_world_archive_to(&inst, "My World", &root.join("out")).unwrap();
        assert!(zip_path.is_file());
        let target = root.join("target");
        let n = extract_world_archive(&zip_path, &target).unwrap();
        assert_eq!(n, 2);
        assert_eq!(
            fs::read(target.join("saves/My World/level.dat")).unwrap(),
            b"level"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn restore_rejects_paths_outside_backup_root() {
        let root = temp_root("outside");
        let inst = root.join("instance");
        fs::create_dir_all(&inst).unwrap();
        assert!(restore_backup(&root.join("not-a-backup"), &inst).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
