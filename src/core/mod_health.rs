use crate::core::builds::loader_id;
use crate::core::curseforge;
use crate::core::modrinth;
use crate::core::mods::{
    load_installed_projects, save_installed_projects, scan_mods, subdir_for_project_type,
    InstalledProjectEntry,
};
use crate::models::version::ModLoader;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use zip::ZipArchive;

const SAFE_MODE_MARKER: &str = ".milwhy-safe-disabled.json";
const MAX_META_BYTES: u64 = 512 * 1024;
const MAX_NESTED_JAR_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IssueKind {
    Duplicate,
    Incompatible,
    MissingDependency,
    Corrupt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModIssue {
    pub kind: IssueKind,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub file: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModMetadata {
    pub file_name: String,
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    pub mc_constraint: String,
    pub required_deps: Vec<String>,
    pub provided_ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct AuditReport {
    pub checked: usize,
    pub issues: Vec<ModIssue>,
    pub duplicates: usize,
    pub incompatible: usize,
    pub missing_dependencies: usize,
    pub corrupt: usize,
}

impl AuditReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct ModUpdate {
    pub entry: InstalledProjectEntry,
    pub latest_version_id: String,
    pub latest_version_number: String,
    pub latest_filename: String,
    pub latest_title: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateCheckReport {
    pub checked: usize,
    pub updates: Vec<ModUpdate>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ApplyUpdatesResult {
    pub updated: usize,
    pub failed: usize,
    pub messages: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MigratedModItem {
    pub title: String,
    pub source: String,
    pub old_version: String,
    pub new_version: String,
    pub new_filename: String,
}

#[derive(Debug, Clone)]
pub struct MissingModItem {
    pub title: String,
    pub source: String,
    pub filename: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default)]
pub struct BuildVersionMigrateReport {
    pub build_id: String,
    pub from_mc: String,
    pub to_mc: String,
    pub loader: String,
    pub updated: Vec<MigratedModItem>,
    pub missing: Vec<MissingModItem>,
    pub untracked: Vec<String>,
    pub snapshot_created: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CrashAnalysis {
    pub report_file: Option<String>,
    pub culprit: Option<String>,
    pub culprit_file: Option<String>,
    pub matched_mods: Vec<String>,
    pub reasons: Vec<String>,
    pub summary: String,
    pub recommendation: String,
    pub out_of_memory: bool,
}

fn strip_jar_suffix(name: &str) -> &str {
    name.strip_suffix(".jar.disabled")
        .or_else(|| name.strip_suffix(".jar"))
        .unwrap_or(name)
}

fn read_zip_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
) -> Option<String> {
    let mut entry = archive.by_name(name).ok()?;
    let mut text = String::new();
    entry
        .by_ref()
        .take(MAX_META_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_META_BYTES {
        return None;
    }
    Some(text)
}

fn json_dep_names(value: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(obj) = value.as_object() {
        for (key, val) in obj {
            if val.is_null() {
                out.push(key.clone());
            }
        }
    } else if let Some(arr) = value.as_array() {
        for item in arr {
            if let Some(obj) = item.as_object() {
                if obj.get("optional").and_then(|v| v.as_bool()) == Some(true) {
                    continue;
                }
                if let Some(id) = obj.get("id").and_then(|v| v.as_str()) {
                    out.push(id.to_string());
                }
            }
        }
    }
    out
}

fn json_string_or_array(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn is_system_dep(id: &str) -> bool {
    matches!(
        id.to_lowercase().as_str(),
        "minecraft"
            | "java"
            | "fabricloader"
            | "fabric"
            | "mixinextras"
            | "mixinextras-fabric"
            | "quilt_loader"
            | "quilt_base"
            | "quilt_loader_base"
            | "forge"
            | "neoforge"
            | "javafml"
            | "fml"
            | "lowcodefml"
    )
}

fn parse_json_lenient(text: &str) -> Option<serde_json::Value> {
    serde_json::from_str(text).ok().or_else(|| {
        let cleaned: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        serde_json::from_str(&cleaned).ok()
    })
}

fn collect_provided_ids(root: &serde_json::Value, out: &mut Vec<String>) {
    if let Some(arr) = root.get("provides").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.as_str() {
                let id = id.trim().to_lowercase();
                if !id.is_empty() && !out.contains(&id) {
                    out.push(id);
                }
            }
        }
    }
}

fn parse_fabric_meta(text: &str, file_name: &str) -> Option<ModMetadata> {
    let root = parse_json_lenient(text)?;
    let id = root.get("id").and_then(|v| v.as_str())?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = root
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let version = root
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let depends = root.get("depends");
    let mc_constraint = json_string_or_array(depends.and_then(|d| d.get("minecraft")));
    let mut required = Vec::new();
    if let Some(obj) = depends.and_then(|d| d.as_object()) {
        for key in obj.keys() {
            if !is_system_dep(key) {
                required.push(key.clone());
            }
        }
    }
    let mut provided_ids = Vec::new();
    collect_provided_ids(&root, &mut provided_ids);
    Some(ModMetadata {
        file_name: file_name.to_string(),
        mod_id: id,
        name,
        version,
        loader: "fabric".to_string(),
        mc_constraint,
        required_deps: required,
        provided_ids,
    })
}

fn parse_quilt_meta(text: &str, file_name: &str) -> Option<ModMetadata> {
    let root = parse_json_lenient(text)?;
    let ql = root.get("quilt_loader")?;
    let id = ql.get("id").and_then(|v| v.as_str())?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = ql
        .get("metadata")
        .and_then(|m| m.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let version = ql
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let depends_val = ql.get("depends");
    let mc_constraint = match depends_val {
        Some(serde_json::Value::Object(map)) => json_string_or_array(map.get("minecraft")),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .find(|d| d.get("id").and_then(|v| v.as_str()) == Some("minecraft"))
            .map(|d| json_string_or_array(d.get("versions")))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let mut required = json_dep_names(depends_val.unwrap_or(&serde_json::Value::Null));
    required.retain(|d| !is_system_dep(d) && d != &id);
    required.sort();
    required.dedup();
    let mut provided_ids = Vec::new();
    collect_provided_ids(&root, &mut provided_ids);
    if let Some(provides) = ql.get("provides").and_then(|v| v.as_array()) {
        for item in provides {
            if let Some(id) = item.as_str() {
                let id = id.trim().to_lowercase();
                if !id.is_empty() && !provided_ids.contains(&id) {
                    provided_ids.push(id);
                }
            }
        }
    }
    Some(ModMetadata {
        file_name: file_name.to_string(),
        mod_id: id,
        name,
        version,
        loader: "quilt".to_string(),
        mc_constraint,
        required_deps: required,
        provided_ids,
    })
}

fn unquote_toml(value: &str) -> String {
    let mut text = value.trim();
    if let Some(idx) = text.find('#') {
        let before = &text[..idx];
        if !before.contains('"') && !before.contains('\'') || before.matches('"').count() % 2 == 0 {
            text = before.trim();
        }
    }
    text.trim_end_matches(',')
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .to_string()
}

fn parse_key_value(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    let (key, value) = trimmed.split_once('=')?;
    Some((key.trim().to_string(), unquote_toml(value)))
}

fn parse_forge_meta(text: &str, file_name: &str) -> Option<ModMetadata> {
    let mut mod_id = String::new();
    let mut name = String::new();
    let mut version = String::new();
    let mut mc_constraint = String::new();
    let mut required = Vec::new();
    let mut in_dependency = false;
    let mut dep_id = String::new();
    let mut dep_mandatory = true;
    let mut dep_versions = String::new();
    let finish_dep = |dep_id: &mut String,
                      dep_mandatory: &mut bool,
                      dep_versions: &mut String,
                      required: &mut Vec<String>,
                      mc_constraint: &mut String| {
        let id = dep_id.trim().to_lowercase();
        if !id.is_empty() {
            if id == "minecraft" {
                if !dep_versions.trim().is_empty() {
                    *mc_constraint = dep_versions.trim().to_string();
                }
            } else if *dep_mandatory && !is_system_dep(&id) {
                required.push(id);
            }
        }
        dep_id.clear();
        *dep_mandatory = true;
        dep_versions.clear();
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with("[[dependencies") {
            if in_dependency {
                finish_dep(
                    &mut dep_id,
                    &mut dep_mandatory,
                    &mut dep_versions,
                    &mut required,
                    &mut mc_constraint,
                );
            }
            in_dependency = true;
            continue;
        }
        if line.starts_with('[') {
            if in_dependency {
                finish_dep(
                    &mut dep_id,
                    &mut dep_mandatory,
                    &mut dep_versions,
                    &mut required,
                    &mut mc_constraint,
                );
            }
            in_dependency = false;
            continue;
        }
        let Some((key, value)) = parse_key_value(line) else {
            continue;
        };
        if in_dependency {
            match key.as_str() {
                "modId" => dep_id = value,
                "mandatory" => dep_mandatory = !value.eq_ignore_ascii_case("false"),
                "versionRange" => dep_versions = value,
                _ => {}
            }
        } else {
            match key.as_str() {
                "modId" if mod_id.is_empty() => mod_id = value,
                "displayName" if name.is_empty() => name = value,
                "version" if version.is_empty() => version = value,
                _ => {}
            }
        }
    }
    if in_dependency {
        finish_dep(
            &mut dep_id,
            &mut dep_mandatory,
            &mut dep_versions,
            &mut required,
            &mut mc_constraint,
        );
    }
    if mod_id.trim().is_empty() {
        return None;
    }
    required.sort();
    required.dedup();
    Some(ModMetadata {
        file_name: file_name.to_string(),
        mod_id: mod_id.trim().to_string(),
        name: if name.trim().is_empty() {
            mod_id.clone()
        } else {
            name
        },
        version,
        loader: "forge".to_string(),
        mc_constraint,
        required_deps: required,
        provided_ids: Vec::new(),
    })
}

fn add_provided_id(out: &mut Vec<String>, raw: &str) {
    let id = raw.trim().to_lowercase();
    if !id.is_empty() && !out.contains(&id) {
        out.push(id);
    }
}

fn read_nested_provided_ids(path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(file) = File::open(path) else {
        return out;
    };
    let Ok(mut archive) = ZipArchive::new(file) else {
        return out;
    };
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok())
        .filter(|name| name.starts_with("META-INF/jars/") && name.ends_with(".jar"))
        .map(|name| name.to_string())
        .take(200)
        .collect();
    for name in names {
        let Ok(mut entry) = archive.by_name(&name) else {
            continue;
        };
        let mut buf = Vec::new();
        if entry
            .by_ref()
            .take(MAX_NESTED_JAR_BYTES + 1)
            .read_to_end(&mut buf)
            .is_err()
            || buf.len() as u64 > MAX_NESTED_JAR_BYTES
        {
            continue;
        }
        let Ok(mut nested) = ZipArchive::new(Cursor::new(buf)) else {
            continue;
        };
        for meta_name in ["fabric.mod.json", "quilt.mod.json"] {
            let Some(text) = read_zip_entry(&mut nested, meta_name) else {
                continue;
            };
            let Some(root) = parse_json_lenient(&text) else {
                continue;
            };
            if let Some(id) = root.get("id").and_then(|v| v.as_str()) {
                add_provided_id(&mut out, id);
            }
            if let Some(ql) = root.get("quilt_loader") {
                if let Some(id) = ql.get("id").and_then(|v| v.as_str()) {
                    add_provided_id(&mut out, id);
                }
                if let Some(arr) = ql.get("provides").and_then(|v| v.as_array()) {
                    for item in arr {
                        if let Some(id) = item.as_str() {
                            add_provided_id(&mut out, id);
                        }
                    }
                }
            }
            collect_provided_ids(&root, &mut out);
            break;
        }
    }
    out
}

pub fn read_mod_metadata(path: &Path) -> Option<ModMetadata> {
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let file = File::open(path).ok()?;
    let mut archive = ZipArchive::new(file).ok()?;
    let mut meta = if let Some(text) = read_zip_entry(&mut archive, "fabric.mod.json") {
        parse_fabric_meta(&text, &file_name)
    } else {
        None
    }
    .or_else(|| {
        read_zip_entry(&mut archive, "quilt.mod.json")
            .and_then(|text| parse_quilt_meta(&text, &file_name))
    })
    .or_else(|| {
        read_zip_entry(&mut archive, "META-INF/mods.toml")
            .and_then(|text| parse_forge_meta(&text, &file_name))
    })?;
    for id in read_nested_provided_ids(path) {
        if !meta.provided_ids.contains(&id) {
            meta.provided_ids.push(id);
        }
    }
    Some(meta)
}

fn version_parts(value: &str) -> (Vec<u64>, bool) {
    let clean = value.trim().trim_start_matches('v').to_lowercase();
    let is_pre = clean.contains("pre") || clean.contains("snapshot") || clean.contains("rc");
    let core = clean
        .split(['-', '+', ' '])
        .next()
        .unwrap_or("")
        .to_string();
    let mut parts = Vec::new();
    for seg in core.split('.') {
        let digits: String = seg.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            break;
        }
        parts.push(digits.parse::<u64>().unwrap_or(0));
    }
    while parts.len() < 3 {
        parts.push(0);
    }
    (parts, is_pre)
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let (pa, pre_a) = version_parts(a);
    let (pb, pre_b) = version_parts(b);
    let len = pa.len().max(pb.len());
    for i in 0..len {
        let x = *pa.get(i).unwrap_or(&0);
        let y = *pb.get(i).unwrap_or(&0);
        if x != y {
            return x.cmp(&y);
        }
    }
    match (pre_a, pre_b) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Equal,
    }
}

fn version_component_count(raw: &str) -> usize {
    let clean = raw
        .trim()
        .trim_start_matches('v')
        .trim_end_matches('-')
        .split(['-', '+', ' '])
        .next()
        .unwrap_or("");
    clean
        .split('.')
        .filter(|seg| !seg.trim().is_empty())
        .count()
}

fn single_constraint_allows(mc: &str, raw: &str) -> Option<bool> {
    let token = raw.trim();
    if token.is_empty() || token == "*" || token.eq_ignore_ascii_case("latest") {
        return Some(true);
    }
    let ops = [">=", "<=", ">", "<", "=", "~", "^"];
    for op in ops {
        if let Some(rest) = token.strip_prefix(op) {
            let rest = rest.trim().trim_end_matches('-').trim();
            if rest.is_empty() {
                return None;
            }
            if rest.ends_with(".x") || rest.ends_with(".*") {
                let prefix = rest.trim_end_matches(".x").trim_end_matches(".*");
                return Some(version_prefix_matches(mc, prefix));
            }
            let ord = compare_versions(mc, rest);
            if op == "~" {
                if ord == std::cmp::Ordering::Less {
                    return Some(false);
                }
                let prefix_count = version_component_count(rest).clamp(1, 2);
                let (pm, _) = version_parts(mc);
                let (pp, _) = version_parts(rest);
                return Some(
                    (0..prefix_count).all(|i| {
                        pm.get(i).copied().unwrap_or(0) == pp.get(i).copied().unwrap_or(0)
                    }),
                );
            }
            return Some(match op {
                ">=" => ord != std::cmp::Ordering::Less,
                "<=" => ord != std::cmp::Ordering::Greater,
                ">" => ord == std::cmp::Ordering::Greater,
                "<" => ord == std::cmp::Ordering::Less,
                "=" => ord == std::cmp::Ordering::Equal,
                "^" => ord != std::cmp::Ordering::Less,
                _ => true,
            });
        }
    }
    if token.ends_with(".x") || token.ends_with(".*") {
        let prefix = token.trim_end_matches(".x").trim_end_matches(".*");
        return Some(version_prefix_matches(mc, prefix));
    }
    let clean = token.trim_end_matches('-').trim();
    if compare_versions(mc, clean) == std::cmp::Ordering::Equal {
        return Some(true);
    }
    let count = version_component_count(clean);
    let mc_count = version_component_count(mc);
    if count > 0 && count < mc_count && version_prefix_matches(mc, clean) {
        return Some(true);
    }
    Some(false)
}

fn version_prefix_matches(mc: &str, prefix: &str) -> bool {
    let count = version_component_count(prefix);
    if count == 0 {
        return true;
    }
    let (pm, _) = version_parts(mc);
    let (pp, _) = version_parts(prefix);
    (0..count).all(|i| pm.get(i).copied().unwrap_or(0) == pp.get(i).copied().unwrap_or(0))
}

pub fn mc_constraint_allows(mc_version: &str, constraint: &str) -> bool {
    let mc = mc_version.trim();
    let raw = constraint.trim();
    if mc.is_empty() || raw.is_empty() || raw == "*" {
        return true;
    }
    for (open, close) in [('[', ']'), ('[', ')'), ('(', ']'), ('(', ')')] {
        if raw.starts_with(open) && raw.ends_with(close) {
            let inner = &raw[1..raw.len() - 1];
            if let Some((low, high)) = inner.split_once(',') {
                let low = low.trim();
                let high = high.trim();
                if !low.is_empty() {
                    let ord = compare_versions(mc, low);
                    if ord == std::cmp::Ordering::Less
                        || (open == '(' && ord == std::cmp::Ordering::Equal)
                    {
                        return false;
                    }
                }
                if !high.is_empty() {
                    let ord = compare_versions(mc, high);
                    if ord == std::cmp::Ordering::Greater
                        || (close == ')' && ord == std::cmp::Ordering::Equal)
                    {
                        return false;
                    }
                }
                return true;
            }
            if !inner.trim().is_empty() {
                return compare_versions(mc, inner.trim()) == std::cmp::Ordering::Equal;
            }
            return true;
        }
    }
    if raw.contains(',') {
        return raw
            .split(',')
            .filter(|part| !part.trim().is_empty())
            .all(|part| mc_constraint_allows(mc, part));
    }
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    for token in tokens {
        if token == "||" {
            continue;
        }
        match single_constraint_allows(mc, &token) {
            Some(false) => return false,
            _ => {}
        }
    }
    true
}

fn base_file_stem(file_name: &str) -> String {
    let stem = strip_jar_suffix(file_name);
    let mut out = String::new();
    for part in stem.split(['-', '_', '+', ' ']) {
        if part.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            break;
        }
        if !out.is_empty() {
            out.push('_');
        }
        out.extend(
            part.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_lowercase()),
        );
    }
    if out.is_empty() {
        stem.chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect()
    } else {
        out
    }
}

pub fn scanner_audit_entries(instance_dir: &Path) -> Vec<ModMetadata> {
    let mods = scan_mods(instance_dir);
    let mut out = Vec::new();
    for item in mods {
        let meta = read_mod_metadata(&item.path).unwrap_or_else(|| ModMetadata {
            file_name: item.filename.clone(),
            mod_id: base_file_stem(&item.filename),
            name: item.display_name.clone(),
            version: String::new(),
            loader: String::new(),
            mc_constraint: String::new(),
            required_deps: Vec::new(),
            provided_ids: Vec::new(),
        });
        out.push(meta);
    }
    out
}

pub fn audit_instance(instance_dir: &Path, mc_version: &str, loader: ModLoader) -> AuditReport {
    let enabled: Vec<_> = scan_mods(instance_dir)
        .into_iter()
        .filter(|m| m.enabled)
        .collect();
    let mut report = AuditReport {
        checked: enabled.len(),
        ..Default::default()
    };
    let mut metas: Vec<(String, ModMetadata)> = Vec::new();
    for item in &enabled {
        let path = &item.path;
        let file = match File::open(path) {
            Ok(f) => f,
            Err(_) => {
                report.corrupt += 1;
                report.issues.push(ModIssue {
                    kind: IssueKind::Corrupt,
                    severity: "error".to_string(),
                    title: format!("Файл недоступен: {}", item.display_name),
                    detail: "Не удалось открыть файл мода".to_string(),
                    file: Some(item.filename.clone()),
                    project_id: None,
                });
                continue;
            }
        };
        match ZipArchive::new(file) {
            Ok(mut archive) => {
                let mut meta = read_zip_entry(&mut archive, "fabric.mod.json")
                    .and_then(|t| parse_fabric_meta(&t, &item.filename))
                    .or_else(|| {
                        read_zip_entry(&mut archive, "quilt.mod.json")
                            .and_then(|t| parse_quilt_meta(&t, &item.filename))
                    })
                    .or_else(|| {
                        read_zip_entry(&mut archive, "META-INF/mods.toml")
                            .and_then(|t| parse_forge_meta(&t, &item.filename))
                    })
                    .unwrap_or_else(|| ModMetadata {
                        file_name: item.filename.clone(),
                        mod_id: base_file_stem(&item.filename),
                        name: item.display_name.clone(),
                        version: String::new(),
                        loader: String::new(),
                        mc_constraint: String::new(),
                        required_deps: Vec::new(),
                        provided_ids: Vec::new(),
                    });
                for id in read_nested_provided_ids(path) {
                    if !meta.provided_ids.contains(&id) {
                        meta.provided_ids.push(id);
                    }
                }
                metas.push((item.filename.clone(), meta));
            }
            Err(_) => {
                report.corrupt += 1;
                report.issues.push(ModIssue {
                    kind: IssueKind::Corrupt,
                    severity: "error".to_string(),
                    title: format!("Повреждённый JAR: {}", item.display_name),
                    detail: "Файл не является корректным zip/jar архивом".to_string(),
                    file: Some(item.filename.clone()),
                    project_id: None,
                });
            }
        }
    }

    // Duplicate mod ids (or matching fallback file stems).
    let mut by_id: HashMap<String, Vec<String>> = HashMap::new();
    for (file, meta) in &metas {
        let key = meta.mod_id.trim().to_lowercase();
        if !key.is_empty() {
            by_id.entry(key).or_default().push(file.clone());
        }
    }
    let mut seen_files: HashSet<String> = HashSet::new();
    for (id, files) in by_id {
        if files.len() > 1 {
            for file in &files {
                seen_files.insert(file.clone());
            }
            report.duplicates += 1;
            let names: Vec<String> = files
                .iter()
                .map(|f| {
                    metas
                        .iter()
                        .find(|(name, _)| name == f)
                        .map(|(_, m)| m.name.clone())
                        .unwrap_or_else(|| f.clone())
                })
                .collect();
            report.issues.push(ModIssue {
                kind: IssueKind::Duplicate,
                severity: "error".to_string(),
                title: format!(
                    "Дубликат мода: {}",
                    names.first().cloned().unwrap_or_default()
                ),
                detail: format!("Найдено несколько копий ({}): {}", id, files.join(", ")),
                file: files.first().cloned(),
                project_id: Some(id),
            });
        }
    }
    let mut by_stem: HashMap<String, Vec<String>> = HashMap::new();
    for (file, _) in &metas {
        by_stem
            .entry(base_file_stem(file))
            .or_default()
            .push(file.clone());
    }
    for (stem, files) in by_stem {
        if files.len() > 1 && !files.iter().all(|f| seen_files.contains(f)) {
            let mut sorted = files.clone();
            sorted.sort();
            report.duplicates += 1;
            report.issues.push(ModIssue {
                kind: IssueKind::Duplicate,
                severity: "warning".to_string(),
                title: format!("Похожие файлы: {}", stem),
                detail: format!(
                    "Возможно, установлены две версии одного мода: {}",
                    sorted.join(", ")
                ),
                file: sorted.first().cloned(),
                project_id: None,
            });
        }
    }

    let mut enabled_ids: HashSet<String> = HashSet::new();
    for (_, meta) in &metas {
        let id = meta.mod_id.trim().to_lowercase();
        if !id.is_empty() {
            enabled_ids.insert(id);
        }
        for provided in &meta.provided_ids {
            let provided = provided.trim().to_lowercase();
            if !provided.is_empty() {
                enabled_ids.insert(provided);
            }
        }
    }

    for (file, meta) in &metas {
        let label = if meta.name.trim().is_empty() {
            meta.mod_id.clone()
        } else {
            meta.name.clone()
        };
        // Loader compatibility.
        let loader_bad = match loader {
            ModLoader::Vanilla => !meta.loader.is_empty(),
            ModLoader::Fabric => meta.loader == "forge",
            ModLoader::Quilt => meta.loader == "forge",
            ModLoader::Forge => meta.loader == "fabric" || meta.loader == "quilt",
            ModLoader::NeoForge => meta.loader == "fabric" || meta.loader == "quilt",
            ModLoader::OptiFine => meta.loader == "fabric" || meta.loader == "quilt",
        };
        if loader_bad {
            let need = match loader {
                ModLoader::Vanilla => "Vanilla не поддерживает моды".to_string(),
                ModLoader::Fabric => "мод для Forge/NeoForge не загрузится в Fabric".to_string(),
                ModLoader::Quilt => "мод для Forge/NeoForge не загрузится в Quilt".to_string(),
                ModLoader::Forge => "мод для Fabric/Quilt не загрузится в Forge".to_string(),
                ModLoader::NeoForge => "мод для Fabric/Quilt не загрузится в NeoForge".to_string(),
                ModLoader::OptiFine => "моды не поддерживаются в OptiFine".to_string(),
            };
            report.incompatible += 1;
            report.issues.push(ModIssue {
                kind: IssueKind::Incompatible,
                severity: "error".to_string(),
                title: format!("Несовместимый загрузчик: {}", label),
                detail: format!("{} ({})", need, file),
                file: Some(file.clone()),
                project_id: None,
            });
        }
        if !meta.mc_constraint.trim().is_empty() && !mc_version.trim().is_empty() {
            if !mc_constraint_allows(mc_version, &meta.mc_constraint) {
                report.incompatible += 1;
                report.issues.push(ModIssue {
                    kind: IssueKind::Incompatible,
                    severity: "error".to_string(),
                    title: format!("Несовместимая версия Minecraft: {}", label),
                    detail: format!("Мод требует {}, выбрана {}", meta.mc_constraint, mc_version),
                    file: Some(file.clone()),
                    project_id: None,
                });
            }
        }
        for dep in &meta.required_deps {
            let dep_lower = dep.trim().to_lowercase();
            if dep_lower.is_empty() || dep_lower == meta.mod_id.to_lowercase() {
                continue;
            }
            if !enabled_ids.contains(&dep_lower) {
                report.missing_dependencies += 1;
                report.issues.push(ModIssue {
                    kind: IssueKind::MissingDependency,
                    severity: "warning".to_string(),
                    title: format!("Нет зависимости {} для {}", dep, label),
                    detail: format!("Установите {} или нажмите «Установить зависимости»", dep),
                    file: Some(file.clone()),
                    project_id: Some(dep.clone()),
                });
            }
        }
    }
    report
}

fn dependency_install_key(dep: &str) -> String {
    let key = dep.trim().to_lowercase();
    if key.starts_with("fabric-") && key != "fabric-api" {
        "fabric-api".to_string()
    } else {
        key
    }
}

fn install_curseforge_dependency(
    key: &str,
    loader_slug: &str,
    mc_version: &str,
    instance_dir: &Path,
) -> Result<String, String> {
    if key.chars().all(|c| c.is_ascii_digit()) {
        return curseforge::install_latest_compatible(
            key,
            "mod",
            Some(loader_slug),
            Some(mc_version),
            instance_dir,
        );
    }
    let normalized = key.replace(['-', '_', ' '], "");
    let projects = curseforge::search_projects(key, "mod", Some(loader_slug), Some(mc_version), 8)?;
    let found = projects
        .iter()
        .find(|proj| {
            proj.slug
                .replace(['-', '_', ' '], "")
                .eq_ignore_ascii_case(&normalized)
                || proj
                    .title
                    .replace(['-', '_', ' '], "")
                    .eq_ignore_ascii_case(&normalized)
                || proj.project_id.eq_ignore_ascii_case(key)
        })
        .or_else(|| {
            if projects.len() == 1 {
                projects.first()
            } else {
                None
            }
        })
        .ok_or_else(|| "Зависимость не найдена на CurseForge".to_string())?;
    curseforge::install_latest_compatible(
        &found.project_id,
        "mod",
        Some(loader_slug),
        Some(mc_version),
        instance_dir,
    )
}

pub fn install_missing_dependencies(
    instance_dir: &Path,
    mc_version: &str,
    loader: ModLoader,
    report: &AuditReport,
) -> Result<(usize, Vec<String>), String> {
    let mut seen = HashSet::new();
    let mut installed = 0usize;
    let mut errors = Vec::new();
    let loader_slug = loader_id(loader);
    for issue in &report.issues {
        if issue.kind != IssueKind::MissingDependency {
            continue;
        }
        let Some(dep) = issue.project_id.as_deref() else {
            continue;
        };
        if is_system_dep(dep) {
            continue;
        }
        let key = dependency_install_key(dep);
        if key.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        let res = modrinth::install_latest_compatible(
            &key,
            "mod",
            Some(loader_slug),
            Some(mc_version),
            instance_dir,
        )
        .or_else(|first_err| {
            install_curseforge_dependency(&key, loader_slug, mc_version, instance_dir)
                .map_err(|second_err| format!("{}; CurseForge: {}", first_err, second_err))
        });
        match res {
            Ok(_) => installed += 1,
            Err(e) => errors.push(format!("{}: {}", key, e)),
        }
    }
    Ok((installed, errors))
}

pub fn check_mod_updates(
    instance_dir: &Path,
    mc_version: &str,
    loader: ModLoader,
    progress: &dyn Fn(usize, usize, String),
) -> UpdateCheckReport {
    let installed = load_installed_projects(instance_dir);
    let entries: Vec<InstalledProjectEntry> = installed.into_values().collect();
    let total = entries.len();
    let loader_slug = loader_id(loader);
    let mut report = UpdateCheckReport::default();
    for (idx, entry) in entries.into_iter().enumerate() {
        progress(idx, total, entry.title.clone());
        let sub = subdir_for_project_type(&entry.project_type);
        let dir = instance_dir.join(sub);
        let file_present = dir.join(&entry.filename).is_file()
            || dir.join(format!("{}.disabled", entry.filename)).is_file();
        if !file_present || entry.project_id.trim().is_empty() {
            continue;
        }
        report.checked += 1;
        let ptype = if entry.project_type.trim().is_empty() {
            "mod"
        } else {
            entry.project_type.as_str()
        };
        match entry.source.as_str() {
            "modrinth" => match modrinth::latest_compatible_version(
                &entry.project_id,
                ptype,
                Some(loader_slug),
                Some(mc_version),
            ) {
                Ok(ver) => {
                    let file = ver
                        .files
                        .iter()
                        .find(|f| f.primary)
                        .or_else(|| ver.files.first());
                    let Some(file) = file else {
                        report
                            .errors
                            .push(format!("{}: в релизе нет файлов", entry.title));
                        continue;
                    };
                    let is_new = match entry.version_id.as_deref() {
                        Some(current) if !current.is_empty() => current != ver.id,
                        _ => file.filename != entry.filename,
                    };
                    if is_new {
                        report.updates.push(ModUpdate {
                            latest_title: entry.title.clone(),
                            latest_version_id: ver.id.clone(),
                            latest_version_number: ver.version_number.clone(),
                            latest_filename: file.filename.clone(),
                            download_url: file.url.clone(),
                            entry: entry.clone(),
                        });
                    }
                }
                Err(e) => report.errors.push(format!("{}: {}", entry.title, e)),
            },
            "curseforge" => match curseforge::latest_compatible_file(
                &entry.project_id,
                ptype,
                Some(loader_slug),
                Some(mc_version),
            ) {
                Ok(file) => {
                    let is_new = match entry.version_id.as_deref() {
                        Some(current) if !current.is_empty() => current != file.file_id,
                        _ => file.file_name != entry.filename,
                    };
                    if is_new {
                        if let Some(url) = file.download_url.clone() {
                            report.updates.push(ModUpdate {
                                latest_title: entry.title.clone(),
                                latest_version_id: file.file_id.clone(),
                                latest_version_number: file.display_name.clone(),
                                latest_filename: file.file_name.clone(),
                                download_url: url,
                                entry: entry.clone(),
                            });
                        } else {
                            report.errors.push(format!(
                                "{}: автор запретил загрузку через лаунчер",
                                entry.title
                            ));
                        }
                    }
                }
                Err(e) => report.errors.push(format!("{}: {}", entry.title, e)),
            },
            _ => {}
        }
    }
    report
}

pub fn apply_mod_updates(
    instance_dir: &Path,
    updates: &[ModUpdate],
    progress: &dyn Fn(usize, usize, String),
) -> ApplyUpdatesResult {
    let mut manifest = load_installed_projects(instance_dir);
    let total = updates.len();
    let mut result = ApplyUpdatesResult::default();
    for (idx, update) in updates.iter().enumerate() {
        progress(idx, total, update.latest_title.clone());
        let ptype = if update.entry.project_type.trim().is_empty() {
            "mod"
        } else {
            update.entry.project_type.as_str()
        };
        match modrinth::download_to_instance(
            &update.download_url,
            &update.latest_filename,
            ptype,
            instance_dir,
        ) {
            Ok(new_name) => {
                let old_name = update.entry.filename.clone();
                let sub = subdir_for_project_type(ptype);
                let dir = instance_dir.join(sub);
                if old_name != new_name {
                    let old_path = dir.join(&old_name);
                    let old_disabled = dir.join(format!("{}.disabled", old_name));
                    if old_path.is_file() {
                        let _ = fs::remove_file(old_path);
                    } else if old_disabled.is_file() {
                        let _ = fs::remove_file(old_disabled);
                    }
                }
                let mut entry = update.entry.clone();
                entry.filename = new_name;
                entry.version_id = Some(update.latest_version_id.clone());
                entry.version_number = Some(update.latest_version_number.clone());
                manifest.insert(entry.project_id.clone(), entry);
                if let Err(e) = save_installed_projects(instance_dir, &manifest) {
                    result.failed += 1;
                    result
                        .messages
                        .push(format!("{}: {}", update.latest_title, e));
                } else {
                    result.updated += 1;
                }
            }
            Err(e) => {
                result.failed += 1;
                result
                    .messages
                    .push(format!("{}: {}", update.latest_title, e));
            }
        }
    }
    result
}

fn sha1_file_hex(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

fn norm_ident(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn resolve_untracked_mods(
    instance_dir: &Path,
    loader_slug: &str,
    tracked_mod_files: &mut HashSet<String>,
    progress: &dyn Fn(usize, usize, String),
) -> (Vec<InstalledProjectEntry>, Vec<String>) {
    let mods_dir = instance_dir.join("mods");
    let Ok(rd) = fs::read_dir(&mods_dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut candidates: Vec<(String, PathBuf, String)> = Vec::new();
    for item in rd.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let name = item.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if !(lower.ends_with(".jar") || lower.ends_with(".jar.disabled")) {
            continue;
        }
        if tracked_mod_files.contains(&lower) {
            continue;
        }
        if let Some(hash) = sha1_file_hex(&path) {
            candidates.push((name, path, hash));
        }
    }
    if candidates.is_empty() {
        return (Vec::new(), Vec::new());
    }

    progress(0, candidates.len(), "Определение добавленных вручную модов...".to_string());

    let mut resolved: Vec<InstalledProjectEntry> = Vec::new();
    let mut unresolved: Vec<(String, PathBuf)> = Vec::new();
    let mut hash_map: HashMap<String, modrinth::ModrinthVersion> = HashMap::new();

    for chunk in candidates.chunks(100) {
        let hashes: Vec<String> = chunk.iter().map(|(_, _, h)| h.clone()).collect();
        if let Ok(found) = modrinth::lookup_versions_by_sha1(&hashes) {
            for (k, v) in found {
                hash_map.insert(k.to_lowercase(), v);
            }
        }
    }

    for (fname, path, hash) in candidates {
        let clean_name = fname.strip_suffix(".disabled").unwrap_or(&fname).to_string();
        if let Some(ver) = hash_map.remove(&hash.to_lowercase()) {
            let pid = ver.project_id.clone();
            let (title, slug) = match modrinth::fetch_project(&pid) {
                Ok(p) => (p.title, p.slug),
                Err(_) => (
                    strip_jar_suffix(&clean_name).to_string(),
                    String::new(),
                ),
            };
            tracked_mod_files.insert(clean_name.to_lowercase());
            tracked_mod_files.insert(format!("{}.disabled", clean_name.to_lowercase()));
            resolved.push(InstalledProjectEntry {
                project_id: pid,
                filename: clean_name,
                slug,
                title,
                project_type: "mod".to_string(),
                source: "modrinth".to_string(),
                version_id: Some(ver.id),
                version_number: Some(ver.version_number),
            });
        } else {
            unresolved.push((fname, path));
        }
    }

    let mut still_untracked: Vec<String> = Vec::new();
    let u_total = unresolved.len();
    for (idx, (fname, path)) in unresolved.into_iter().enumerate() {
        let clean_name = fname.strip_suffix(".disabled").unwrap_or(&fname).to_string();
        let meta = read_mod_metadata(&path);
        let query = meta
            .as_ref()
            .and_then(|m| {
                let id = m.mod_id.trim();
                let nm = m.name.trim();
                if !id.is_empty() && id.len() >= 3 {
                    Some(id.to_string())
                } else if !nm.is_empty() {
                    Some(nm.to_string())
                } else {
                    None
                }
            });
        let Some(query_str) = query else {
            still_untracked.push(fname);
            continue;
        };
        progress(idx + 1, u_total, format!("Поиск мода: {}", query_str));
        let target_id = meta
            .as_ref()
            .map(|m| norm_ident(&m.mod_id))
            .unwrap_or_default();
        let target_name = meta
            .as_ref()
            .map(|m| norm_ident(&m.name))
            .unwrap_or_default();
        let mut matched: Option<InstalledProjectEntry> = None;

        if let Ok(results) = modrinth::search_projects(&query_str, "mod", Some(loader_slug), None, 6) {
            for p in results.hits {
                let s = norm_ident(&p.slug);
                let t = norm_ident(&p.title);
                if (!target_id.is_empty() && (s == target_id || t == target_id))
                    || (!target_name.is_empty() && (t == target_name || s == target_name))
                {
                    matched = Some(InstalledProjectEntry {
                        project_id: p.project_id,
                        filename: clean_name.clone(),
                        slug: p.slug,
                        title: p.title,
                        project_type: "mod".to_string(),
                        source: "modrinth".to_string(),
                        version_id: None,
                        version_number: meta.as_ref().map(|m| m.version.clone()),
                    });
                    break;
                }
            }
        }

        if matched.is_none() {
            if let Ok(results) =
                curseforge::search_projects(&query_str, "mod", Some(loader_slug), None, 6)
            {
                for p in results {
                    let s = norm_ident(&p.slug);
                    let t = norm_ident(&p.title);
                    if (!target_id.is_empty() && (s == target_id || t == target_id))
                        || (!target_name.is_empty() && (t == target_name || s == target_name))
                    {
                        matched = Some(InstalledProjectEntry {
                            project_id: p.project_id,
                            filename: clean_name.clone(),
                            slug: p.slug,
                            title: p.title,
                            project_type: "mod".to_string(),
                            source: "curseforge".to_string(),
                            version_id: None,
                            version_number: meta.as_ref().map(|m| m.version.clone()),
                        });
                        break;
                    }
                }
            }
        }

        if let Some(entry) = matched {
            tracked_mod_files.insert(clean_name.to_lowercase());
            tracked_mod_files.insert(format!("{}.disabled", clean_name.to_lowercase()));
            resolved.push(entry);
        } else {
            still_untracked.push(fname);
        }
    }

    still_untracked.sort();
    (resolved, still_untracked)
}

pub fn prepare_verified_share_payload(
    instance_dir: &Path,
    name: &str,
    mc_version: &str,
    loader: ModLoader,
    loader_version: &str,
    progress: &dyn Fn(usize, usize, String),
) -> Result<crate::core::builds::SharePayload, Vec<String>> {
    use crate::core::builds::{loader_id, SharePayload, SharedProject};
    let installed = load_installed_projects(instance_dir);
    let mut tracked_mod_files: HashSet<String> = HashSet::new();
    let mut verified_projects: Vec<SharedProject> = Vec::new();
    let mut bad_mods: Vec<String> = Vec::new();

    for entry in installed.values() {
        let is_mod = entry.project_type.is_empty() || entry.project_type == "mod";
        let sub = match entry.project_type.as_str() {
            "resourcepack" => "resourcepacks",
            "shader" => "shaderpacks",
            _ => "mods",
        };
        let dir = instance_dir.join(sub);
        let exists = dir.join(&entry.filename).is_file()
            || dir.join(format!("{}.disabled", entry.filename)).is_file();
        if !exists {
            continue;
        }
        let src = entry.source.trim().to_lowercase();
        let pid = entry.project_id.trim();
        let clean_name = entry
            .filename
            .strip_suffix(".disabled")
            .unwrap_or(&entry.filename)
            .to_lowercase();
        if is_mod {
            tracked_mod_files.insert(clean_name.clone());
            tracked_mod_files.insert(format!("{}.disabled", clean_name));
        }
        if (src == "modrinth" || src == "curseforge") && !pid.is_empty() {
            verified_projects.push(SharedProject {
                source: src,
                project_id: pid.to_string(),
                project_type: if entry.project_type.is_empty() {
                    "mod".to_string()
                } else {
                    entry.project_type.clone()
                },
                filename: entry.filename.clone(),
                title: entry.title.clone(),
                slug: entry.slug.clone(),
            });
        } else if is_mod {
            bad_mods.push(entry.filename.clone());
        }
    }

    let l_slug = loader_id(loader);
    let (resolved, still_untracked) =
        resolve_untracked_mods(instance_dir, l_slug, &mut tracked_mod_files, progress);
    for entry in resolved {
        verified_projects.push(SharedProject {
            source: entry.source,
            project_id: entry.project_id,
            project_type: "mod".to_string(),
            filename: entry.filename,
            title: entry.title,
            slug: entry.slug,
        });
    }
    bad_mods.extend(still_untracked);
    if !bad_mods.is_empty() {
        bad_mods.sort();
        bad_mods.dedup();
        return Err(bad_mods);
    }

    verified_projects.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    Ok(SharePayload {
        format: "milwhy-share-v1".to_string(),
        name: name.to_string(),
        mc_version: mc_version.to_string(),
        loader: l_slug.to_string(),
        loader_version: loader_version.to_string(),
        projects: verified_projects,
        config_files: Vec::new(),
    })
}

pub fn migrate_mods_to_version(
    instance_dir: &Path,
    build_id: &str,
    from_mc: &str,
    to_mc: &str,
    loader: ModLoader,
    snapshot_created: bool,
    progress: &dyn Fn(usize, usize, String),
) -> BuildVersionMigrateReport {
    let mut manifest = load_installed_projects(instance_dir);
    let mut entries: Vec<InstalledProjectEntry> = manifest.values().cloned().collect();
    let loader_slug = loader_id(loader);
    let mut report = BuildVersionMigrateReport {
        build_id: build_id.to_string(),
        from_mc: from_mc.to_string(),
        to_mc: to_mc.to_string(),
        loader: loader_slug.to_string(),
        updated: Vec::new(),
        missing: Vec::new(),
        untracked: Vec::new(),
        snapshot_created,
    };

    let mut tracked_mod_files: HashSet<String> = HashSet::new();
    for entry in &entries {
        if entry.project_type.trim().is_empty() || entry.project_type == "mod" {
            tracked_mod_files.insert(entry.filename.to_lowercase());
            tracked_mod_files.insert(format!("{}.disabled", entry.filename.to_lowercase()));
        }
    }

    let (auto_found, still_untracked) =
        resolve_untracked_mods(instance_dir, loader_slug, &mut tracked_mod_files, progress);
    for entry in auto_found {
        manifest.insert(entry.project_id.clone(), entry.clone());
        entries.push(entry);
    }
    if !manifest.is_empty() {
        let _ = save_installed_projects(instance_dir, &manifest);
    }
    report.untracked = still_untracked;

    let total = entries.len();
    for (idx, entry) in entries.into_iter().enumerate() {
        progress(idx + 1, total, entry.title.clone());
        let ptype = if entry.project_type.trim().is_empty() {
            "mod"
        } else {
            entry.project_type.as_str()
        };
        let sub = subdir_for_project_type(ptype);
        let dir = instance_dir.join(sub);
        let active_path = dir.join(&entry.filename);
        let disabled_path = dir.join(format!("{}.disabled", entry.filename));
        let was_disabled = !active_path.is_file() && disabled_path.is_file();
        if !active_path.is_file() && !disabled_path.is_file() {
            continue;
        }
        let title = if entry.title.trim().is_empty() {
            entry.filename.clone()
        } else {
            entry.title.clone()
        };
        let source_label = match entry.source.as_str() {
            "modrinth" => "Modrinth",
            "curseforge" => "CurseForge",
            other => other,
        }
        .to_string();

        if entry.project_id.trim().is_empty() {
            report.missing.push(MissingModItem {
                title,
                source: source_label,
                filename: entry.filename.clone(),
                reason: "Неизвестный ID проекта".to_string(),
            });
            continue;
        }

        let resolved: Result<(String, String, String, String), String> = match entry.source.as_str()
        {
            "modrinth" => match modrinth::latest_compatible_version(
                &entry.project_id,
                ptype,
                Some(loader_slug),
                Some(to_mc),
            ) {
                Ok(ver) => {
                    let file = ver
                        .files
                        .iter()
                        .find(|f| f.primary)
                        .or_else(|| ver.files.first());
                    if let Some(f) = file {
                        Ok((ver.id, ver.version_number, f.filename.clone(), f.url.clone()))
                    } else {
                        Err("В релизе нет файлов".to_string())
                    }
                }
                Err(_) => Err(format!("Нет версии для {} {}", loader_slug, to_mc)),
            },
            "curseforge" => match curseforge::latest_compatible_file(
                &entry.project_id,
                ptype,
                Some(loader_slug),
                Some(to_mc),
            ) {
                Ok(file) => {
                    if let Some(url) = file.download_url {
                        Ok((file.file_id, file.display_name, file.file_name, url))
                    } else {
                        Err("Автор запретил скачивание через лаунчер".to_string())
                    }
                }
                Err(_) => Err(format!("Нет версии для {} {}", loader_slug, to_mc)),
            },
            _ => Err("Неизвестный источник мода".to_string()),
        };

        let (new_ver_id, new_ver_num, new_fname, dl_url) = match resolved {
            Ok(v) => v,
            Err(reason) => {
                report.missing.push(MissingModItem {
                    title,
                    source: source_label,
                    filename: entry.filename.clone(),
                    reason,
                });
                continue;
            }
        };

        match modrinth::download_to_instance(&dl_url, &new_fname, ptype, instance_dir) {
            Ok(saved_name) => {
                let old_name = entry.filename.clone();
                if old_name != saved_name {
                    let old_p = dir.join(&old_name);
                    let old_d = dir.join(format!("{}.disabled", old_name));
                    if old_p.is_file() {
                        let _ = fs::remove_file(old_p);
                    } else if old_d.is_file() {
                        let _ = fs::remove_file(old_d);
                    }
                }
                if was_disabled {
                    let src_p = dir.join(&saved_name);
                    let dst_p = dir.join(format!("{}.disabled", saved_name));
                    if src_p.is_file() {
                        let _ = fs::rename(src_p, dst_p);
                    }
                }
                let old_ver = entry
                    .version_number
                    .clone()
                    .unwrap_or_else(|| entry.filename.clone());
                let mut updated_entry = entry.clone();
                updated_entry.filename = saved_name.clone();
                updated_entry.version_id = Some(new_ver_id);
                updated_entry.version_number = Some(new_ver_num.clone());
                manifest.insert(updated_entry.project_id.clone(), updated_entry);
                let _ = save_installed_projects(instance_dir, &manifest);

                report.updated.push(MigratedModItem {
                    title,
                    source: source_label,
                    old_version: old_ver,
                    new_version: new_ver_num,
                    new_filename: saved_name,
                });
            }
            Err(e) => {
                report.missing.push(MissingModItem {
                    title,
                    source: source_label,
                    filename: entry.filename.clone(),
                    reason: format!("Ошибка загрузки: {}", e),
                });
            }
        }
    }

    report
}

fn find_latest_crash_report(instance_dir: &Path) -> Option<PathBuf> {
    let dir = instance_dir.join("crash-reports");
    let entries = fs::read_dir(&dir).ok()?;
    let mut best: Option<(u128, String, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("txt") {
            continue;
        }
        let modified = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let name = entry.file_name().to_string_lossy().to_string();
        let replace = match &best {
            None => true,
            Some((m, n, _)) => modified > *m || (modified == *m && name > *n),
        };
        if replace {
            best = Some((modified, name, path));
        }
    }
    best.map(|(_, _, p)| p)
}

fn count_occurrences(haystack_lower: &str, needle: &str) -> usize {
    if needle.len() < 4 {
        return 0;
    }
    haystack_lower.matches(needle).count()
}

fn known_report_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        for prefix in ["Mod ID:", "Suspected Mod:", "Mod Name:"] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let value = rest.trim().trim_matches('"').to_string();
                if !value.is_empty() && value.len() < 80 && !out.contains(&value) {
                    out.push(value);
                }
            }
        }
        if let Some(rest) = trimmed.strip_prefix("Mixin apply failed") {
            let _ = rest;
        }
    }
    out
}

