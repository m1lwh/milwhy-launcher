use crate::core::backups::{safe_component, unix_now};
use crate::core::curseforge;
use crate::core::modrinth;
use crate::core::mods::{
    installed_project_exists, load_installed_projects, subdir_for_project_type,
    InstalledProjectEntry,
};
use crate::core::storage::data_dir;
use crate::models::version::{ModLoader, VersionManifest};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const SHARE_FORMAT: &str = "milwhy-build-v1";
const MAX_PACK_FILE_BYTES: u64 = 512 * 1024 * 1024;
const SHARE_CONFIG_BUDGET: usize = 180 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackKind {
    Modrinth,
    CurseForge,
}

#[derive(Debug, Clone)]
pub struct PackFile {
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub project_id: Option<String>,
    pub file_id: Option<String>,
    pub required: bool,
}

#[derive(Debug, Clone)]
pub struct PackMetadata {
    pub kind: PackKind,
    pub name: String,
    pub version: String,
    pub mc_version: String,
    pub loader: ModLoader,
    pub loader_version: String,
    pub files: Vec<PackFile>,
    pub override_prefixes: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PackApplySummary {
    pub files_downloaded: usize,
    pub overrides_extracted: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct BuildImportResult {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: ModLoader,
    pub files: usize,
    pub overrides: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SharedProject {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub slug: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ShareFile {
    #[serde(default)]
    pub path: String,
    #[serde(
        default,
        serialize_with = "serialize_base64",
        deserialize_with = "deserialize_base64"
    )]
    pub data: Vec<u8>,
}

fn deserialize_base64<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?.unwrap_or_default();
    B64.decode(raw).map_err(serde::de::Error::custom)
}

fn serialize_base64<S>(data: &[u8], serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    serializer.serialize_str(&B64.encode(data))
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SharePayload {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub loader_version: String,
    #[serde(default)]
    pub projects: Vec<SharedProject>,
    #[serde(default)]
    pub config_files: Vec<ShareFile>,
}

#[derive(Debug, Clone, Default)]
pub struct ShareApplySummary {
    pub projects_installed: usize,
    pub configs_written: usize,
    pub skipped: usize,
    pub warnings: Vec<String>,
}

pub fn loader_id(loader: ModLoader) -> &'static str {
    match loader {
        ModLoader::Vanilla => "vanilla",
        ModLoader::Fabric => "fabric",
        ModLoader::Forge => "forge",
        ModLoader::NeoForge => "neoforge",
        ModLoader::Quilt => "quilt",
        ModLoader::OptiFine => "optifine",
    }
}

pub fn loader_from_id(value: &str) -> ModLoader {
    match value.trim().to_lowercase().as_str() {
        "fabric" => ModLoader::Fabric,
        "forge" => ModLoader::Forge,
        "neoforge" => ModLoader::NeoForge,
        "quilt" => ModLoader::Quilt,
        "optifine" => ModLoader::OptiFine,
        _ => ModLoader::Vanilla,
    }
}

pub fn sanitize_build_name(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches('.').trim();
    if trimmed.is_empty() {
        "Импорт сборки".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn validate_rel_path(raw: &str) -> Result<PathBuf, String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.len() > 300 {
        return Err("Недопустимый путь файла в сборке".to_string());
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err("Абсолютные пути в сборке запрещены".to_string());
    }
    let mut out = PathBuf::new();
    let mut first: Option<String> = None;
    for comp in path.components() {
        match comp {
            Component::Normal(part) => {
                let s = part.to_string_lossy().to_string();
                if s.is_empty() || s == "." || s == ".." {
                    return Err("Недопустимый путь файла в сборке".to_string());
                }
                if first.is_none() {
                    first = Some(s.to_lowercase());
                }
                out.push(s);
            }
            _ => return Err("Недопустимый путь файла в сборке".to_string()),
        }
    }
    if out.as_os_str().is_empty() {
        return Err("Пустой путь файла в сборке".to_string());
    }
    if let Some(first) = first {
        if matches!(
            first.as_str(),
            "versions" | "libraries" | "assets" | ".minecraft" | "downloads"
        ) || first.starts_with(".milwhy")
        {
            return Err(format!("Папка {} защищена от импорта", first));
        }
    }
    Ok(out)
}

fn safe_join(base: &Path, raw: &str) -> Result<PathBuf, String> {
    Ok(base.join(validate_rel_path(raw)?))
}

fn copy_dir_files(src: &Path, dst: &Path) -> io::Result<usize> {
    let mut count = 0usize;
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            count += copy_dir_files(&path, &target)?;
        } else if meta.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&path, &target)?;
            count += 1;
        }
    }
    Ok(count)
}

