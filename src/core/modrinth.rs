use crate::core::mods::{
    installed_project_exists, load_installed_projects, record_installed_project,
    subdir_for_project_type, InstalledProjectEntry, InstalledProjects,
};
use crate::core::storage::mod_icons_cache_dir;
use serde::Deserialize;
use std::collections::HashSet;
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
    #[serde(alias = "id")]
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
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub dependencies: Vec<ModrinthDependency>,
    pub files: Vec<ModrinthFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModrinthDependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub dependency_type: String,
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

pub fn fetch_project(project_id: &str) -> Result<ModrinthProject, String> {
    let url = format!("{}/project/{}", MODRINTH_API, urlencode(project_id));
    let resp = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Modrinth project: {}", e))?;
    resp.into_json()
        .map_err(|e| format!("Modrinth project JSON: {}", e))
}

pub fn fetch_version(version_id: &str) -> Result<ModrinthVersion, String> {
    let url = format!("{}/version/{}", MODRINTH_API, urlencode(version_id));
    let resp = ureq::get(&url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("Modrinth version: {}", e))?;
    resp.into_json()
        .map_err(|e| format!("Modrinth version JSON: {}", e))
}

pub fn lookup_versions_by_sha1(
    hashes: &[String],
) -> Result<std::collections::HashMap<String, ModrinthVersion>, String> {
    if hashes.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let url = format!("{}/version_files", MODRINTH_API);
    let body = serde_json::json!({
        "hashes": hashes,
        "algorithm": "sha1",
    });
    let resp = ureq::post(&url)
        .set("User-Agent", USER_AGENT)
        .send_json(body)
        .map_err(|e| format!("Modrinth hash API: {}", e))?;
    resp.into_json()
        .map_err(|e| format!("Modrinth hash JSON: {}", e))
}

fn fetch_versions(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
) -> Result<Vec<ModrinthVersion>, String> {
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
    resp.into_json().map_err(|e| e.to_string())
}

pub fn latest_compatible_version(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
) -> Result<ModrinthVersion, String> {
    fetch_versions(project_id, project_type, loader, mc_version)?
        .into_iter()
        .next()
        .ok_or_else(|| "Нет совместимой версии для выбранной сборки/MC".to_string())
}

pub fn install_latest_compatible(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
) -> Result<String, String> {
    let project = fetch_project(project_id).unwrap_or_else(|_| ModrinthProject {
        project_id: project_id.to_string(),
        slug: String::new(),
        title: String::new(),
        description: String::new(),
        author: String::new(),
        downloads: 0,
        icon_url: None,
    });
    let mut installed = load_installed_projects(instance_dir);
    let mut visited = HashSet::new();
    install_project_tree(
        &project,
        project_type,
        loader,
        mc_version,
        instance_dir,
        &mut installed,
        &mut visited,
    )
}

fn install_project_tree(
    project: &ModrinthProject,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
    installed: &mut InstalledProjects,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    if !visited.insert(project.project_id.clone()) {
        return Ok(String::new());
    }
    let versions = fetch_versions(&project.project_id, project_type, loader, mc_version)?;
    let Some(best_ver) = versions.into_iter().next() else {
        return Err("Нет совместимой версии для выбранной сборки/MC".to_string());
    };
    install_resolved_version(
        project,
        &best_ver,
        project_type,
        loader,
        mc_version,
        instance_dir,
        installed,
        visited,
    )
}

fn install_resolved_version(
    project: &ModrinthProject,
    version: &ModrinthVersion,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
    installed: &mut InstalledProjects,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    if project_type == "mod" {
        for dependency in version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
        {
            install_dependency(
                dependency,
                project_type,
                loader,
                mc_version,
                instance_dir,
                installed,
                visited,
            )?;
        }
    }

    let file = version
        .files
        .iter()
        .find(|f| f.primary)
        .or_else(|| version.files.first())
        .ok_or_else(|| "В релизе нет файлов для скачивания".to_string())?;
    let filename = download_to_instance(&file.url, &file.filename, project_type, instance_dir)?;
    record_installed_project(
        instance_dir,
        installed,
        InstalledProjectEntry {
            project_id: project.project_id.clone(),
            filename: filename.clone(),
            slug: project.slug.clone(),
            title: project.title.clone(),
            project_type: project_type.to_string(),
            source: "modrinth".to_string(),
            version_id: if version.id.is_empty() {
                None
            } else {
                Some(version.id.clone())
            },
            version_number: if version.version_number.is_empty() {
                None
            } else {
                Some(version.version_number.clone())
            },
        },
    )?;
    Ok(filename)
}