pub fn analyze_crash(instance_dir: &Path) -> CrashAnalysis {
    let mut analysis = CrashAnalysis::default();
    let Some(path) = find_latest_crash_report(instance_dir) else {
        analysis.summary = "Свежих краш-репортов нет".to_string();
        analysis.recommendation =
            "Если игра вылетает без отчёта, запустите её в безопасном режиме без модов".to_string();
        return analysis;
    };
    analysis.report_file = path.file_name().map(|n| n.to_string_lossy().to_string());
    let raw = fs::read(&path).unwrap_or_default();
    let text = String::from_utf8_lossy(&raw[..raw.len().min(4 * 1024 * 1024)]).to_string();
    let lower = text.to_lowercase();
    analysis.out_of_memory = lower.contains("outofmemoryerror")
        || lower.contains("java heap space")
        || lower.contains("insufficient memory");
    if analysis.out_of_memory {
        analysis
            .reasons
            .push("В отчёте обнаружено переполнение кучи Java (OutOfMemoryError)".to_string());
    }
    if lower.contains("duplicate mods") || lower.contains("duplicatemods") {
        analysis
            .reasons
            .push("В отчёте упоминаются дубликаты модов".to_string());
    }
    if lower.contains("missing or unsupported mandatory dependencies")
        || lower.contains("unsupported mandatory dependency")
    {
        analysis
            .reasons
            .push("Не хватает обязательной зависимости мода".to_string());
    }
    if lower.contains("incompatible mods found") || lower.contains("mod loading has failed") {
        analysis
            .reasons
            .push("Загрузка модов завершилась ошибкой".to_string());
    }
    if lower.contains("mixin apply failed") || lower.contains("mixinapplyerror") {
        analysis
            .reasons
            .push("Ошибка применения Mixin (конфликт или несовместимость модов)".to_string());
    }

    let mut explicit: Vec<String> = known_report_names(&text)
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect();
    explicit.sort();
    explicit.dedup();

    let mods = scanner_audit_entries(instance_dir);
    let mut scores: Vec<(usize, String, String, String)> = Vec::new(); // score, label, file, id
    for meta in &mods {
        let id_low = meta.mod_id.to_lowercase();
        let stem_low = base_file_stem(&meta.file_name).to_lowercase();
        let name_low = meta.name.to_lowercase();
        let mut score = 0usize;
        if !id_low.is_empty() && !is_system_dep(&id_low) && id_low != "minecraft" {
            score += count_occurrences(&lower, &id_low) * 3;
        }
        if stem_low.len() >= 4 && stem_low != id_low {
            score += count_occurrences(&lower, &stem_low) * 2;
        }
        if name_low.len() >= 5 && name_low != id_low && name_low != stem_low {
            score += count_occurrences(&lower, &name_low);
        }
        if explicit.iter().any(|e| {
            e == &id_low
                || e == &stem_low
                || e == &name_low
                || e.contains(&id_low)
                || id_low.contains(e)
        }) {
            score += 12;
        }
        // Stacktrace references such as mods/sodium.jar or "at net.caffeinemc..."
        let compact_file = meta.file_name.to_lowercase();
        if lower.contains(&compact_file) {
            score += 8;
        }
        if score > 0 {
            let label = if meta.name.trim().is_empty() {
                meta.mod_id.clone()
            } else {
                meta.name.clone()
            };
            scores.push((score, label, meta.file_name.clone(), meta.mod_id.clone()));
        }
    }
    scores.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    if let Some((score, label, file, id)) = scores.first() {
        if *score >= 2 {
            analysis.culprit = Some(label.clone());
            analysis.culprit_file = Some(file.clone());
            analysis.reasons.push(format!(
                "Чаще всего в отчёте упоминается {} ({})",
                label, id
            ));
            analysis.matched_mods = scores
                .iter()
                .skip(1)
                .take(4)
                .map(|(_, label, _, _)| label.clone())
                .collect();
        }
    }
    if let Some(explicit_first) = explicit.first() {
        if analysis.culprit.is_none()
            && !is_system_dep(explicit_first)
            && explicit_first != "minecraft"
        {
            analysis.culprit = Some(explicit_first.clone());
            analysis
                .reasons
                .push(format!("Краш-репорт прямо указывает на {}", explicit_first));
            if let Some(meta) = mods.iter().find(|m| {
                m.mod_id.to_lowercase() == *explicit_first
                    || base_file_stem(&m.file_name).to_lowercase() == *explicit_first
            }) {
                analysis.culprit_file = Some(meta.file_name.clone());
            }
        }
    }
    if analysis.out_of_memory {
        analysis.summary = "Игра вылетела из-за нехватки выделенной памяти".to_string();
        analysis.recommendation =
            "Увеличьте ОЗУ в настройках или нажмите «Оптимизировать», затем повторите запуск"
                .to_string();
    } else if let Some(label) = &analysis.culprit {
        analysis.summary = format!("Вероятный виновник краша: {}", label);
        analysis.recommendation = format!(
            "Отключите мод {}, проверьте зависимости и запустите игру в безопасном режиме",
            label
        );
    } else {
        analysis.summary = "Явный виновник не найден, но есть признаки конфликта модов".to_string();
        analysis.recommendation =
            "Запустите безопасный режим без модов, затем включайте моды группами или откатите последний снимок"
                .to_string();
    }
    if analysis.reasons.is_empty() {
        analysis
            .reasons
            .push("Отчёт не содержит явных указаний на конкретный мод".to_string());
    }
    analysis
}

