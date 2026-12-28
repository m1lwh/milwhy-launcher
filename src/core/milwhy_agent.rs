//! Embedded Java agent and resource pack for Milwhy accounts.
//!
//! The agent augments authlib session profiles with signed Milwhy textures in
//! multiplayer and lone worlds, and prepends the Milwhy glyph to TAB names.
use crate::core::storage::data_dir;
use crate::models::profile::ProfileOverrides;
use crate::models::version::{ModLoader, VersionJson};
use std::fs;
use std::path::{Path, PathBuf};

const AGENT_JAR: &[u8] = include_bytes!("../../assets/milwhy-agent.jar");
const ICON_PNG: &[u8] = include_bytes!("../../assets/milwhy_icon.png");

pub fn ensure_agent() -> Result<PathBuf, String> {
    let path = data_dir().join("milwhy-agent.jar");
    let same = fs::read(&path)
        .map(|bytes| bytes == AGENT_JAR)
        .unwrap_or(false);
    if !same {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir agent: {e}"))?;
        }
        let tmp = path.with_extension("jar.tmp");
        fs::write(&tmp, AGENT_JAR).map_err(|e| format!("write agent: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("rename agent: {e}"))?;
    }
    Ok(path)
}

fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::read(path).ok().as_deref() == Some(bytes) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("write {}: {e}", path.display()))
}

fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let token = version
        .trim()
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()?;
    let mut parts = token.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().unwrap_or(0);
    let patch = parts.next().unwrap_or("0").parse().unwrap_or(0);
    Some((major, minor, patch))
}

/// Returns (resource pack format, modern min/max format scheme).
pub fn pack_format_for(version: &str) -> Option<(u32, bool)> {
    let (major, minor, patch) = parse_version(version)?;
    let format = match major {
        1 => match minor {
            6..=8 => (1, false),
            9..=10 => (2, false),
            11..=12 => (3, false),
            13..=14 => (4, false),
            15 => (5, false),
            16 => (if patch >= 2 { 6 } else { 5 }, false),
            17 => (7, false),
            18 => (if patch >= 2 { 9 } else { 8 }, false),
            19 => (
                if patch <= 2 {
                    9
                } else if patch == 3 {
                    12
                } else {
                    13
                },
                false,
            ),
            20 => (
                if patch <= 1 {
                    15
                } else if patch == 2 {
                    18
                } else if patch <= 4 {
                    22
                } else {
                    32
                },
                false,
            ),
            21 => match patch {
                0 | 1 => (34, false),
                2 | 3 => (42, false),
                4 => (46, false),
                5 => (55, false),
                6 => (63, false),
                7 | 8 => (64, false),
                9 | 10 => (69, true),
                11 => (75, true),
                _ => return None,
            },
            _ => return None,
        },
        26 => match minor {
            0 | 1 => (84, true),
            2 => (88, true),
            3 => (97, true),
            4 => (104, true),
            _ => return None,
        },
        _ => return None,
    };
    Some(format)
}

/// Custom bitmap fonts exist since 1.16.
pub fn supports_icon_pack(version: &str) -> bool {
    match parse_version(version) {
        Some((1, minor, _)) => minor >= 16,
        Some((26, _, _)) => true,
        _ => false,
    }
}