fn add_zip_dir(
    zip: &mut ZipWriter<File>,
    base: &Path,
    prefix: &str,
    options: SimpleFileOptions,
) -> Result<usize, String> {
    if !base.is_dir() {
        return Ok(0);
    }
    let mut count = 0usize;
    let mut stack = vec![base.to_path_buf()];
    while let Some(dir) = stack.pop() {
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
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                let mut input = File::open(&path).map_err(|e| e.to_string())?;
                zip.start_file(format!("{}{}", prefix, rel), options)
                    .map_err(|e| format!("Ошибка архива: {}", e))?;
                io::copy(&mut input, zip).map_err(|e| format!("Ошибка архива: {}", e))?;
                count += 1;
            }
        }
    }
    Ok(count)
}

fn add_zip_file(
    zip: &mut ZipWriter<File>,
    path: &Path,
    entry_name: &str,
    options: SimpleFileOptions,
) -> Result<bool, String> {
    if !path.is_file() {
        return Ok(false);
    }
    let mut input = File::open(path).map_err(|e| e.to_string())?;
    zip.start_file(entry_name.to_string(), options)
        .map_err(|e| format!("Ошибка архива: {}", e))?;
    io::copy(&mut input, zip).map_err(|e| format!("Ошибка архива: {}", e))?;
    Ok(true)
}

fn read_zip_text(archive: &mut ZipArchive<File>, name: &str, limit: u64) -> Result<String, String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| format!("В архиве нет {}", name))?;
    let mut text = String::new();
    entry
        .by_ref()
        .take(limit + 1)
        .read_to_string(&mut text)
        .map_err(|e| format!("Не удалось прочитать {}: {}", name, e))?;
    if text.len() as u64 > limit {
        return Err(format!("Файл {} слишком большой", name));
    }
    Ok(text)
}

fn loader_from_pack_key(key: &str, value: &str) -> Option<(ModLoader, String)> {
    let clean = value.trim().trim_start_matches("minecraft-").to_string();
    match key {
        "fabric-loader" => Some((ModLoader::Fabric, clean)),
        "quilt-loader" => Some((ModLoader::Quilt, clean)),
        "forge" => Some((ModLoader::Forge, clean)),
        "neoforge" => Some((ModLoader::NeoForge, clean)),
        _ => None,
    }
}

fn inspect_mrpack(text: &str, fallback_name: &str) -> Result<PackMetadata, String> {
    let root: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("Некорректный modrinth.index.json: {}", e))?;
    if root.get("game").and_then(|v| v.as_str()) != Some("minecraft") {
        return Err("Это не сборка Minecraft".to_string());
    }
    let deps = root
        .get("dependencies")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "В сборке нет зависимостей".to_string())?;
    let mc_version = deps
        .get("minecraft")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if mc_version.is_empty() {
        return Err("В сборке не указана версия Minecraft".to_string());
    }
    let mut loader = ModLoader::Vanilla;
    let mut loader_version = String::new();
    for key in ["fabric-loader", "quilt-loader", "neoforge", "forge"] {
        if let Some(value) = deps.get(key).and_then(|v| v.as_str()) {
            if let Some((l, ver)) = loader_from_pack_key(key, value) {
                loader = l;
                loader_version = ver;
                break;
            }
        }
    }
    let name = root
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_name)
        .to_string();
    let version = root
        .get("versionId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut files = Vec::new();
    if let Some(list) = root.get("files").and_then(|v| v.as_array()) {
        for item in list {
            let client_env = item
                .get("env")
                .and_then(|v| v.get("client"))
                .and_then(|v| v.as_str())
                .unwrap_or("required");
            if client_env == "unsupported" {
                continue;
            }
            let path = item
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if validate_rel_path(&path).is_err() {
                return Err(format!("Недопустимый путь файла в сборке: {}", path));
            }
            let url = item
                .get("downloads")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if url.is_empty() {
                return Err(format!("Нет ссылки для скачивания {}", path));
            }
            let sha1 = item
                .get("hashes")
                .and_then(|v| v.get("sha1"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_lowercase());
            files.push(PackFile {
                path,
                url,
                sha1,
                project_id: None,
                file_id: None,
                required: true,
            });
        }
    }
    Ok(PackMetadata {
        kind: PackKind::Modrinth,
        name,
        version,
        mc_version,
        loader,
        loader_version,
        files,
        override_prefixes: vec!["overrides/".to_string(), "client-overrides/".to_string()],
    })
}

fn inspect_curseforge(text: &str, fallback_name: &str) -> Result<PackMetadata, String> {
    let root: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Некорректный manifest.json: {}", e))?;
    if root.get("manifestType").and_then(|v| v.as_str()) != Some("minecraftModpack") {
        return Err("Это не архив CurseForge Modpack".to_string());
    }
    let mc = root
        .get("minecraft")
        .ok_or_else(|| "В архиве нет раздела minecraft".to_string())?;
    let mc_version = mc
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if mc_version.is_empty() {
        return Err("В архиве не указана версия Minecraft".to_string());
    }
    let mut loader = ModLoader::Vanilla;
    let mut loader_version = String::new();
    if let Some(loaders) = mc.get("modLoaders").and_then(|v| v.as_array()) {
        let chosen = loaders
            .iter()
            .find(|l| l.get("primary").and_then(|p| p.as_bool()) == Some(true))
            .or_else(|| loaders.first());
        if let Some(item) = chosen {
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if let Some((kind, ver)) = id.split_once('-') {
                let l = match kind.to_lowercase().as_str() {
                    "forge" => ModLoader::Forge,
                    "fabric" => ModLoader::Fabric,
                    "neoforge" => ModLoader::NeoForge,
                    "quilt" => ModLoader::Quilt,
                    _ => ModLoader::Vanilla,
                };
                loader = l;
                loader_version = ver.to_string();
            }
        }
    }
    let name = root
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_name)
        .to_string();
    let version = root
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut files = Vec::new();
    if let Some(list) = root.get("files").and_then(|v| v.as_array()) {
        for item in list {
            let required = item
                .get("required")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let pid = item
                .get("projectID")
                .and_then(|v| v.as_u64())
                .map(|n| n.to_string())
                .unwrap_or_default();
            let fid = item
                .get("fileID")
                .and_then(|v| v.as_u64())
                .map(|n| n.to_string())
                .unwrap_or_default();
            if pid.is_empty() || fid.is_empty() {
                continue;
            }
            files.push(PackFile {
                path: String::new(),
                url: String::new(),
                sha1: None,
                project_id: Some(pid),
                file_id: Some(fid),
                required,
            });
        }
    }
    let mut override_prefixes = Vec::new();
    let ov = root
        .get("overrides")
        .and_then(|v| v.as_str())
        .unwrap_or("overrides")
        .trim_matches('/');
    if !ov.is_empty() {
        override_prefixes.push(format!("{}/", ov));
    }
    Ok(PackMetadata {
        kind: PackKind::CurseForge,
        name,
        version,
        mc_version,
        loader,
        loader_version,
        files,
        override_prefixes,
    })
}