pub fn safe_mode_active(instance_dir: &Path) -> bool {
    instance_dir.join(SAFE_MODE_MARKER).is_file()
}

pub fn safe_mode_disabled_files(instance_dir: &Path) -> Vec<String> {
    fs::read_to_string(instance_dir.join(SAFE_MODE_MARKER))
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default()
}

pub fn disable_all_mods(instance_dir: &Path) -> Result<usize, String> {
    let mods_dir = instance_dir.join("mods");
    let mut disabled = safe_mode_disabled_files(instance_dir);
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(&mods_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.ends_with(".jar") {
                continue;
            }
            let target = mods_dir.join(format!("{}.disabled", name));
            if fs::rename(&path, &target).is_ok() {
                if !disabled.contains(&name) {
                    disabled.push(name);
                }
                count += 1;
            }
        }
    }
    if !disabled.is_empty() {
        let raw = serde_json::to_vec(&disabled).map_err(|e| e.to_string())?;
        fs::write(instance_dir.join(SAFE_MODE_MARKER), raw).map_err(|e| e.to_string())?;
    }
    Ok(count)
}

pub fn restore_safe_mode_mods(instance_dir: &Path) -> Result<usize, String> {
    let marker = instance_dir.join(SAFE_MODE_MARKER);
    if !marker.is_file() {
        return Ok(0);
    }
    let files = safe_mode_disabled_files(instance_dir);
    let mods_dir = instance_dir.join("mods");
    let mut restored = 0usize;
    for file in files {
        if file.contains(['/', '\\']) {
            continue;
        }
        let src = mods_dir.join(format!("{}.disabled", file));
        let dst = mods_dir.join(&file);
        if src.is_file() && fs::rename(&src, &dst).is_ok() {
            restored += 1;
        }
    }
    let _ = fs::remove_file(marker);
    Ok(restored)
}