/// Installs the tiny icon resource pack and enables it in options.txt.
pub fn install_icon_pack(instance_dir: &Path, version: &str) -> Result<(), String> {
    let (pack_format, modern) = pack_format_for(version)
        .ok_or_else(|| format!("Неизвестный формат ресурспака для версии {version}"))?;
    let pack_dir = instance_dir.join("resourcepacks").join("milwhy_icon");
    let mcmeta = if modern {
        format!(
            "{{\"pack\":{{\"description\":\"Milwhy TAB icon\",\"min_format\":{pack_format},\"max_format\":{pack_format}}}}}\n"
        )
    } else {
        format!(
            "{{\"pack\":{{\"description\":\"Milwhy TAB icon\",\"pack_format\":{pack_format}}}}}\n"
        )
    };
    let font = "{\"providers\":[{\"type\":\"bitmap\",\"file\":\"milwhy:font/icon.png\",\"ascent\":8,\"height\":8,\"chars\":[\"\\uE000\"]}]}\n";
    write_if_changed(&pack_dir.join("pack.mcmeta"), mcmeta.as_bytes())?;
    write_if_changed(
        &pack_dir.join("assets/milwhy/font/icon.json"),
        font.as_bytes(),
    )?;
    write_if_changed(
        &pack_dir.join("assets/milwhy/textures/font/icon.png"),
        ICON_PNG,
    )?;
    enable_pack_in_options(&instance_dir.join("options.txt"))?;
    Ok(())
}

fn enable_pack_in_options(path: &Path) -> Result<(), String> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let newline = if existing.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = existing.ends_with('\n');
    let mut lines: Vec<String> = existing
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_string())
        .collect();
    if trailing_newline {
        lines.pop();
    }
    if existing.is_empty() {
        lines.clear();
    }
    let entry = "\"file/milwhy_icon\"";
    let mut found = false;
    let mut changed = false;
    for line in &mut lines {
        if let Some(rest) = line.strip_prefix("resourcePacks:") {
            found = true;
            let mut packs: Vec<String> = serde_json::from_str(rest).unwrap_or_default();
            if !packs.iter().any(|p| p == "file/milwhy_icon") {
                packs.push("file/milwhy_icon".to_string());
                *line = format!(
                    "resourcePacks:{}",
                    serde_json::to_string(&packs).map_err(|e| e.to_string())?
                );
                changed = true;
            }
        }
    }
    if !found {
        lines.push(format!("resourcePacks:[{entry}]"));
        changed = true;
    }
    if !changed {
        return Ok(());
    }
    let mut text = lines.join(newline);
    text.push_str(newline);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))
}

