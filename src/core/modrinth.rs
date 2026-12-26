use crate::core::storage::mod_icons_cache_dir;
use serde::Deserialize;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const USER_AGENT: &str = "MilwhyLauncher/0.1 (milwhy-launcher)";

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthSearchResponse {
    pub hits: Vec<ModrinthProject>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthProject {
    pub project_id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthVersion {
    pub files: Vec<ModrinthFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
}

pub fn search_projects(
    query: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    limit: usize,
) -> Result<ModrinthSearchResponse, String> {
    let mut facets: Vec<Vec<String>> = vec![vec![format!("project_type:{}", project_type)]];
    if project_type == "mod" {
        if let Some(l) = loader.filter(|s| !s.is_empty() && *s != "vanilla" && *s != "any") {
            let api_loader = if l == "optifine" { "fabric" } else { l };
            facets.push(vec![format!("categories:{}", api_loader)]);
        }
    }
    if let Some(mv) = mc_version.filter(|s| !s.is_empty() && *s != "any") {
        facets.push(vec![format!("versions:{}", mv)]);
    }
    let facets_json = serde_json::to_string(&facets).unwrap_or_else(|_| "[]".to_string());

    let url = format!(
        "{}/search?query={}&facets={}&limit={}&index=relevance",
        MODRINTH_API,
        urlencode(query),
        urlencode(&facets_json),
        limit
    );
    let resp = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Modrinth API: {}", e))?;
    resp.into_json()
        .map_err(|e| format!("Modrinth JSON: {}", e))
}

pub fn install_latest_compatible(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
) -> Result<String, String> {
    let mut params: Vec<String> = Vec::new();
    if project_type == "mod" {
        if let Some(l) = loader.filter(|s| !s.is_empty() && *s != "vanilla" && *s != "any") {
            let loaders_json = serde_json::to_string(&vec![l]).unwrap_or_default();
            params.push(format!("loaders={}", urlencode(&loaders_json)));
        }
    }
    if let Some(mv) = mc_version.filter(|s| !s.is_empty() && *s != "any") {
        let gv_json = serde_json::to_string(&vec![mv]).unwrap_or_default();
        params.push(format!("game_versions={}", urlencode(&gv_json)));
    }
    let qs = if params.is_empty() {
        String::new()
    } else {
        format!("?{}", params.join("&"))
    };
    let url = format!("{}/project/{}/version{}", MODRINTH_API, project_id, qs);

    let resp = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Modrinth versions: {}", e))?;
    let versions: Vec<ModrinthVersion> = resp.into_json().map_err(|e| e.to_string())?;
    let Some(best_ver) = versions.into_iter().next() else {
        return Err("Нет совместимой версии для выбранной сборки/MC".to_string());
    };
    let file = best_ver
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| best_ver.files.first())
        .ok_or_else(|| "В релизе нет файлов для скачивания".to_string())?;

    let subdir = match project_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    };
    let target_dir = instance_dir.join(subdir);
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
    let dest: PathBuf = target_dir.join(&file.filename);
    let tmp = dest.with_extension("part");

    let dl = ureq::get(&file.url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Ошибка загрузки {}: {}", file.filename, e))?;
    let mut reader = dl.into_reader();
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    io::copy(&mut reader, &mut out).map_err(|e| e.to_string())?;
    drop(out);
    fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(file.filename.clone())
}

pub fn fetch_project_icon_rgba(project_id: &str, icon_url: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let cache = mod_icons_cache_dir();
    let _ = fs::create_dir_all(&cache);
    let cached = cache.join(format!("{}.png", project_id));
    let bytes = if cached.is_file() {
        fs::read(&cached).map_err(|e| e.to_string())?
    } else {
        let resp = ureq::get(icon_url)
            .set("User-Agent", USER_AGENT)
            .call()
            .map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        resp.into_reader()
            .take(512 * 1024)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if !buf.is_empty() {
            let _ = fs::write(&cached, &buf);
        }
        buf
    };
    let img = image::load_from_memory(&bytes)
        .map_err(|e| e.to_string())?
        .resize_exact(48, 48, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Ok((48, 48, img.into_raw()))
}

pub fn format_downloads(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1_000.0)
    } else {
        format!("{}", n)
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}