fn install_dependency(
    dependency: &ModrinthDependency,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
    installed: &mut InstalledProjects,
    visited: &mut HashSet<String>,
) -> Result<(), String> {
    let mut pinned_version = None;
    let project_id = if let Some(pid) = dependency
        .project_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        pid.to_string()
    } else if let Some(version_id) = dependency
        .version_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        let version = fetch_version(version_id)?;
        if version.project_id.trim().is_empty() {
            return Ok(());
        }
        let pid = version.project_id.clone();
        pinned_version = Some(version);
        pid
    } else {
        return Ok(());
    };

    if visited.contains(&project_id) {
        return Ok(());
    }
    let project = fetch_project(&project_id).unwrap_or_else(|_| ModrinthProject {
        project_id: project_id.clone(),
        slug: String::new(),
        title: String::new(),
        description: String::new(),
        author: String::new(),
        downloads: 0,
        icon_url: None,
    });
    if installed_project_exists(
        instance_dir,
        installed,
        &super::mods::scan_mods(instance_dir),
        &project_id,
        &project.slug,
        &project.title,
    ) {
        visited.insert(project_id);
        return Ok(());
    }

    if let Some(version) = pinned_version {
        visited.insert(project_id);
        install_resolved_version(
            &project,
            &version,
            project_type,
            loader,
            mc_version,
            instance_dir,
            installed,
            visited,
        )?;
        Ok(())
    } else {
        install_project_tree(
            &project,
            project_type,
            loader,
            mc_version,
            instance_dir,
            installed,
            visited,
        )?;
        Ok(())
    }
}

fn is_trusted_download_url(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    host == "cdn.modrinth.com"
        || host == "edge.forgecdn.net"
        || host == "mediafilez.forgecdn.net"
        || host.ends_with(".forgecdn.net")
        || host.ends_with(".modrinth.com")
}

pub fn download_to_instance(
    url: &str,
    filename: &str,
    project_type: &str,
    instance_dir: &Path,
) -> Result<String, String> {
    if filename.is_empty() || filename.starts_with('.') || filename.contains(['/', '\\', ':']) {
        return Err(format!("Недопустимое имя файла: {}", filename));
    }
    if !is_trusted_download_url(url) {
        return Err("Недоверенный источник загрузки мода".to_string());
    }
    let subdir = subdir_for_project_type(project_type);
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

pub fn fetch_project_icon_rgba(
    project_id: &str,
    icon_url: &str,
) -> Result<(usize, usize, Vec<u8>), String> {
    let cache = mod_icons_cache_dir();
    let _ = fs::create_dir_all(&cache);
    let cached = cache.join(format!("{}.png", project_id));
    let img = match fs::read(&cached)
        .ok()
        .and_then(|b| image::load_from_memory(&b).ok())
    {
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
            let res =
                download_to_instance("http://127.0.0.1:1/", bad, "mod", Path::new("/nonexistent"));
            assert!(res.unwrap_err().contains("Недопустимое"), "{bad}");
        }
    }

    #[test]
    #[ignore]
    fn live_popular_icons_load() {
        let hits = search_projects("", "mod", None, None, 24).unwrap().hits;
        let failed: Vec<_> = hits
            .iter()
            .filter_map(|h| h.icon_url.as_deref())
            .filter_map(|u| {
                let mut buf = Vec::new();
                ureq::get(u)
                    .call()
                    .ok()?
                    .into_reader()
                    .read_to_end(&mut buf)
                    .ok()?;
                image::load_from_memory(&buf)
                    .err()
                    .map(|e| format!("{u}: {e}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
    }
}