pub fn inspect_pack(archive_path: &Path) -> Result<PackMetadata, String> {
    let file = File::open(archive_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный архив: {}", e))?;
    let fallback = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Импорт сборки")
        .to_string();
    let names: Vec<String> = (0..archive.len())
        .filter_map(|i| {
            archive
                .by_index(i)
                .ok()
                .and_then(|e| e.name().ok().map(|n| n.to_string()))
        })
        .collect();
    if names.iter().any(|n| n == "modrinth.index.json") {
        let text = read_zip_text(&mut archive, "modrinth.index.json", 4 * 1024 * 1024)?;
        inspect_mrpack(&text, &fallback)
    } else if names.iter().any(|n| n == "manifest.json") {
        let text = read_zip_text(&mut archive, "manifest.json", 2 * 1024 * 1024)?;
        inspect_curseforge(&text, &fallback)
    } else {
        Err("Архив не похож на .mrpack или сборку CurseForge".to_string())
    }
}

fn download_pack_file(
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
    progress: &dyn Fn(usize, usize, String),
    index: usize,
    total: usize,
    label: &str,
) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(format!("Недопустимая ссылка загрузки для {}", label));
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("milwhy-part");
    progress(index, total, label.to_string());
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(90))
        .set("User-Agent", modrinth::USER_AGENT)
        .call()
        .map_err(|e| format!("Не удалось скачать {}: {}", label, e))?;
    if let Some(len) = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
    {
        if len > MAX_PACK_FILE_BYTES {
            return Err(format!("Файл {} слишком большой", label));
        }
    }
    let mut reader = resp.into_reader().take(MAX_PACK_FILE_BYTES + 1);
    let mut out = File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total_read = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        total_read += n as u64;
        if total_read > MAX_PACK_FILE_BYTES {
            let _ = fs::remove_file(&part);
            return Err(format!("Файл {} слишком большой", label));
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    drop(out);
    if let Some(expected) = sha1 {
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&part);
            return Err(format!("Проверка SHA1 не прошла: {}", label));
        }
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| e.to_string())?;
    Ok(())
}

fn extract_overrides(
    archive: &mut ZipArchive<File>,
    prefixes: &[String],
    instance_dir: &Path,
) -> Result<usize, String> {
    let mut extracted = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения архива: {}", e))?;
        let raw_name = entry.name().map_err(|e| e.to_string())?.to_string();
        let Some(prefix) = prefixes.iter().find(|p| raw_name.starts_with(p.as_str())) else {
            continue;
        };
        let rel = &raw_name[prefix.len()..];
        if rel.is_empty() || raw_name.ends_with('/') {
            continue;
        }
        let target = safe_join(instance_dir, rel)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out =
            File::create(&target).map_err(|e| format!("Не удалось записать {}: {}", rel, e))?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        extracted += 1;
    }
    Ok(extracted)
}

