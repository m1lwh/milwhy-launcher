use crate::core::modrinth::{download_to_instance, urlencode, ModrinthProject, USER_AGENT};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

// shortcut: community proxy of the official API, which needs a personal key;
// switch to https://api.curseforge.com/v1 + `x-api-key` once the project has one.
const CURSEFORGE_API: &str = "https://api.curse.tools/v1";
const MINECRAFT_GAME_ID: u32 = 432;

#[derive(Deserialize)]
struct CfResponse<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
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
    file_name: String,
    file_date: String,
    /// `null` when the author forbids downloads outside curseforge.com.
    download_url: Option<String>,
}

impl From<CfMod> for ModrinthProject {
    fn from(m: CfMod) -> Self {
        ModrinthProject {
            project_id: m.id.to_string(),
            slug: m.slug,
            title: m.name,
            description: m.summary,
            author: m.authors.into_iter().next().map(|a| a.name).unwrap_or_default(),
            downloads: m.download_count as u64,
            icon_url: m.logo.and_then(|l| l.thumbnail_url),
        }
    }
}

/// `&gameVersion=..&modLoaderType=..` for the selected build.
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
    // sortField=2 is popularity.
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

pub fn install_latest_compatible(
    project_id: &str,
    project_type: &str,
    loader: Option<&str>,
    mc_version: Option<&str>,
    instance_dir: &Path,
) -> Result<String, String> {
    let files: Vec<CfFile> = get(&format!(
        "/mods/{}/files?pageSize=50{}",
        project_id,
        build_filter(project_type, loader, mc_version)
    ))?;
    let file = files
        .into_iter()
        .max_by(|a, b| a.file_date.cmp(&b.file_date))
        .ok_or_else(|| "Нет совместимой версии для выбранной сборки/MC".to_string())?;
    let url = file.download_url.ok_or_else(|| {
        "Автор запретил скачивать этот мод через лаунчеры. Скачайте его на curseforge.com".to_string()
    })?;
    if !is_curseforge_cdn(&url) {
        return Err(format!("Неизвестный адрес загрузки CurseForge: {}", url));
    }
    download_to_instance(&url, &file.file_name, project_type, instance_dir)
}

/// The API answer comes through a proxy, so only the official CDN may serve jars.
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
        assert_eq!(build_filter("shader", Some("fabric"), Some("26.4")), "&gameVersion=26.4");
        assert_eq!(build_filter("mod", None, None), "");
    }

    #[test]
    fn only_the_official_cdn_is_trusted() {
        assert!(is_curseforge_cdn("https://edge.forgecdn.net/files/1/2/a.jar"));
        for bad in [
            "http://edge.forgecdn.net/a.jar",
            "https://evil.com/edge.forgecdn.net/a.jar",
            "https://edge.forgecdn.net.evil.com/a.jar",
            "https://edge.forgecdn.net@evil.com/a.jar",
        ] {
            assert!(!is_curseforge_cdn(bad), "{bad}");
        }
    }

    /// Network check: `cargo test -- --ignored curseforge`.
    #[test]
    #[ignore]
    fn live_search_and_install() {
        let hits = search_projects("sodium", "mod", Some("fabric"), Some("26.4"), 5).unwrap();
        let sodium = hits.iter().find(|h| h.slug == "sodium").unwrap();
        assert!(sodium.icon_url.is_some());
        let dir = std::env::temp_dir().join(format!("milwhy_cf_{}", std::process::id()));
        let name = install_latest_compatible(
            &sodium.project_id, "mod", Some("fabric"), Some("26.4"), &dir,
        )
        .unwrap();
        let jar = std::fs::read(dir.join("mods").join(&name)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(jar.starts_with(b"PK"), "{name}");
    }
}