fn sanitize_version(version: &str) -> String {
    version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Downloads and caches the Mojang client mappings needed for obfuscated
/// Minecraft versions. Returns None when the mapping URL is unavailable.
pub fn ensure_mappings(version_id: &str, url: &str) -> Result<PathBuf, String> {
    let path = data_dir()
        .join("milwhy_mappings")
        .join(format!("{}.txt", sanitize_version(version_id)));
    if let Ok(bytes) = fs::read(&path) {
        if !bytes.is_empty() && bytes.windows(4).any(|w| w == b" -> ") {
            return Ok(path);
        }
    }
    let resp = ureq::get(url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("download mappings: {e}"))?;
    let mut bytes = Vec::new();
    use std::io::Read;
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read mappings: {e}"))?;
    if bytes.is_empty() {
        return Err("empty mappings file".to_string());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir mappings: {e}"))?;
    }
    let tmp = path.with_extension("txt.tmp");
    fs::write(&tmp, &bytes).map_err(|e| format!("write mappings: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("rename mappings: {e}"))?;
    Ok(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingMode {
    None,
    Intermediary,
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilwhyPlan {
    pub loader: ModLoader,
    pub base_version: String,
    pub icon_version: Option<String>,
    /// (mapping version id, Mojang mappings URL)
    pub mappings: Option<(String, String)>,
    pub mode: MappingMode,
    /// Minecraft version whose Forge/NeoForge mcp_config archive is needed.
    pub platform_version: Option<String>,
    pub tab_enabled: bool,
}

fn plausible_mc_version(version: (u32, u32, u32)) -> bool {
    let major = version.0;
    major == 1 || (26..=99).contains(&major)
}

fn detect_base_version(chain: &[VersionJson], profile: Option<&ProfileOverrides>) -> String {
    for v in chain.iter().rev() {
        if let Some(parsed) = parse_version(&v.id) {
            if plausible_mc_version(parsed) {
                return v.id.trim().to_string();
            }
        }
    }
    if let Some(mc) = profile.and_then(|p| p.mc_version.as_deref()) {
        let mc = mc.trim();
        if !mc.is_empty() {
            return mc.to_string();
        }
    }
    chain.last().map(|v| v.id.clone()).unwrap_or_default()
}

fn detect_loader_from_chain(chain: &[VersionJson]) -> ModLoader {
    let mut has_fabric = false;
    let mut has_quilt = false;
    let mut has_forge = false;
    let mut has_neoforge = false;
    let mut has_optifine = false;
    for v in chain {
        if let Some(main) = v.main_class.as_deref() {
            let main = main.to_ascii_lowercase();
            if main.contains("neoforge") || main.contains("neoforged") {
                has_neoforge = true;
            }
            if main.contains("quilt") {
                has_quilt = true;
            }
            if main.contains("fabric") {
                has_fabric = true;
            }
            if main.contains("optifine") {
                has_optifine = true;
            }
            if main.contains("forge") && !main.contains("neoforge") {
                has_forge = true;
            }
        }
        for lib in &v.libraries {
            let name = lib.name.to_ascii_lowercase();
            if name.starts_with("net.neoforged")
                || name.contains(":neoforge")
                || name.contains("neoforge-")
            {
                has_neoforge = true;
            } else if name.starts_with("org.quiltmc") || name.contains("quilt-loader") {
                has_quilt = true;
            } else if name.starts_with("net.fabricmc") || name.contains("fabric-loader") {
                has_fabric = true;
            } else if name.starts_with("net.minecraftforge")
                || name.contains(":forge:")
                || name.contains(":forge-")
            {
                has_forge = true;
            } else if name.starts_with("optifine:") || name.contains("optifine") {
                has_optifine = true;
            }
        }
    }
    if has_neoforge {
        return ModLoader::NeoForge;
    }
    if has_quilt {
        return ModLoader::Quilt;
    }
    if has_fabric {
        return ModLoader::Fabric;
    }
    if has_forge {
        return ModLoader::Forge;
    }
    if has_optifine {
        return ModLoader::OptiFine;
    }
    ModLoader::Vanilla
}

fn detect_loader(chain: &[VersionJson], profile: Option<&ProfileOverrides>) -> ModLoader {
    if let Some(p) = profile {
        let explicit = match p
            .loader_name
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("fabric") => Some(ModLoader::Fabric),
            Some("quilt") => Some(ModLoader::Quilt),
            Some("forge") => Some(ModLoader::Forge),
            Some("neoforge") => Some(ModLoader::NeoForge),
            Some("optifine") => Some(ModLoader::OptiFine),
            _ => None,
        };
        if let Some(loader) = explicit {
            return loader;
        }
    }
    let detected = detect_loader_from_chain(chain);
    if detected != ModLoader::Vanilla {
        return detected;
    }
    for v in chain {
        let by_id = ModLoader::detect(&v.id);
        if by_id != ModLoader::Vanilla {
            return by_id;
        }
    }
    ModLoader::Vanilla
}

pub fn build_plan(chain: &[VersionJson], profile: Option<&ProfileOverrides>) -> MilwhyPlan {
    let loader = detect_loader(chain, profile);
    let base_version = detect_base_version(chain, profile);
    let parsed = parse_version(&base_version);
    let is_26 = matches!(parsed, Some((major, _, _)) if major >= 26);
    let mappings = chain.iter().rev().find_map(|v| {
        v.downloads
            .as_ref()
            .and_then(|d| d.client_mappings.as_ref())
            .filter(|m| !m.url.trim().is_empty())
            .map(|m| (v.id.clone(), m.url.clone()))
    });
    let tab_enabled = supports_icon_pack(&base_version);
    let icon_version = if tab_enabled {
        Some(base_version.clone())
    } else {
        None
    };
    let mut mode = MappingMode::None;
    let mut platform_version = None;
    if is_26 {
        mode = MappingMode::Native;
    } else {
        match loader {
            ModLoader::Fabric | ModLoader::Quilt => {
                if mappings.is_some() {
                    mode = MappingMode::Intermediary;
                }
            }
            ModLoader::Forge => {
                if mappings.is_some() {
                    if let Some((1, minor, _)) = parsed {
                        if minor >= 16 {
                            platform_version = Some(base_version.clone());
                        }
                    }
                }
            }
            ModLoader::NeoForge => {
                if let Some((1, minor, patch)) = parsed {
                    if minor >= 20 && (minor > 20 || patch >= 5) {
                        mode = MappingMode::Native;
                    } else if minor >= 20 && mappings.is_some() {
                        platform_version = Some(base_version.clone());
                    }
                }
            }
            ModLoader::Vanilla | ModLoader::OptiFine => {}
        }
    }
    MilwhyPlan {
        loader,
        base_version,
        icon_version,
        mappings,
        mode,
        platform_version,
        tab_enabled,
    }
}

fn valid_platform_archive(bytes: &[u8]) -> bool {
    bytes.len() > 256
        && bytes.starts_with(b"PK")
        && bytes
            .windows(b"joined.tsrg".len())
            .any(|w| w == b"joined.tsrg")
}

/// Downloads and caches Forge/NeoForge MCPConfig (config/joined.tsrg).
pub fn ensure_platform_mappings(mc_version: &str) -> Result<PathBuf, String> {
    let version = mc_version.trim();
    if version.is_empty() {
        return Err("empty platform version".to_string());
    }
    let dir = data_dir().join("milwhy_mappings");
    let path = dir.join(format!("mcp_config-{}.zip", sanitize_version(version)));
    if let Ok(bytes) = fs::read(&path) {
        if valid_platform_archive(&bytes) {
            return Ok(path);
        }
    }
    let url = format!(
        "https://maven.minecraftforge.net/de/oceanlabs/mcp/mcp_config/{v}/mcp_config-{v}.zip",
        v = version
    );
    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("download mcp_config {version}: {e}"))?;
    let mut bytes = Vec::new();
    use std::io::Read;
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read mcp_config {version}: {e}"))?;
    if !valid_platform_archive(&bytes) {
        return Err(format!("invalid mcp_config archive for {version}"));
    }
    fs::create_dir_all(&dir).map_err(|e| format!("mkdir platform mappings: {e}"))?;
    let tmp = path.with_extension("zip.tmp");
    fs::write(&tmp, &bytes).map_err(|e| format!("write platform mappings: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("rename platform mappings: {e}"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_pack_is_added_once() {
        let dir = std::env::temp_dir().join(format!("milwhy_agent_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let opts = dir.join("options.txt");
        fs::write(&opts, "fov:0.0\nresourcePacks:[\"vanilla\"]\n").unwrap();
        enable_pack_in_options(&opts).unwrap();
        enable_pack_in_options(&opts).unwrap();
        let text = fs::read_to_string(&opts).unwrap();
        assert!(
            text.contains("resourcePacks:[\"vanilla\",\"file/milwhy_icon\"]"),
            "{text}"
        );
        assert_eq!(text.matches("file/milwhy_icon").count(), 1);
        // Missing options.txt still gets a valid one-line file.
        fs::remove_file(&opts).unwrap();
        enable_pack_in_options(&opts).unwrap();
        assert_eq!(
            fs::read_to_string(&opts).unwrap(),
            "resourcePacks:[\"file/milwhy_icon\"]\n"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn agent_and_icon_are_embedded() {
        assert!(AGENT_JAR.starts_with(b"PK"));
        assert!(ICON_PNG.starts_with(b"\x89PNG"));
    }

    #[test]
    fn pack_formats_cover_old_and_new_versions() {
        assert_eq!(pack_format_for("1.16.5"), Some((6, false)));
        assert_eq!(pack_format_for("1.20.1"), Some((15, false)));
        assert_eq!(pack_format_for("1.21.8"), Some((64, false)));
        assert_eq!(pack_format_for("26.1"), Some((84, true)));
        assert_eq!(pack_format_for("26.1.2"), Some((84, true)));
        assert_eq!(pack_format_for("26.2"), Some((88, true)));
        assert_eq!(pack_format_for("26.3"), Some((97, true)));
        assert_eq!(pack_format_for("26.4.1"), Some((104, true)));
        assert!(supports_icon_pack("1.16.5"));
        assert!(supports_icon_pack("26.2"));
        assert!(!supports_icon_pack("1.12.2"));
    }

    fn version(json: serde_json::Value) -> VersionJson {
        serde_json::from_value(json).unwrap()
    }

    fn vanilla(id: &str) -> VersionJson {
        version(serde_json::json!({
            "id": id,
            "downloads": {"client_mappings": {"url": "https://example.invalid/mappings.txt"}}
        }))
    }

    fn authored(id: &str, loader: ModLoader, parent: &str, lib: &str) -> VersionJson {
        let main = match loader {
            ModLoader::NeoForge | ModLoader::Forge => {
                "cpw.mods.bootstraplauncher.BootstrapLauncher"
            }
            ModLoader::Fabric => "net.fabricmc.loader.impl.launch.knot.KnotClient",
            ModLoader::Quilt => "org.quiltmc.loader.impl.launch.knot.KnotClient",
            ModLoader::OptiFine => "optifine.OptiFineTweaker",
            ModLoader::Vanilla => "net.minecraft.client.main.Main",
        };
        version(serde_json::json!({
            "id": id,
            "inheritsFrom": parent,
            "mainClass": main,
            "libraries": [{"name": lib}]
        }))
    }

    #[test]
    fn plans_cover_vanilla_and_all_loaders() {
        let forge = build_plan(
            &[
                authored(
                    "1.20.1-forge-47.2.0",
                    ModLoader::Forge,
                    "1.20.1",
                    "net.minecraftforge:forge:1.20.1-47.2.0",
                ),
                vanilla("1.20.1"),
            ],
            None,
        );
        assert_eq!(forge.loader, ModLoader::Forge);
        assert_eq!(forge.base_version, "1.20.1");
        assert_eq!(forge.icon_version.as_deref(), Some("1.20.1"));
        assert_eq!(forge.mode, MappingMode::None);
        assert_eq!(forge.platform_version.as_deref(), Some("1.20.1"));
        assert!(forge.mappings.is_some());
        assert!(forge.tab_enabled);

        let fabric = build_plan(
            &[
                authored(
                    "Fabric 1.20.1",
                    ModLoader::Fabric,
                    "1.20.1",
                    "net.fabricmc:fabric-loader:0.16.0",
                ),
                vanilla("1.20.1"),
            ],
            None,
        );
        assert_eq!(fabric.loader, ModLoader::Fabric);
        assert_eq!(fabric.mode, MappingMode::Intermediary);
        assert_eq!(fabric.platform_version, None);

        let quilt = build_plan(
            &[
                authored(
                    "Quilt 1.20.1",
                    ModLoader::Quilt,
                    "1.20.1",
                    "org.quiltmc:quilt-loader:0.20.0",
                ),
                vanilla("1.20.1"),
            ],
            None,
        );
        assert_eq!(quilt.loader, ModLoader::Quilt);
        assert_eq!(quilt.mode, MappingMode::Intermediary);

        let nf_old = build_plan(
            &[
                authored(
                    "neoforge-20.4.100",
                    ModLoader::NeoForge,
                    "1.20.4",
                    "net.neoforged:neoforge:20.4.100",
                ),
                vanilla("1.20.4"),
            ],
            None,
        );
        assert_eq!(nf_old.loader, ModLoader::NeoForge);
        assert_eq!(nf_old.platform_version.as_deref(), Some("1.20.4"));
        assert_eq!(nf_old.mode, MappingMode::None);

        let nf_new = build_plan(
            &[
                authored(
                    "neoforge-21.1.100",
                    ModLoader::NeoForge,
                    "1.21.1",
                    "net.neoforged:neoforge:21.1.100",
                ),
                vanilla("1.21.1"),
            ],
            None,
        );
        assert_eq!(nf_new.mode, MappingMode::Native);
        assert_eq!(nf_new.platform_version, None);

        let fabric_26 = build_plan(
            &[
                authored(
                    "Fabric 26.2",
                    ModLoader::Fabric,
                    "26.2",
                    "net.fabricmc:fabric-loader:0.20.1",
                ),
                version(serde_json::json!({"id": "26.2"})),
            ],
            None,
        );
        assert_eq!(fabric_26.base_version, "26.2");
        assert_eq!(fabric_26.mode, MappingMode::Native);
        assert_eq!(fabric_26.icon_version.as_deref(), Some("26.2"));
        assert!(fabric_26.tab_enabled);

        let forge_26 = build_plan(
            &[
                authored(
                    "26.2-forge-65.1.10",
                    ModLoader::Forge,
                    "26.2",
                    "net.minecraftforge:forge:26.2-65.1.10",
                ),
                version(serde_json::json!({"id": "26.2"})),
            ],
            None,
        );
        assert_eq!(forge_26.loader, ModLoader::Forge);
        assert_eq!(forge_26.mode, MappingMode::Native);
        assert_eq!(forge_26.platform_version, None);
        assert_eq!(forge_26.icon_version.as_deref(), Some("26.2"));

        let old_vanilla = build_plan(
            &[
                version(serde_json::json!({"id": "canamella", "inheritsFrom": "1.14.4"})),
                vanilla("1.14.4"),
            ],
            None,
        );
        assert_eq!(old_vanilla.loader, ModLoader::Vanilla);
        assert_eq!(old_vanilla.base_version, "1.14.4");
        assert_eq!(old_vanilla.icon_version, None);
        assert!(!old_vanilla.tab_enabled);
        assert_eq!(old_vanilla.mode, MappingMode::None);
        assert!(old_vanilla.mappings.is_some());

        let old_forge = build_plan(
            &[
                authored(
                    "1.12.2-forge-14.23.5.2860",
                    ModLoader::Forge,
                    "1.12.2",
                    "net.minecraftforge:forge:1.12.2-14.23.5.2860",
                ),
                version(serde_json::json!({"id": "1.12.2"})),
            ],
            None,
        );
        assert_eq!(old_forge.base_version, "1.12.2");
        assert!(!old_forge.tab_enabled);
        assert_eq!(old_forge.platform_version, None);
        assert_eq!(old_forge.mappings, None);

        let aliased_forge = build_plan(
            &[
                version(
                    serde_json::json!({"id": "Мой фордж", "inheritsFrom": "1.19.2-forge-43.2.0"}),
                ),
                authored(
                    "1.19.2-forge-43.2.0",
                    ModLoader::Forge,
                    "1.19.2",
                    "net.minecraftforge:forge:1.19.2-43.2.0",
                ),
                vanilla("1.19.2"),
            ],
            None,
        );
        assert_eq!(aliased_forge.loader, ModLoader::Forge);
        assert_eq!(aliased_forge.base_version, "1.19.2");
        assert_eq!(aliased_forge.platform_version.as_deref(), Some("1.19.2"));
        assert_eq!(aliased_forge.icon_version.as_deref(), Some("1.19.2"));
        assert!(aliased_forge.mappings.is_some());
    }

    #[test]
    fn fake_platform_archives_are_rejected() {
        assert!(!valid_platform_archive(b""));
        assert!(!valid_platform_archive(b"PK\x03\x04not a real archive"));
    }
}