pub fn apply_pack(
    archive_path: &Path,
    meta: &PackMetadata,
    instance_dir: &Path,
    progress: &dyn Fn(usize, usize, String),
) -> Result<PackApplySummary, String> {
    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    let mut summary = PackApplySummary::default();
    let total = meta.files.len();
    for (i, file) in meta.files.iter().enumerate() {
        let (dest, url, sha1, label) = match meta.kind {
            PackKind::Modrinth => {
                let dest = safe_join(instance_dir, &file.path)?;
                (dest, file.url.clone(), file.sha1.clone(), file.path.clone())
            }
            PackKind::CurseForge => {
                let pid = file.project_id.clone().unwrap_or_default();
                let fid = file.file_id.clone().unwrap_or_default();
                let resolved = curseforge::resolve_file(&pid, &fid).map_err(|e| {
                    if file.required {
                        e
                    } else {
                        format!("Необязательный файл пропущен: {}", e)
                    }
                });
                let resolved = match resolved {
                    Ok(r) => r,
                    Err(e) => {
                        if file.required {
                            return Err(e);
                        }
                        summary.skipped += 1;
                        summary.warnings.push(e);
                        continue;
                    }
                };
                let Some(url) = resolved.download_url.clone() else {
                    let msg = format!(
                        "Автор {} запретил загрузку {} через лаунчер",
                        resolved.title, resolved.file_name
                    );
                    if file.required {
                        return Err(msg);
                    }
                    summary.skipped += 1;
                    summary.warnings.push(msg);
                    continue;
                };
                let sub = subdir_for_project_type(&resolved.project_type);
                let dest = safe_join(instance_dir, &format!("{}/{}", sub, resolved.file_name))?;
                let label = format!("{} ({})", resolved.file_name, resolved.title);
                (dest, url, None, label)
            }
        };
        if let Err(e) =
            download_pack_file(&url, &dest, sha1.as_deref(), progress, i + 1, total, &label)
        {
            if meta.kind == PackKind::CurseForge && !file.required {
                summary.skipped += 1;
                summary.warnings.push(e);
                continue;
            }
            return Err(e);
        }
        summary.files_downloaded += 1;
    }

    let file = File::open(archive_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный архив: {}", e))?;
    summary.overrides_extracted =
        extract_overrides(&mut archive, &meta.override_prefixes, instance_dir)?;
    Ok(summary)
}

pub fn normalized_loader_version(loader: ModLoader, mc_version: &str, raw: &str) -> String {
    let value = raw.trim().trim_start_matches("minecraft-");
    match loader {
        ModLoader::Forge => value
            .strip_prefix(&format!("{}-", mc_version))
            .unwrap_or(value)
            .to_string(),
        _ => value.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn create_loader_profile(
    game_dir: &Path,
    name: &str,
    mc_version: &str,
    loader: ModLoader,
    loader_version: &str,
    java_bin: &Path,
    manifest: Option<&VersionManifest>,
) -> Result<String, String> {
    let clean_ver = normalized_loader_version(loader, mc_version, loader_version);
    match loader {
        ModLoader::Vanilla => {
            crate::core::mojang::create_vanilla_custom_profile(game_dir, mc_version, name, manifest)
        }
        ModLoader::Fabric => {
            let ver = if clean_ver.is_empty() {
                crate::core::mojang::fetch_fabric_loaders_for_game(mc_version)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| format!("Fabric не поддерживает {}", mc_version))?
            } else {
                clean_ver
            };
            crate::core::mojang::install_fabric_profile_named(
                game_dir,
                mc_version,
                &ver,
                Some(name),
            )
        }
        ModLoader::Quilt => {
            let ver = if clean_ver.is_empty() {
                crate::core::loaders::fetch_quilt_loaders_for_game(mc_version)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| format!("Quilt не поддерживает {}", mc_version))?
            } else {
                clean_ver
            };
            crate::core::loaders::install_quilt_profile(game_dir, mc_version, &ver, Some(name))
        }
        ModLoader::Forge => {
            let ver = if clean_ver.is_empty() {
                crate::core::loaders::find_forge_version_for_mc(mc_version)?
            } else {
                clean_ver
            };
            let installed = crate::core::loaders::install_forge_via_installer(
                game_dir, java_bin, mc_version, &ver,
            )?;
            Ok(
                crate::core::loaders::create_profile_alias(game_dir, &installed, name)
                    .unwrap_or(installed),
            )
        }
        ModLoader::NeoForge => {
            let ver = if clean_ver.is_empty() {
                crate::core::loaders::find_neoforge_version_for_mc(mc_version)?
            } else {
                clean_ver
            };
            let installed =
                crate::core::loaders::install_neoforge_via_installer(game_dir, java_bin, &ver)?;
            Ok(
                crate::core::loaders::create_profile_alias(game_dir, &installed, name)
                    .unwrap_or(installed),
            )
        }
        ModLoader::OptiFine => {
            Err("OptiFine нельзя установить из архива сборки автоматически".to_string())
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn import_pack_archive(
    archive_path: &Path,
    game_dir: &Path,
    instance_dir: &Path,
    name: &str,
    java_bin: &Path,
    manifest: Option<&VersionManifest>,
    progress: &dyn Fn(usize, usize, String),
) -> Result<BuildImportResult, String> {
    let meta = inspect_pack(archive_path)?;
    let friendly = sanitize_build_name(name);
    progress(0, meta.files.len(), "Создание профиля сборки".to_string());
    let id = create_loader_profile(
        game_dir,
        &friendly,
        &meta.mc_version,
        meta.loader,
        &meta.loader_version,
        java_bin,
        manifest,
    )?;
    let applied = apply_pack(archive_path, &meta, instance_dir, progress)?;
    Ok(BuildImportResult {
        id,
        name: friendly,
        mc_version: meta.mc_version,
        loader: meta.loader,
        files: applied.files_downloaded,
        overrides: applied.overrides_extracted,
        skipped: applied.skipped,
        warnings: applied.warnings,
    })
}

pub fn detect_loader_version(game_dir: &Path, version_id: &str, loader: ModLoader) -> String {
    let json_path = game_dir
        .join("versions")
        .join(version_id)
        .join(format!("{}.json", version_id));
    let Ok(raw) = fs::read_to_string(&json_path) else {
        return String::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return String::new();
    };
    let needle = match loader {
        ModLoader::Fabric => "net.fabricmc:fabric-loader:",
        ModLoader::Quilt => "org.quiltmc:quilt-loader:",
        ModLoader::Forge => "net.minecraftforge:forge:",
        ModLoader::NeoForge => "net.neoforged:neoforge:",
        _ => return String::new(),
    };
    if let Some(libs) = value.get("libraries").and_then(|v| v.as_array()) {
        for lib in libs {
            if let Some(name) = lib.get("name").and_then(|v| v.as_str()) {
                if let Some(idx) = name.find(needle) {
                    let raw_ver = &name[idx + needle.len()..];
                    return normalized_loader_version(
                        loader,
                        value
                            .get("inheritsFrom")
                            .and_then(|v| v.as_str())
                            .unwrap_or(""),
                        raw_ver,
                    );
                }
            }
        }
    }
    String::new()
}

#[allow(clippy::too_many_arguments)]
pub fn export_build_archive_to(
    instance_dir: &Path,
    out_dir: &Path,
    name: &str,
    mc_version: &str,
    loader: ModLoader,
    loader_version: &str,
) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dest = out_dir.join(format!("{}-{}.mrpack", safe_component(name), stamp));
    let file = File::create(&dest).map_err(|e| format!("Не удалось создать архив: {}", e))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut deps = serde_json::Map::new();
    deps.insert(
        "minecraft".to_string(),
        serde_json::Value::String(mc_version.to_string()),
    );
    let loader_key = match loader {
        ModLoader::Fabric => Some("fabric-loader"),
        ModLoader::Quilt => Some("quilt-loader"),
        ModLoader::Forge => Some("forge"),
        ModLoader::NeoForge => Some("neoforge"),
        _ => None,
    };
    if let Some(key) = loader_key {
        let ver = if loader_version.trim().is_empty() {
            "latest"
        } else {
            loader_version.trim()
        };
        deps.insert(key.to_string(), serde_json::Value::String(ver.to_string()));
    }
    let index = serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": stamp.to_string(),
        "name": name,
        "files": [],
        "dependencies": deps,
    });
    zip.start_file("modrinth.index.json", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(
        serde_json::to_string_pretty(&index)
            .unwrap_or_default()
            .as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    let mut included = 0usize;
    for dir in ["mods", "config", "resourcepacks", "shaderpacks"] {
        included += add_zip_dir(
            &mut zip,
            &instance_dir.join(dir),
            &format!("overrides/{}/", dir),
            options,
        )?;
    }
    for file_name in ["options.txt", "servers.dat"] {
        if add_zip_file(
            &mut zip,
            &instance_dir.join(file_name),
            &format!("overrides/{}", file_name),
            options,
        )? {
            included += 1;
        }
    }
    zip.finish().map_err(|e| e.to_string())?;
    if included == 0 {
        let _ = fs::remove_file(&dest);
        return Err("В сборке нет файлов для экспорта".to_string());
    }
    Ok(dest)
}

pub fn export_build_archive(
    instance_dir: &Path,
    name: &str,
    mc_version: &str,
    loader: ModLoader,
    loader_version: &str,
) -> Result<PathBuf, String> {
    export_build_archive_to(
        instance_dir,
        &data_dir().join("exports"),
        name,
        mc_version,
        loader,
        loader_version,
    )
}

fn collect_share_configs(instance_dir: &Path, budget: usize) -> Vec<ShareFile> {
    let mut out = Vec::new();
    let mut used = 0usize;
    let push_file = |path: &Path, rel: String, out: &mut Vec<ShareFile>, used: &mut usize| {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if !meta.is_file() {
            return;
        }
        let size = meta.len() as usize;
        if size == 0 || size > 96 * 1024 || *used + size > budget {
            return;
        }
        if let Ok(bytes) = fs::read(path) {
            *used += bytes.len();
            out.push(ShareFile {
                path: rel,
                data: bytes,
            });
        }
    };
    for name in ["options.txt", "servers.dat"] {
        push_file(
            &instance_dir.join(name),
            name.to_string(),
            &mut out,
            &mut used,
        );
    }
    let config_dir = instance_dir.join("config");
    let mut paths = Vec::new();
    let mut stack = vec![config_dir.clone()];
    while let Some(dir) = stack.pop() {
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
                stack.push(p);
            } else if meta.is_file() {
                paths.push(p);
            }
        }
    }
    paths.sort();
    for path in paths {
        let Ok(rel) = path.strip_prefix(&config_dir) else {
            continue;
        };
        let rel_str = format!("config/{}", rel.to_string_lossy().replace('\\', "/"));
        push_file(&path, rel_str, &mut out, &mut used);
    }
    out
}

pub fn build_share_payload(
    instance_dir: &Path,
    name: &str,
    mc_version: &str,
    loader: ModLoader,
    loader_version: &str,
) -> SharePayload {
    let installed = load_installed_projects(instance_dir);
    let mut projects = Vec::new();
    for entry in installed.values() {
        let sub = subdir_for_project_type(&entry.project_type);
        let dir = instance_dir.join(sub);
        let exists = dir.join(&entry.filename).is_file()
            || dir.join(format!("{}.disabled", entry.filename)).is_file();
        if !exists {
            continue;
        }
        projects.push(SharedProject {
            source: entry.source.clone(),
            project_id: entry.project_id.clone(),
            project_type: entry.project_type.clone(),
            filename: entry.filename.clone(),
            title: entry.title.clone(),
            slug: entry.slug.clone(),
        });
    }
    projects.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    SharePayload {
        format: SHARE_FORMAT.to_string(),
        name: name.to_string(),
        mc_version: mc_version.to_string(),
        loader: loader_id(loader).to_string(),
        loader_version: loader_version.to_string(),
        projects,
        config_files: collect_share_configs(instance_dir, SHARE_CONFIG_BUDGET),
    }
}

pub fn apply_share_payload(
    instance_dir: &Path,
    payload: &SharePayload,
    loader: ModLoader,
    mc_version: &str,
    progress: &dyn Fn(usize, usize, String),
) -> Result<ShareApplySummary, String> {
    if payload.format != SHARE_FORMAT {
        return Err("Неизвестный формат сборки".to_string());
    }
    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    let mut summary = ShareApplySummary::default();
    let loader_slug = loader_id(loader);
    let total = payload.projects.len() + 1;
    for (i, project) in payload.projects.iter().enumerate() {
        progress(i, total, project.title.clone());
        if project.project_id.trim().is_empty() {
            summary.skipped += 1;
            continue;
        }
        let ptype = if project.project_type.trim().is_empty() {
            "mod"
        } else {
            project.project_type.as_str()
        };
        let installed = load_installed_projects(instance_dir);
        if installed_project_exists(
            instance_dir,
            &installed,
            &crate::core::mods::scan_mods(instance_dir),
            &project.project_id,
            &project.slug,
            &project.title,
        ) {
            summary.skipped += 1;
            continue;
        }
        let result = match project.source.as_str() {
            "curseforge" => curseforge::install_latest_compatible(
                &project.project_id,
                ptype,
                Some(loader_slug),
                Some(mc_version),
                instance_dir,
            ),
            _ => modrinth::install_latest_compatible(
                &project.project_id,
                ptype,
                Some(loader_slug),
                Some(mc_version),
                instance_dir,
            ),
        };
        match result {
            Ok(_) => summary.projects_installed += 1,
            Err(e) => {
                summary.skipped += 1;
                summary.warnings.push(format!("{}: {}", project.title, e));
            }
        }
    }
    progress(total - 1, total, "Применение конфигов".to_string());
    for file in &payload.config_files {
        let rel = file.path.trim();
        let allowed = rel == "options.txt"
            || rel == "servers.dat"
            || (rel.starts_with("config/") && !rel.contains(".."));
        if !allowed {
            summary.skipped += 1;
            continue;
        }
        if file.data.len() > 256 * 1024 {
            summary.skipped += 1;
            continue;
        }
        let target = safe_join(instance_dir, rel)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&target, &file.data).map_err(|e| e.to_string())?;
        summary.configs_written += 1;
    }
    Ok(summary)
}

