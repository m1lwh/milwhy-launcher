use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::HashMap;

fn whole_number<T: TryFrom<u64>, E: Error>(value: &Value) -> Result<T, E> {
    let from_f64 = |f: f64| {
        (f.is_finite() && f.fract() == 0.0 && f >= 0.0 && f < u64::MAX as f64).then_some(f as u64)
    };
    let int = match value {
        Value::Number(n) => n.as_u64().or_else(|| n.as_f64().and_then(from_f64)),
        Value::String(s) => {
            let s = s.trim();
            s.parse().ok().or_else(|| s.parse().ok().and_then(from_f64))
        }
        _ => None,
    };
    int.and_then(|n| T::try_from(n).ok()).ok_or_else(|| {
        E::custom(format!(
            "expected a whole number for {}, got {value}",
            std::any::type_name::<T>()
        ))
    })
}

fn deserialize_int_lossy<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: TryFrom<u64>,
{
    whole_number(&Value::deserialize(d)?)
}

fn deserialize_opt_int_lossy<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: TryFrom<u64>,
{
    Option::<Value>::deserialize(d)?
        .as_ref()
        .map(whole_number)
        .transpose()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestLatest {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub time: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: ManifestLatest,
    pub versions: Vec<ManifestVersion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionKind {
    Release,
    Snapshot,
    Modified,
    OldBeta,
    OldAlpha,
}

impl VersionKind {
    pub fn from_str(s: &str, id: &str) -> Self {
        let lower = id.to_lowercase();
        if lower.contains("fabric")
            || lower.contains("forge")
            || lower.contains("neoforge")
            || lower.contains("quilt")
            || lower.contains("optifine")
            || s == "modified"
        {
            return VersionKind::Modified;
        }
        match s {
            "release" => VersionKind::Release,
            "snapshot" => VersionKind::Snapshot,
            "old_beta" => VersionKind::OldBeta,
            "old_alpha" => VersionKind::OldAlpha,
            _ => VersionKind::Modified,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModLoader {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    OptiFine,
}

impl ModLoader {
    pub fn detect(id: &str) -> Self {
        let lower = id.to_lowercase();
        if lower.contains("neoforge") {
            ModLoader::NeoForge
        } else if lower.contains("forge") {
            ModLoader::Forge
        } else if lower.contains("fabric") {
            ModLoader::Fabric
        } else if lower.contains("quilt") {
            ModLoader::Quilt
        } else if lower.contains("optifine") {
            ModLoader::OptiFine
        } else {
            ModLoader::Vanilla
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            ModLoader::Vanilla => "VAN",
            ModLoader::Fabric => "FAB",
            ModLoader::Forge => "FRG",
            ModLoader::NeoForge => "NEO",
            ModLoader::Quilt => "QLT",
            ModLoader::OptiFine => "OPT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VersionSummary {
    pub id: String,
    pub kind: VersionKind,
    pub loader: ModLoader,
    pub release_time: String,
    pub installed: bool,
    pub is_latest_release: bool,
    pub is_latest_snapshot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionJson {
    pub id: String,
    #[serde(default)]
    pub jar: Option<String>,
    #[serde(rename = "inheritsFrom", default)]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(rename = "mainClass", default)]
    pub main_class: Option<String>,
    #[serde(rename = "minecraftArguments", default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub arguments: Option<ArgumentsJson>,
    #[serde(default)]
    pub libraries: Vec<LibraryJson>,
    #[serde(rename = "assetIndex", default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(rename = "javaVersion", default)]
    pub java_version: Option<JavaVersionReq>,
    #[serde(default)]
    pub logging: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JavaVersionReq {
    #[serde(rename = "majorVersion", deserialize_with = "deserialize_int_lossy")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArgumentsJson {
    #[serde(default)]
    pub game: Vec<Value>,
    #[serde(default)]
    pub jvm: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_int_lossy")]
    pub size: Option<u64>,
    #[serde(
        rename = "totalSize",
        default,
        deserialize_with = "deserialize_opt_int_lossy"
    )]
    pub total_size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<DownloadArtifact>,
    #[serde(rename = "client_mappings", default)]
    pub client_mappings: Option<DownloadArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadArtifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_int_lossy")]
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryJson {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Option<Vec<RuleJson>>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub extract: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<DownloadArtifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, DownloadArtifact>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleJson {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetIndexJson {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    #[serde(deserialize_with = "deserialize_int_lossy")]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FabricLoaderEntry {
    pub loader: FabricLoaderInfo,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FabricLoaderInfo {
    pub version: String,
    pub stable: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn java_major(raw: &str) -> Result<u32, serde_json::Error> {
        serde_json::from_str::<JavaVersionReq>(&format!(r#"{{"majorVersion": {raw}}}"#))
            .map(|j| j.major_version)
    }

    #[test]
    fn whole_numbers_in_any_form_are_accepted() {
        for raw in ["25", "25.0", "2.5e1", r#""25""#, r#""25.0""#, r#"" 25 ""#] {
            assert_eq!(java_major(raw).unwrap(), 25, "{raw}");
        }
    }

    #[test]
    fn invalid_numbers_are_rejected() {
        for raw in [
            "25.5",
            r#""25.5""#,
            "-1",
            "-1.0",
            "4294967296",
            "4294967296.0",
            r#""NaN""#,
            r#""inf""#,
            r#""""#,
            r#""java""#,
            "null",
            "true",
            "[25]",
        ] {
            assert!(java_major(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn sizes_accept_floats_null_and_absence() {
        let size = |field: &str| {
            serde_json::from_str::<DownloadArtifact>(&format!(r#"{{"url": "u"{field}}}"#))
                .map(|a| a.size)
        };
        assert_eq!(size(r#", "size": 42626456.0"#).unwrap(), Some(42626456));
        assert_eq!(
            size(r#", "size": 18446744073709551615"#).unwrap(),
            Some(u64::MAX)
        );
        assert_eq!(size(r#", "size": null"#).unwrap(), None);
        assert_eq!(size("").unwrap(), None);
        assert!(size(r#", "size": 1.5"#).is_err());
        assert!(size(r#", "size": 18446744073709551616.0"#).is_err());
    }

    #[test]
    fn tlauncher_profile_parses_and_saves_integers() {
        let v: VersionJson = serde_json::from_str(
            r#"{
                "id": "Fabric 26.4",
                "complianceLevel": 1.0,
                "assetIndex": {"id": "33", "size": 10.0, "totalSize": 20.0, "url": "u"},
                "downloads": {"client": {"size": 30.0, "url": "u"}},
                "libraries": [{"name": "a:b:1", "downloads": {
                    "artifact": {"size": 40.0, "url": "u"},
                    "classifiers": {"natives-linux": {"size": 50.0, "url": "u"}}
                }}],
                "javaVersion": {"component": "java-runtime-epsilon", "majorVersion": 25.0}
            }"#,
        )
        .unwrap();
        assert_eq!(v.java_version.as_ref().unwrap().major_version, 25);
        assert_eq!(v.asset_index.as_ref().unwrap().total_size, Some(20));

        let saved = serde_json::to_string(&v).unwrap();
        assert!(saved.contains(r#""majorVersion":25}"#), "{saved}");
        assert!(!saved.contains(".0"), "{saved}");
    }

    #[test]
    fn asset_object_accepts_float_size() {
        let a: AssetObject = serde_json::from_str(r#"{"hash": "ab", "size": 7.0}"#).unwrap();
        assert_eq!(a.size, 7);
    }
}
