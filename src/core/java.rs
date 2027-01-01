use crate::core::storage::data_dir;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn managed_java_dir() -> PathBuf {
    data_dir().join("java")
}

#[derive(Debug, Clone)]
pub struct JavaInstall {
    pub path: PathBuf,
    pub major: u32,
    pub label: String,
}

pub fn detect_java_installs() -> Vec<JavaInstall> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut seen_real = HashSet::new();

    for root in ["/usr/lib/jvm", "/usr/java", "/opt"] {
        if let Ok(entries) = fs::read_dir(root) {
            for e in entries.flatten() {
                let p = e.path().join("bin/java");
                if p.is_file() {
                    candidates.push(p);
                }
            }
        }
    }

    let managed = managed_java_dir();
    if managed.is_dir() {
        collect_java_bins(&managed, 4, &mut candidates);
    }

    if let Some(base) = directories::BaseDirs::new() {
        let tlauncher_jre = base.home_dir().join(".tlauncher/mojang_jre");
        if tlauncher_jre.is_dir() {
            collect_java_bins(&tlauncher_jre, 4, &mut candidates);
        }
        let mc_runtime = base.home_dir().join(".minecraft/runtime");
        if mc_runtime.is_dir() {
            collect_java_bins(&mc_runtime, 5, &mut candidates);
        }
    }

    if let Ok(out) = Command::new("which").arg("java").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                candidates.push(PathBuf::from(s));
            }
        }
    }

    let mut installs = Vec::new();
    for path in candidates {
        let real = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen_real.insert(real.clone()) {
            continue;
        }
        if let Some((major, version_str)) = probe_java_version(&real) {
            let dir_name = real
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "java".to_string());
            installs.push(JavaInstall {
                label: format!("Java {} ({}) - {}", major, version_str, dir_name),
                path: real,
                major,
            });
        }
    }

    installs.sort_by(|a, b| b.major.cmp(&a.major).then_with(|| a.label.cmp(&b.label)));
    installs
}

fn collect_java_bins(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().map(|n| n == "java").unwrap_or(false) {
            if p.parent()
                .and_then(|pp| pp.file_name())
                .map(|n| n == "bin")
                .unwrap_or(false)
            {
                out.push(p);
            }
        } else if p.is_dir() {
            collect_java_bins(&p, depth - 1, out);
        }
    }
}

pub fn probe_java_version(java_path: &Path) -> Option<(u32, String)> {
    let out = Command::new(java_path).arg("-version").output().ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let quoted = text.split('"').nth(1)?;
    let major = parse_major(quoted)?;
    Some((major, quoted.to_string()))
}

fn parse_major(v: &str) -> Option<u32> {
    if let Some(rest) = v.strip_prefix("1.") {
        rest.split('.').next()?.parse().ok()
    } else {
        v.split(&['.', '-', '+'][..]).next()?.parse().ok()
    }
}

pub fn pick_best_java<'a>(
    installs: &'a [JavaInstall],
    java_mode: &str,
    required_major: u32,
) -> Option<PathBuf> {
    if java_mode != "auto" && !java_mode.trim().is_empty() {
        let p = PathBuf::from(java_mode.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if installs.is_empty() {
        return Some(PathBuf::from("java"));
    }
    if let Some(exact) = installs.iter().find(|j| j.major == required_major) {
        return Some(exact.path.clone());
    }
    if let Some(newer) = installs
        .iter()
        .filter(|j| j.major >= required_major)
        .min_by_key(|j| j.major)
    {
        return Some(newer.path.clone());
    }
    Some(installs[0].path.clone())
}

pub fn download_and_install_java(major: u32) -> Result<PathBuf, String> {
    let dest_root = managed_java_dir().join(format!("temurin-{}", major));
    let _ = fs::remove_dir_all(&dest_root);
    fs::create_dir_all(&dest_root).map_err(|e| format!("mkdir java: {}", e))?;

    let url = format!(
        "https://api.adoptium.net/v3/binary/latest/{}/ga/linux/x64/jre/hotspot/normal/eclipse",
        major
    );
    let archive_path = managed_java_dir().join(format!("temurin-{}.tar.gz", major));

    let resp = ureq::get(&url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Ошибка загрузки Java {}: {}", major, e))?;
    let mut reader = resp.into_reader();
    let mut out = fs::File::create(&archive_path)
        .map_err(|e| format!("Ошибка создания архива Java: {}", e))?;
    io::copy(&mut reader, &mut out).map_err(|e| format!("Ошибка скачивания Java: {}", e))?;
    drop(out);

    let status = Command::new("tar")
        .args([
            "-xzf",
            &archive_path.to_string_lossy(),
            "-C",
            &dest_root.to_string_lossy(),
            "--strip-components=1",
        ])
        .status()
        .map_err(|e| format!("Ошибка запуска tar: {}", e))?;
    let _ = fs::remove_file(&archive_path);
    if !status.success() {
        return Err(format!(
            "Ошибка распаковки Java {} (tar {:?})",
            major,
            status.code()
        ));
    }

    let java_bin = dest_root.join("bin/java");
    if !java_bin.is_file() {
        return Err(format!(
            "Не найден bin/java после распаковки Java {}",
            major
        ));
    }
    Ok(java_bin)
}

pub fn pick_java_file() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let out = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Выберите исполняемый файл Java (bin/java)",
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

pub fn gamemode_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        Command::new("which")
            .arg("gamemoderun")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}
