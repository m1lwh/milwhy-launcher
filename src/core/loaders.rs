use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct LoaderCatalogEntry {
    pub mc_version: String,
    pub loader_version: String,
    pub stable: bool,
    pub badge: String,
    pub extra: String,
}

#[derive(Deserialize)]
struct MetaGameEntry {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Deserialize)]
struct QuiltLoaderEntry {
    loader: QuiltLoaderInfo,
}

#[derive(Deserialize)]
struct QuiltLoaderInfo {
    version: String,
    #[serde(default)]
    stable: bool,
}

#[derive(Deserialize)]
struct ForgePromosResp {
    promos: HashMap<String, String>,
}

#[derive(Deserialize)]
struct NeoForgeVersionsResp {
    versions: Vec<String>,
}

#[derive(Deserialize)]
struct OptiFineEntry {
    mcversion: String,
    #[serde(rename = "type")]
    of_type: String,
    patch: String,
    #[serde(default)]
    filename: String,
    #[serde(default)]
    forge: String,
}

pub fn fetch_fabric_games() -> Result<Vec<LoaderCatalogEntry>, String> {
    let resp = ureq::get("https://meta.fabricmc.net/v2/versions/game")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Fabric API: {}", e))?;
    let list: Vec<MetaGameEntry> = resp.into_json().map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .map(|g| LoaderCatalogEntry {
            mc_version: g.version,
            loader_version: String::new(),
            stable: g.stable,
            badge: if g.stable {
                "STABLE".into()
            } else {
                "SNAP".into()
            },
            extra: String::new(),
        })
        .collect())
}

pub fn fetch_quilt_games() -> Result<Vec<LoaderCatalogEntry>, String> {
    let resp = ureq::get("https://meta.quiltmc.org/v3/versions/game")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Quilt API: {}", e))?;
    let list: Vec<MetaGameEntry> = resp.into_json().map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .map(|g| LoaderCatalogEntry {
            mc_version: g.version,
            loader_version: String::new(),
            stable: g.stable,
            badge: if g.stable {
                "STABLE".into()
            } else {
                "SNAP".into()
            },
            extra: String::new(),
        })
        .collect())
}

pub fn fetch_quilt_loaders_for_game(mc_version: &str) -> Result<Vec<String>, String> {
    let url = format!("https://meta.quiltmc.org/v3/versions/loader/{}", mc_version);
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Quilt Loader API: {}", e))?;
    let entries: Vec<QuiltLoaderEntry> = resp.into_json().map_err(|e| e.to_string())?;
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
        return Err(format!("Нет Quilt Loader для {}", mc_version));
    }
    versions.truncate(20);
    Ok(versions)
}

pub fn install_quilt_profile(
    game_dir: &Path,
    mc_version: &str,
    loader_version: &str,
    custom_id: Option<&str>,
) -> Result<String, String> {
    let clean_loader = loader_version
        .split_whitespace()
        .next()
        .unwrap_or(loader_version);
    let url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
        mc_version, clean_loader
    );
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Quilt profile: {}", e))?;
    let mut val: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let id = custom_id
        .map(str::to_string)
        .unwrap_or_else(|| format!("Quilt {}", mc_version));
    val["id"] = serde_json::Value::String(id.clone());
    if val.get("type").is_none() {
        val["type"] = serde_json::Value::String("modified".to_string());
    }
    let dir = game_dir.join("versions").join(&id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec_pretty(&val).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("{}.json", id)), data).map_err(|e| e.to_string())?;
    Ok(id)
}

pub fn fetch_forge_catalog() -> Result<Vec<LoaderCatalogEntry>, String> {
    let resp =
        ureq::get("https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json")
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
            .map_err(|e| format!("Forge API: {}", e))?;
    let data: ForgePromosResp = resp.into_json().map_err(|e| e.to_string())?;

    let mut by_mc: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    for (k, v) in data.promos {
        if let Some(mc) = k.strip_suffix("-recommended") {
            by_mc.entry(mc.to_string()).or_default().0 = Some(v);
        } else if let Some(mc) = k.strip_suffix("-latest") {
            by_mc.entry(mc.to_string()).or_default().1 = Some(v);
        }
    }

    let mut entries: Vec<LoaderCatalogEntry> = by_mc
        .into_iter()
        .map(|(mc, (rec, lat))| {
            let (loader_ver, stable, badge) = if let Some(r) = rec {
                (r, true, "REC".to_string())
            } else {
                (lat.unwrap_or_default(), false, "LATEST".to_string())
            };
            LoaderCatalogEntry {
                mc_version: mc,
                loader_version: loader_ver,
                stable,
                badge,
                extra: String::new(),
            }
        })
        .collect();

    entries.sort_by(|a, b| compare_mc_versions_desc(&a.mc_version, &b.mc_version));
    Ok(entries)
}