pub fn disable_culprit_mod(instance_dir: &Path, file_name: &str) -> Result<(), String> {
    if file_name.contains(['/', '\\']) || !file_name.ends_with(".jar") {
        return Err("Некорректное имя файла мода".to_string());
    }
    let mods_dir = instance_dir.join("mods");
    let src = mods_dir.join(file_name);
    if !src.is_file() {
        return Err("Файл мода не найден".to_string());
    }
    let dst = mods_dir.join(format!("{}.disabled", file_name));
    fs::rename(src, dst).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "milwhy_health_{}_{}_{}",
            tag,
            std::process::id(),
            crate::core::backups::unix_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fake_mod(dir: &Path, file: &str, fabric_json: Option<&str>, mods_toml: Option<&str>) {
        fs::create_dir_all(dir.join("mods")).unwrap();
        let file_path = dir.join("mods").join(file);
        let f = File::create(file_path).unwrap();
        let mut zip = ZipWriter::new(f);
        let opt = SimpleFileOptions::default();
        if let Some(json) = fabric_json {
            zip.start_file("fabric.mod.json".to_string(), opt).unwrap();
            zip.write_all(json.as_bytes()).unwrap();
        }
        if let Some(toml) = mods_toml {
            zip.start_file("META-INF/mods.toml".to_string(), opt)
                .unwrap();
            zip.write_all(toml.as_bytes()).unwrap();
        }
        zip.start_file("dummy.txt".to_string(), opt).unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn version_ranges_work_for_common_constraints() {
        assert!(mc_constraint_allows("1.21.1", ">=1.20.1 <1.22"));
        assert!(!mc_constraint_allows("1.21.1", ">=1.22"));
        assert!(mc_constraint_allows("1.20.1", "[1.20,1.21)"));
        assert!(!mc_constraint_allows("1.21", "[1.20,1.21)"));
        assert!(mc_constraint_allows("1.20.4", "1.20.x"));
        assert!(mc_constraint_allows("1.21.1", ">=1.21"));
        assert!(!mc_constraint_allows("1.21.1", "<=1.20.6"));
        assert!(mc_constraint_allows("26.4.1", "~26.4"));
        assert!(mc_constraint_allows("26.4.1", "~26.4-"));
        assert!(mc_constraint_allows("26.4.1", "26.4"));
        assert!(mc_constraint_allows("26.4.1", ">=26.4-"));
        assert!(mc_constraint_allows("26.4.1", ">=26.4 <=26.4.1"));
        assert!(!mc_constraint_allows("26.4.1", "~26.5"));
        assert!(!mc_constraint_allows("26.4.1", "26.5"));
    }

    #[test]
    fn audit_sees_nested_fabric_modules_and_provides() {
        let dir = temp_dir("nested");
        let mods_dir = dir.join("mods");
        fs::create_dir_all(&mods_dir).unwrap();
        let mut nested_bytes = Vec::new();
        {
            let mut nested = ZipWriter::new(Cursor::new(&mut nested_bytes));
            let opt = SimpleFileOptions::default();
            nested
                .start_file("fabric.mod.json".to_string(), opt)
                .unwrap();
            nested
                .write_all(br#"{"schemaVersion":1,"id":"fabric-screen-api-v1","version":"1.0"}"#)
                .unwrap();
            nested.finish().unwrap();
        }
        {
            let f = File::create(mods_dir.join("fabric-api.jar")).unwrap();
            let mut zip = ZipWriter::new(f);
            let opt = SimpleFileOptions::default();
            zip.start_file("fabric.mod.json".to_string(), opt).unwrap();
            zip.write_all(br#"{"schemaVersion":1,"id":"fabric-api","version":"1.0"}"#)
                .unwrap();
            zip.start_file("META-INF/jars/fabric-screen-api-v1.jar".to_string(), opt)
                .unwrap();
            zip.write_all(&nested_bytes).unwrap();
            zip.finish().unwrap();
        }
        fake_mod(
            &dir,
            "example.jar",
            Some(
                r#"{"id":"example","name":"Example","version":"1","depends":{"minecraft":"~26.4","fabric-screen-api-v1":"*","mixinextras":">=0.5","cloth-config2":"*"}}"#,
            ),
            None,
        );
        fake_mod(
            &dir,
            "cloth-config.jar",
            Some(
                r#"{"id":"cloth-config","name":"Cloth Config","version":"1","depends":{"minecraft":">=26.4-"},"provides":["cloth-config2"]}"#,
            ),
            None,
        );
        let report = audit_instance(&dir, "26.4.1", ModLoader::Fabric);
        assert!(report.is_clean(), "{:?}", report.issues);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn audit_finds_duplicates_missing_deps_and_loader_mismatch() {
        let dir = temp_dir("audit");
        fake_mod(
            &dir,
            "sodium-1.jar",
            Some(
                r#"{"id":"sodium","name":"Sodium","version":"1.0","depends":{"minecraft":">=1.20","fabric-api":"*"}}"#,
            ),
            None,
        );
        fake_mod(
            &dir,
            "sodium-2.jar",
            Some(
                r#"{"id":"sodium","name":"Sodium","version":"2.0","depends":{"minecraft":">=1.20"}}"#,
            ),
            None,
        );
        fake_mod(
            &dir,
            "oldmod.jar",
            Some(
                r#"{"id":"oldmod","name":"Old Mod","version":"1.0","depends":{"minecraft":"1.16.x"}}"#,
            ),
            None,
        );
        fake_mod(
            &dir,
            "forgemod.jar",
            None,
            Some("modLoader=\"javafml\"\n[[mods]]\nmodId=\"forgemod\"\ndisplayName=\"Forge Mod\"\nversion=\"1\"\n"),
        );
        let report = audit_instance(&dir, "1.21.1", ModLoader::Fabric);
        assert_eq!(report.checked, 4);
        assert_eq!(report.duplicates, 1);
        assert!(report.missing_dependencies >= 1);
        assert!(report.incompatible >= 2);
        assert!(report
            .issues
            .iter()
            .any(|i| i.kind == IssueKind::MissingDependency && i.title.contains("fabric-api")));
        assert!(report
            .issues
            .iter()
            .any(|i| i.kind == IssueKind::Incompatible && i.title.contains("Forge Mod")));
        assert!(report
            .issues
            .iter()
            .any(|i| i.kind == IssueKind::Incompatible && i.title.contains("Old Mod")));

        let forge_report = audit_instance(&dir, "1.21.1", ModLoader::Forge);
        assert!(forge_report
            .issues
            .iter()
            .any(|i| i.kind == IssueKind::Incompatible && i.title.contains("Sodium")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crash_analysis_finds_culprit_and_oom() {
        let dir = temp_dir("crash");
        fake_mod(
            &dir,
            "sodium.jar",
            Some(r#"{"id":"sodium","name":"Sodium","version":"1.0"}"#),
            None,
        );
        fake_mod(
            &dir,
            "lithium.jar",
            Some(r#"{"id":"lithium","name":"Lithium","version":"1.0"}"#),
            None,
        );
        fs::create_dir_all(dir.join("crash-reports")).unwrap();
        fs::write(
            dir.join("crash-reports/crash-2026-01-01.txt"),
            "Description: Mixin apply failed\nMod ID: sodium\nsodium threw an error at net.caffeinemc.sodium\nSuspected Mod: Sodium\n",
        )
        .unwrap();
        let a = analyze_crash(&dir);
        assert_eq!(a.report_file.as_deref(), Some("crash-2026-01-01.txt"));
        assert_eq!(a.culprit.as_deref(), Some("Sodium"));
        assert_eq!(a.culprit_file.as_deref(), Some("sodium.jar"));
        assert!(!a.out_of_memory);
        assert!(a.recommendation.contains("sodium.jar") || a.recommendation.contains("Sodium"));

        let dir2 = temp_dir("oom");
        fs::create_dir_all(dir2.join("crash-reports")).unwrap();
        fs::write(
            dir2.join("crash-reports/crash-oom.txt"),
            "java.lang.OutOfMemoryError: Java heap space\n",
        )
        .unwrap();
        let b = analyze_crash(&dir2);
        assert!(b.out_of_memory);
        assert!(b.summary.contains("памяти"));
        let empty = analyze_crash(&temp_dir("empty"));
        assert!(empty.report_file.is_none());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn safe_mode_disables_and_restores_mods() {
        let dir = temp_dir("safe");
        fake_mod(
            &dir,
            "a.jar",
            Some(r#"{"id":"a","name":"A","version":"1"}"#),
            None,
        );
        fake_mod(
            &dir,
            "b.jar",
            Some(r#"{"id":"b","name":"B","version":"1"}"#),
            None,
        );
        fs::write(dir.join("mods/already.jar.disabled"), b"x").unwrap();
        assert_eq!(disable_all_mods(&dir).unwrap(), 2);
        assert!(safe_mode_active(&dir));
        assert_eq!(safe_mode_disabled_files(&dir).len(), 2);
        assert!(dir.join("mods/a.jar.disabled").is_file());
        assert_eq!(restore_safe_mode_mods(&dir).unwrap(), 2);
        assert!(!safe_mode_active(&dir));
        assert!(dir.join("mods/a.jar").is_file());
        assert!(dir.join("mods/already.jar.disabled").is_file());
        assert!(disable_culprit_mod(&dir, "a.jar").is_ok());
        assert!(dir.join("mods/a.jar.disabled").is_file());
        assert!(disable_culprit_mod(&dir, "../a.jar").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