pub fn history_root() -> PathBuf {
    data_dir().join("build_history")
}

fn snapshot_id() -> String {
    let now = chrono::Local::now();
    format!(
        "{}-{:03}",
        now.format("%Y%m%d-%H%M%S"),
        now.timestamp_subsec_millis()
    )
}

pub fn create_snapshot_in(
    root: &Path,
    instance_dir: &Path,
    build_id: &str,
) -> Result<(String, PathBuf), String> {
    if !instance_dir.is_dir() {
        return Err("Папка сборки не найдена".to_string());
    }
    let build_root = root.join(safe_component(build_id));
    fs::create_dir_all(&build_root).map_err(|e| e.to_string())?;
    let id = snapshot_id();
    let dest = build_root.join(format!("{}.zip", id));
    let file = File::create(&dest).map_err(|e| format!("Не удалось создать снимок: {}", e))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for dir in ["mods", "config", "resourcepacks", "shaderpacks"] {
        add_zip_dir(
            &mut zip,
            &instance_dir.join(dir),
            &format!("{}/", dir),
            options,
        )?;
    }
    for name in ["options.txt", "servers.dat"] {
        add_zip_file(&mut zip, &instance_dir.join(name), name, options)?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok((id, dest))
}

pub fn create_snapshot(instance_dir: &Path, build_id: &str) -> Result<(String, String), String> {
    let (id, path) = create_snapshot_in(&history_root(), instance_dir, build_id)?;
    Ok((id, path.to_string_lossy().to_string()))
}

pub fn restore_snapshot(archive_path: &Path, instance_dir: &Path) -> Result<usize, String> {
    let root = history_root();
    let root = root.canonicalize().unwrap_or(root);
    let archive = archive_path
        .canonicalize()
        .map_err(|_| "Снимок сборки не найден".to_string())?;
    if !archive.starts_with(&root) {
        return Err("Недопустимый путь снимка".to_string());
    }
    restore_snapshot_file(&archive, instance_dir)
}

fn restore_snapshot_file(archive_path: &Path, instance_dir: &Path) -> Result<usize, String> {
    let file = File::open(archive_path).map_err(|e| format!("Не удалось открыть снимок: {}", e))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Некорректный снимок: {}", e))?;
    fs::create_dir_all(instance_dir).map_err(|e| e.to_string())?;
    for dir in ["mods", "config", "resourcepacks", "shaderpacks"] {
        let p = instance_dir.join(dir);
        if p.exists() {
            fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
        }
    }
    for name in ["options.txt", "servers.dat"] {
        let p = instance_dir.join(name);
        if p.exists() {
            fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    let mut restored = 0usize;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Ошибка чтения снимка: {}", e))?;
        let raw = entry.name().map_err(|e| e.to_string())?.to_string();
        if raw.ends_with('/') {
            continue;
        }
        let target = safe_join(instance_dir, &raw)?;
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&target).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        restored += 1;
    }
    Ok(restored)
}

pub fn prune_snapshots_in(root: &Path, build_id: &str, keep: usize) {
    let build_root = root.join(safe_component(build_id));
    let Ok(entries) = fs::read_dir(&build_root) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("zip"))
        .collect();
    files.sort();
    if files.len() <= keep {
        return;
    }
    let remove = files.len() - keep;
    for path in files.into_iter().take(remove) {
        let _ = fs::remove_file(path);
    }
}

