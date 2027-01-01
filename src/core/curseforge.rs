use crate::core::modrinth::{download_to_instance, urlencode, ModrinthProject, USER_AGENT};
use crate::core::mods::{
    installed_project_exists, load_installed_projects, record_installed_project,
    InstalledProjectEntry, InstalledProjects,
};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

const CURSEFORGE_API: &str = "https://api.curse.tools/v1";
const MINECRAFT_GAME_ID: u32 = 432;

#[derive(Deserialize)]
struct CfResponse<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
struct CfSingleResponse<T> {
    data: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
    #[serde(default)]
    class_id: u32,
    name: String,
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: f64,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    logo: Option<CfLogo>,
}

#[derive(Deserialize)]
struct CfAuthor {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfLogo {
    thumbnail_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    id: u64,
    file_name: String,
    file_date: String,
    #[serde(default)]
    display_name: String,
    download_url: Option<String>,
    #[serde(default)]
    dependencies: Vec<CfDependency>,
}

#[derive(Debug, Clone)]
pub struct ResolvedFile {
    pub project_id: String,
    pub file_id: String,
    pub file_name: String,
    pub display_name: String,
    pub download_url: Option<String>,
    pub project_type: String,
    pub title: String,
    pub slug: String,
}

fn project_type_for_class(class_id: u32) -> &'static str {
    match class_id {
        12 => "resourcepack",
        6552 => "shader",
        _ => "mod",
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfDependency {
    mod_id: u64,
    #[serde(default)]
    relation_type: u32,
}

impl From<CfMod> for ModrinthProject {
    fn from(m: CfMod) -> Self {
        ModrinthProject {
            project_id: m.id.to_string(),
            slug: m.slug,
            title: m.name,
            description: m.summary,
            author: m
                .authors
                .into_iter()
                .next()
                .map(|a| a.name)
                .unwrap_or_default(),
            downloads: m.download_count as u64,
            icon_url: m.logo.and_then(|l| l.thumbnail_url),
        }
    }
}

fn build_filter(project_type: &str, loader: Option<&str>, mc_version: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(mv) = mc_version.filter(|s| !s.is_empty() && *s != "any") {
        out.push_str(&format!("&gameVersion={}", urlencode(mv)));
    }
    let loader_type = match loader {
        Some("forge") => 1,
        Some("fabric" | "optifine") => 4,
        Some("quilt") => 5,
        Some("neoforge") => 6,
        _ => return out,
    };
    if project_type == "mod" {
        out.push_str(&format!("&modLoaderType={}", loader_type));
    }
    out
}

fn get<T: for<'de> Deserialize<'de>>(path: &str) -> Result<Vec<T>, String> {
    ureq::get(&format!("{}{}", CURSEFORGE_API, path))
        .timeout(Duration::from_secs(30))
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("CurseForge API: {}", e))?
        .into_json::<CfResponse<T>>()
        .map(|r| r.data)
        .map_err(|e| format!("CurseForge JSON: {}", e))
}

fn get_one<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    ureq::get(&format!("{}{}", CURSEFORGE_API, path))
        .timeout(Duration::from_secs(30))
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|e| format!("CurseForge API: {}", e))?
        .into_json::<CfSingleResponse<T>>()
        .map(|r| r.data)
        .map_err(|e| format!("CurseForge JSON: {}", e))
}

pub fn search_projects(
    query: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    limit: usize,
) -> Result<Vec<ModrinthProject>, String> {
    let class_id = match project_type {
        "resourcepack" => 12,
        "shader" => 6552,
        _ => 6,
    };
    let mods: Vec<CfMod> = get(&format!(
        "/mods/search?gameId={}&classId={}&searchFilter={}&sortField=2&sortOrder=desc&pageSize={}{}",
        MINECRAFT_GAME_ID,
        class_id,
        urlencode(query),
        limit,
        build_filter(project_type, loader, mc_version)
    ))?;
    Ok(mods.into_iter().map(Into::into).collect())
}

pub fn resolve_file(project_id: &str, file_id: &str) -> Result<ResolvedFile, String> {
    let meta = get_one::<CfMod>(&format!("/mods/{}", project_id))?;
    let file = get_one::<CfFile>(&format!("/mods/{}/files/{}", project_id, file_id))?;
    let ptype = project_type_for_class(meta.class_id).to_string();
    let display_name = if file.display_name.trim().is_empty() {
        file.file_name.clone()
    } else {
        file.display_name
    };
    Ok(ResolvedFile {
        project_id: project_id.to_string(),
        file_id: file.id.to_string(),
        file_name: file.file_name,
        display_name,
        download_url: file.download_url,
        project_type: ptype,
        title: meta.name,
        slug: meta.slug,
    })
}

pub fn latest_compatible_file(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
) -> Result<ResolvedFile, String> {
    let meta = get_one::<CfMod>(&format!("/mods/{}", project_id)).ok();
    let files: Vec<CfFile> = get(&format!(
        "/mods/{}/files?pageSize=50{}",
        project_id,
        build_filter(project_type, loader, mc_version)
    ))?;
    let file = files
        .into_iter()
        .max_by(|a, b| a.file_date.cmp(&b.file_date).then_with(|| a.id.cmp(&b.id)))
        .ok_or_else(|| "Нет совместимой версии для выбранной сборки/MC".to_string())?;
    Ok(ResolvedFile {
        project_id: project_id.to_string(),
        file_id: file.id.to_string(),
        file_name: file.file_name,
        display_name: if file.display_name.trim().is_empty() {
            "Новая версия".to_string()
        } else {
            file.display_name
        },
        download_url: file.download_url,
        project_type: project_type.to_string(),
        title: meta.as_ref().map(|m| m.name.clone()).unwrap_or_default(),
        slug: meta.map(|m| m.slug).unwrap_or_default(),
    })
}