pub fn fetch_neoforge_catalog() -> Result<Vec<LoaderCatalogEntry>, String> {
    let resp =
        ureq::get("https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge")
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
            .map_err(|e| format!("NeoForge API: {}", e))?;
    let data: NeoForgeVersionsResp = resp.into_json().map_err(|e| e.to_string())?;

    let mut entries: Vec<LoaderCatalogEntry> = data
        .versions
        .into_iter()
        .rev()
        .map(|ver| {
            let stable = !ver.contains("beta") && !ver.contains("alpha");
            let mc = infer_mc_from_neoforge(&ver);
            LoaderCatalogEntry {
                mc_version: mc,
                loader_version: ver,
                stable,
                badge: if stable {
                    "STABLE".into()
                } else {
                    "BETA".into()
                },
                extra: String::new(),
            }
        })
        .collect();
    entries.truncate(300);
    Ok(entries)
}

pub fn fetch_optifine_catalog() -> Result<Vec<LoaderCatalogEntry>, String> {
    let resp = ureq::get("https://bmclapi2.bangbang93.com/optifine/versionList")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("OptiFine API: {}", e))?;
    let list: Vec<OptiFineEntry> = resp.into_json().map_err(|e| e.to_string())?;
    let mut entries: Vec<LoaderCatalogEntry> = list
        .into_iter()
        .map(|e| {
            let stable = !e.patch.to_lowercase().contains("pre");
            LoaderCatalogEntry {
                mc_version: e.mcversion,
                loader_version: format!("{} {}", e.of_type, e.patch),
                stable,
                badge: if stable { "HD_U".into() } else { "PRE".into() },
                extra: if e.filename.is_empty() {
                    e.forge
                } else {
                    e.filename
                },
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        compare_mc_versions_desc(&a.mc_version, &b.mc_version)
            .then_with(|| b.loader_version.cmp(&a.loader_version))
    });
    Ok(entries)
}

fn ensure_launcher_profiles_json(game_dir: &Path) {
    let p = game_dir.join("launcher_profiles.json");
    if !p.is_file() {
        let _ = fs::create_dir_all(game_dir);
        let _ = fs::write(&p, r#"{"profiles":{},"selectedProfile":""}"#);
    }
}

pub fn install_optifine_via_bmcl(
    game_dir: &Path,
    java_bin: &Path,
    mc_version: &str,
    of_type: &str,
    patch: &str,
) -> Result<String, String> {
    let url = format!(
        "https://bmclapi2.bangbang93.com/optifine/{}/{}/{}",
        mc_version, of_type, patch
    );
    let tmp_jar = game_dir
        .join("downloads")
        .join(format!("OptiFine_{}_{}_{}.jar", mc_version, of_type, patch));
    download_to_file(&url, &tmp_jar)?;
    let _ = Command::new(java_bin)
        .arg("-jar")
        .arg(&tmp_jar)
        .current_dir(game_dir)
        .spawn()
        .map_err(|e| format!("Не удалось запустить установщик OptiFine: {}", e))?;
    Ok(format!("{}-OptiFine_{}_{}", mc_version, of_type, patch))
}

pub fn find_forge_version_for_mc(mc_version: &str) -> Result<String, String> {
    let list = fetch_forge_catalog()?;
    list.into_iter()
        .find(|e| e.mc_version == mc_version)
        .map(|e| e.loader_version)
        .ok_or_else(|| format!("Forge не найден для Minecraft {}", mc_version))
}

pub fn find_neoforge_version_for_mc(mc_version: &str) -> Result<String, String> {
    let list = fetch_neoforge_catalog()?;
    list.into_iter()
        .find(|e| e.mc_version == mc_version)
        .map(|e| e.loader_version)
        .ok_or_else(|| format!("NeoForge не найден для Minecraft {}", mc_version))
}

pub fn install_forge_via_installer(
    game_dir: &Path,
    java_bin: &Path,
    mc_version: &str,
    forge_version: &str,
) -> Result<String, String> {
    ensure_launcher_profiles_json(game_dir);
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{mc}-{fv}/forge-{mc}-{fv}-installer.jar",
        mc = mc_version,
        fv = forge_version
    );
    let tmp_jar = game_dir.join("downloads").join(format!(
        "forge-{}-{}-installer.jar",
        mc_version, forge_version
    ));
    download_to_file(&url, &tmp_jar)?;
    run_java_installer(java_bin, &tmp_jar, game_dir)?;
    Ok(format!("{}-forge-{}", mc_version, forge_version))
}