/// Copies snapshot entries without deleting the instance, used for tests and diagnostics.
pub fn read_snapshot_entry(archive_path: &Path, entry_name: &str) -> Option<Vec<u8>> {
    let file = File::open(archive_path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut entry = archive.by_name(entry_name).ok()?;
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

#[allow(dead_code)]
fn _keep_imports_used(_: InstalledProjectEntry, _: HashSet<String>, _: u64) {
    let _ = unix_now();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "milwhy_builds_{}_{}_{}",
            tag,
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, data) in entries {
            zip.start_file((*name).to_string(), options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn unsafe_paths_are_rejected() {
        for bad in [
            "../evil.jar",
            "/etc/passwd",
            "versions/x/y.json",
            "mods/../../x",
            "",
        ] {
            assert!(validate_rel_path(bad).is_err(), "{}", bad);
        }
        assert!(validate_rel_path("mods/sodium.jar").is_ok());
        assert!(validate_rel_path("config/sub/a.toml").is_ok());
    }

    #[test]
    fn mrpack_inspect_apply_export_roundtrip() {
        let dir = temp_dir("mrpack");
        let archive = dir.join("pack.mrpack");
        let index = serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.0.0",
            "name": "Test Pack",
            "dependencies": {"minecraft": "1.21.1", "fabric-loader": "0.16.0"},
            "files": []
        });
        let index_bytes = serde_json::to_vec(&index).unwrap();
        write_zip(
            &archive,
            &[
                ("modrinth.index.json", &index_bytes),
                ("overrides/config/test.toml", b"enabled=true"),
                ("client-overrides/config/extra.toml", b"x=1"),
            ],
        );
        let meta = inspect_pack(&archive).unwrap();
        assert_eq!(meta.kind, PackKind::Modrinth);
        assert_eq!(meta.mc_version, "1.21.1");
        assert_eq!(meta.loader, ModLoader::Fabric);
        assert_eq!(meta.loader_version, "0.16.0");
        assert_eq!(meta.name, "Test Pack");
        let inst = dir.join("instance");
        let applied = apply_pack(&archive, &meta, &inst, &|_, _, _| {}).unwrap();
        assert_eq!(applied.overrides_extracted, 2);
        assert_eq!(
            fs::read(inst.join("config/test.toml")).unwrap(),
            b"enabled=true"
        );
        assert_eq!(fs::read(inst.join("config/extra.toml")).unwrap(), b"x=1");

        let out = dir.join("exports");
        let exported = export_build_archive_to(
            &inst,
            &out,
            "Test Pack",
            "1.21.1",
            ModLoader::Fabric,
            "0.16.0",
        )
        .unwrap();
        let meta2 = inspect_pack(&exported).unwrap();
        assert_eq!(meta2.loader, ModLoader::Fabric);
        let inst2 = dir.join("instance2");
        let applied2 = apply_pack(&exported, &meta2, &inst2, &|_, _, _| {}).unwrap();
        assert_eq!(applied2.overrides_extracted, 2);
        assert_eq!(
            fs::read(inst2.join("config/test.toml")).unwrap(),
            b"enabled=true"
        );

        let evil = dir.join("evil.mrpack");
        write_zip(
            &evil,
            &[
                ("modrinth.index.json", &index_bytes),
                ("overrides/../evil.txt", b"bad"),
            ],
        );
        let evil_meta = inspect_pack(&evil).unwrap();
        assert!(apply_pack(&evil, &evil_meta, &dir.join("evil-inst"), &|_, _, _| {}).is_err());
        assert!(!dir.join("evil.txt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn curseforge_manifest_is_recognized() {
        let dir = temp_dir("cf");
        let archive = dir.join("cf.zip");
        let manifest = serde_json::json!({
            "manifestType": "minecraftModpack",
            "name": "CF Pack",
            "version": "2.0",
            "minecraft": {"version": "1.20.1", "modLoaders": [{"id": "forge-47.2.0", "primary": true}]},
            "overrides": "overrides",
            "files": [{"projectID": 123, "fileID": 456, "required": true}]
        });
        let bytes = serde_json::to_vec(&manifest).unwrap();
        write_zip(&archive, &[("manifest.json", &bytes)]);
        let meta = inspect_pack(&archive).unwrap();
        assert_eq!(meta.kind, PackKind::CurseForge);
        assert_eq!(meta.loader, ModLoader::Forge);
        assert_eq!(meta.loader_version, "47.2.0");
        assert_eq!(meta.files.len(), 1);
        assert_eq!(meta.files[0].project_id.as_deref(), Some("123"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn share_payload_roundtrip_configs_and_rejects_bad_format() {
        let dir = temp_dir("share");
        let inst = dir.join("a");
        fs::create_dir_all(inst.join("config")).unwrap();
        fs::write(inst.join("config/foo.toml"), b"foo=1").unwrap();
        fs::write(inst.join("options.txt"), b"lang:ru_ru\n").unwrap();
        let payload = build_share_payload(&inst, "Pack", "1.21.1", ModLoader::Vanilla, "");
        assert_eq!(payload.format, SHARE_FORMAT);
        assert_eq!(payload.config_files.len(), 2);
        let json = serde_json::to_string(&payload).unwrap();
        let parsed: SharePayload = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.config_files[0].data, b"lang:ru_ru\n");
        let target = dir.join("b");
        let summary = apply_share_payload(
            &target,
            &parsed,
            ModLoader::Vanilla,
            "1.21.1",
            &|_, _, _| {},
        )
        .unwrap();
        assert_eq!(summary.configs_written, 2);
        assert_eq!(fs::read(target.join("config/foo.toml")).unwrap(), b"foo=1");
        let mut bad = parsed;
        bad.format = "other".to_string();
        assert!(
            apply_share_payload(&target, &bad, ModLoader::Vanilla, "1.21.1", &|_, _, _| {})
                .is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshots_restore_mods_and_configs() {
        let dir = temp_dir("snapshot");
        let inst = dir.join("inst");
        fs::create_dir_all(inst.join("mods")).unwrap();
        fs::create_dir_all(inst.join("config")).unwrap();
        fs::create_dir_all(inst.join("saves/world")).unwrap();
        fs::write(inst.join("mods/a.jar"), b"jar-v1").unwrap();
        fs::write(inst.join("config/a.toml"), b"v1").unwrap();
        fs::write(inst.join("saves/world/level.dat"), b"world").unwrap();
        let root = dir.join("history");
        let (id, archive) = create_snapshot_in(&root, &inst, "Build").unwrap();
        assert!(!id.is_empty());
        assert_eq!(
            read_snapshot_entry(&archive, "mods/a.jar").unwrap(),
            b"jar-v1"
        );
        fs::write(inst.join("mods/a.jar"), b"broken").unwrap();
        fs::write(inst.join("mods/b.jar"), b"extra").unwrap();
        fs::remove_file(inst.join("config/a.toml")).unwrap();
        let restored = restore_snapshot_file(&archive, &inst).unwrap();
        assert_eq!(restored, 2);
        assert_eq!(fs::read(inst.join("mods/a.jar")).unwrap(), b"jar-v1");
        assert!(!inst.join("mods/b.jar").exists());
        assert_eq!(fs::read(inst.join("config/a.toml")).unwrap(), b"v1");
        assert_eq!(
            fs::read(inst.join("saves/world/level.dat")).unwrap(),
            b"world"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