pub fn install_latest_compatible(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
) -> Result<String, String> {
    let mut installed = load_installed_projects(instance_dir);
    let mut visited = HashSet::new();
    install_mod_tree(
        project_id,
        project_type,
        loader,
        mc_version,
        instance_dir,
        &mut installed,
        &mut visited,
    )
}

fn install_mod_tree(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
    installed: &mut InstalledProjects,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    if !visited.insert(project_id.to_string()) {
        return Ok(String::new());
    }
    let meta = get_one::<CfMod>(&format!("/mods/{}", project_id)).ok();
    let files: Vec<CfFile> = get(&format!(
        "/mods/{}/files?pageSize=50{}",
        project_id,
        build_filter(project_type, loader, mc_version)
    ))?;
    let file = files
        .into_iter()
        .max_by(|a, b| a.file_date.cmp(&b.file_date).then_with(|| a.id.cmp(&b.id)))
        .ok_or_else(|| "Нет совместимой версии для выбранной сборки/MC".to_string())?;
    let file_id = file.id.to_string();

    if project_type == "mod" {
        for dependency in file.dependencies.iter().filter(|d| d.relation_type == 3) {
            let dep_id = dependency.mod_id.to_string();
            if visited.contains(&dep_id) {
                continue;
            }
            let dep_name = get_one::<CfMod>(&format!("/mods/{}", dep_id)).ok();
            let (dep_slug, dep_title) = dep_name
                .as_ref()
                .map(|m| (m.slug.as_str(), m.name.as_str()))
                .unwrap_or(("", ""));
            if installed_project_exists(
                instance_dir,
                installed,
                &super::mods::scan_mods(instance_dir),
                &dep_id,
                dep_slug,
                dep_title,
            ) {
                visited.insert(dep_id);
                continue;
            }
            install_mod_tree(
                &dep_id,
                project_type,
                loader,
                mc_version,
                instance_dir,
                installed,
                visited,
            )
            .map_err(|e| format!("Не удалось установить зависимость {}: {}", dep_id, e))?;
        }
    }

    let url = file.download_url.clone().ok_or_else(|| {
        "Автор запретил скачивать этот мод через лаунчеры. Скачайте его на curseforge.com"
            .to_string()
    })?;
    if !is_curseforge_cdn(&url) {
        return Err(format!("Неизвестный адрес загрузки CurseForge: {}", url));
    }
    let filename = download_to_instance(&url, &file.file_name, project_type, instance_dir)?;
    let (slug, title) = meta
        .as_ref()
        .map(|m| (m.slug.clone(), m.name.clone()))
        .unwrap_or_default();
    record_installed_project(
        instance_dir,
        installed,
        InstalledProjectEntry {
            project_id: project_id.to_string(),
            filename: filename.clone(),
            slug,
            title,
            project_type: project_type.to_string(),
            source: "curseforge".to_string(),
            version_id: Some(file_id.to_string()),
            version_number: Some(file.display_name.clone()),
        },
    )?;
    Ok(filename)
}

fn is_curseforge_cdn(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|r| r.split('/').next())
        .is_some_and(|host| host.ends_with(".forgecdn.net"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_the_build() {
        assert_eq!(
            build_filter("mod", Some("fabric"), Some("26.4")),
            "&gameVersion=26.4&modLoaderType=4"
        );
        assert_eq!(
            build_filter("shader", Some("fabric"), Some("26.4")),
            "&gameVersion=26.4"
        );
        assert_eq!(build_filter("mod", None, None), "");
    }

    #[test]
    fn only_the_official_cdn_is_trusted() {
        assert!(is_curseforge_cdn(
            "https://edge.forgecdn.net/files/1/2/a.jar"
        ));
        for bad in [
            "http://edge.forgecdn.net/a.jar",
            "https://evil.com/edge.forgecdn.net/a.jar",
            "https://edge.forgecdn.net.evil.com/a.jar",
            "https://edge.forgecdn.net@evil.com/a.jar",
        ] {
            assert!(!is_curseforge_cdn(bad), "{bad}");
        }
    }

    #[test]
    #[ignore]
    fn live_search_and_install() {
        let hits = search_projects("sodium", "mod", Some("fabric"), Some("26.4"), 5).unwrap();
        let sodium = hits.iter().find(|h| h.slug == "sodium").unwrap();
        assert!(sodium.icon_url.is_some());
        let dir = std::env::temp_dir().join(format!("milwhy_cf_{}", std::process::id()));
        let name = install_latest_compatible(
            &sodium.project_id,
            "mod",
            Some("fabric"),
            Some("26.4"),
            &dir,
        )
        .unwrap();
        let jar = std::fs::read(dir.join("mods").join(&name)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(jar.starts_with(b"PK"), "{name}");
    }
}