pub fn install_neoforge_via_installer(
    game_dir: &Path,
    java_bin: &Path,
    neoforge_version: &str,
) -> Result<String, String> {
    ensure_launcher_profiles_json(game_dir);
    let url = format!(
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar",
        v = neoforge_version
    );
    let tmp_jar = game_dir
        .join("downloads")
        .join(format!("neoforge-{}-installer.jar", neoforge_version));
    download_to_file(&url, &tmp_jar)?;
    run_java_installer(java_bin, &tmp_jar, game_dir)?;
    Ok(format!("neoforge-{}", neoforge_version))
}

pub fn create_profile_alias(
    game_dir: &Path,
    source_id: &str,
    custom_id: &str,
) -> Result<String, String> {
    let custom_id = custom_id.trim();
    if custom_id.is_empty() || custom_id == source_id {
        return Ok(source_id.to_string());
    }
    let dir = game_dir.join("versions").join(custom_id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let wrapper = serde_json::json!({
        "id": custom_id,
        "inheritsFrom": source_id,
        "type": "modified",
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

fn download_to_file(url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let resp = ureq::get(url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Ошибка загрузки установщика: {}", e))?;
    let mut reader = resp.into_reader();
    let mut out = fs::File::create(dest).map_err(|e| e.to_string())?;
    io::copy(&mut reader, &mut out).map_err(|e| e.to_string())?;
    Ok(())
}

fn run_java_installer(
    java_bin: &Path,
    installer_jar: &Path,
    game_dir: &Path,
) -> Result<(), String> {
    let output = Command::new(java_bin)
        .arg("-jar")
        .arg(installer_jar)
        .arg("--installClient")
        .arg(game_dir)
        .current_dir(game_dir)
        .output()
        .map_err(|e| format!("Не удалось запустить установщик Java: {}", e))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let out = String::from_utf8_lossy(&output.stdout);
        let msg = if err.trim().is_empty() { out } else { err };
        return Err(format!(
            "Установщик завершился с ошибкой ({:?}): {}",
            output.status.code(),
            msg.chars().take(260).collect::<String>()
        ));
    }
    Ok(())
}

fn infer_mc_from_neoforge(nf_ver: &str) -> String {
    let clean = nf_ver.split('-').next().unwrap_or(nf_ver);
    let parts: Vec<&str> = clean.split('.').collect();
    if parts.len() >= 2 {
        if let Ok(major) = parts[0].parse::<u32>() {
            if major >= 26 {
                return format!("{}.{}", parts[0], parts[1]);
            }
            if parts.len() >= 3 {
                if parts[1] == "0" {
                    return format!("1.{}", major);
                }
                return format!("1.{}.{}", major, parts[1]);
            }
        }
    }
    nf_ver.to_string()
}

fn compare_mc_versions_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u32> {
        s.split('.')
            .map(|p| {
                p.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
            })
            .map(|num| num.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let pa = parse(a);
    let pb = parse(b);
    for (x, y) in pa.iter().zip(pb.iter()) {
        match y.cmp(x) {
            std::cmp::Ordering::Equal => continue,
            ord => return ord,
        }
    }
    pb.len().cmp(&pa.len()).then_with(|| b.cmp(a))
}
