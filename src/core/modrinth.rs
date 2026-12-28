use crate::core::storage::mod_icons_cache_dir;
use serde::Deserialize;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
pub const USER_AGENT: &str = "MilwhyLauncher/0.1 (milwhy-launcher)";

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
    download_to_instance(&file.url, &file.filename, project_type, instance_dir)
}

/// Saves a mod, resource pack or shader into its folder of the build.
pub fn download_to_instance(
    url: &str,
    filename: &str,
    project_type: &str,
    instance_dir: &Path,
) -> Result<String, String> {
    // The name comes from the network: keep it inside the target folder.
    if filename.is_empty() || filename.starts_with('.') || filename.contains(['/', '\\', ':']) {
        return Err(format!("Недопустимое имя файла: {}", filename));
    }
    let subdir = match project_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        _ => "mods",
    };
    let target_dir = instance_dir.join(subdir);
    fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
    let dest: PathBuf = target_dir.join(filename);
    let tmp = dest.with_extension("part");

    let dl = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Ошибка загрузки {}: {}", filename, e))?;
    let mut reader = dl.into_reader();
    let mut out = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    io::copy(&mut reader, &mut out).map_err(|e| e.to_string())?;
    drop(out);
    fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
    Ok(filename.to_string())
}

pub fn fetch_project_icon_rgba(project_id: &str, icon_url: &str) -> Result<(usize, usize, Vec<u8>), String> {
    let cache = mod_icons_cache_dir();
    let _ = fs::create_dir_all(&cache);
    let cached = cache.join(format!("{}.png", project_id));
    let img = match fs::read(&cached).ok().and_then(|b| image::load_from_memory(&b).ok()) {
        Some(img) => img,
        None => {
            let resp = ureq::get(icon_url)
                .set("User-Agent", USER_AGENT)
                .call()
                .map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            resp.into_reader()
                .take(4 * 1024 * 1024)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            let img = image::load_from_memory(&buf).map_err(|e| e.to_string())?;
            let _ = fs::write(&cached, &buf);
            img
        }
    };
    let img = img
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

pub fn urlencode(s: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Modrinth serves most icons as WebP, CurseForge also has JPEG and GIF.
    #[test]
    fn icon_formats_of_both_sites_are_decoded() {
        use image::ImageFormat::{Gif, Jpeg, Png, WebP};
        for fmt in [Png, Jpeg, WebP, Gif] {
            assert!(fmt.reading_enabled(), "{fmt:?}");
        }
    }

    #[test]
    fn file_names_cannot_escape_the_mods_folder() {
        for bad in ["", "../a.jar", "a/b.jar", "..\\a.jar", "C:a.jar", ".."] {
            let res = download_to_instance("http://127.0.0.1:1/", bad, "mod", Path::new("/nonexistent"));
            assert!(res.unwrap_err().contains("Недопустимое"), "{bad}");
        }
    }

    /// Network check: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_popular_icons_load() {
        let hits = search_projects("", "mod", None, None, 24).unwrap().hits;
        let failed: Vec<_> = hits
            .iter()
            .filter_map(|h| h.icon_url.as_deref())
            .filter_map(|u| {
                let mut buf = Vec::new();
                ureq::get(u).call().ok()?.into_reader().read_to_end(&mut buf).ok()?;
                image::load_from_memory(&buf).err().map(|e| format!("{u}: {e}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
    }
}
