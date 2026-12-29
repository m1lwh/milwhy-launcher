use crate::models::version::{AssetIndexJson, LibraryJson, RuleJson, VersionJson};
use sha1::{Digest, Sha1};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub current_file: String,
    pub done: usize,
    pub total: usize,
    pub speed_bps: u64,
}

#[derive(Debug, Clone)]
struct DownloadTask {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    label: String,
}

pub fn current_os_name() -> &'static str {
    if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "windows"
    }
}

pub fn current_os_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x86"
    }
}

pub fn rules_allow(rules: Option<&[RuleJson]>) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let os_name = current_os_name();
    let arch = current_os_arch();
    let mut allowed = false;
    for rule in rules {
        if let Some(features) = &rule.features {
            if !features.is_empty() {
                return false;
            }
        }
        let mut matched = true;
        if let Some(os) = &rule.os {
            if let Some(name) = &os.name {
                if name != os_name {
                    matched = false;
                }
            }
            if let Some(r_arch) = &os.arch {
                let normalized = match r_arch.as_str() {
                    "x86" => "x86",
                    "amd64" | "x64" | "x86_64" => "x86_64",
                    "arm64" | "aarch64" => "arm64",
                    other => other,
                };
                if normalized != arch {
                    matched = false;
                }
            }
        }
        if matched {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

pub fn maven_to_path(coord: &str) -> Option<String> {
    let (main, ext) = match coord.split_once('@') {
        Some((m, e)) => (m, e),
        None => (coord, "jar"),
    };
    let parts: Vec<&str> = main.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group_path = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let filename = if parts.len() >= 4 {
        format!("{}-{}-{}.{}", artifact, version, parts[3], ext)
    } else {
        format!("{}-{}.{}", artifact, version, ext)
    };
    Some(format!(
        "{}/{}/{}/{}",
        group_path, artifact, version, filename
    ))
}

pub fn ensure_version_files(
    game_dir: &Path,
    child: &VersionJson,
    parent: Option<&VersionJson>,
    verify_hashes: bool,
    concurrency: usize,
    cancel: &Arc<AtomicBool>,
    on_progress: impl Fn(DownloadProgress) + Send + Sync + 'static,
) -> Result<(), String> {
    let on_progress = Arc::new(on_progress);
    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut seen_dest = HashSet::new();

    let client_id = child
        .jar
        .as_deref()
        .or_else(|| parent.map(|p| p.id.as_str()))
        .unwrap_or(&child.id);
    let client_dl = child
        .downloads
        .as_ref()
        .and_then(|d| d.client.as_ref())
        .or_else(|| {
            parent
                .and_then(|p| p.downloads.as_ref())
                .and_then(|d| d.client.as_ref())
        });

    let version_jar = game_dir
        .join("versions")
        .join(&child.id)
        .join(format!("{}.jar", child.id));
    let base_jar = game_dir
        .join("versions")
        .join(client_id)
        .join(format!("{}.jar", client_id));

    if !version_jar.is_file() && !base_jar.is_file() {
        if let Some(dl) = client_dl {
            tasks.push(DownloadTask {
                url: dl.url.clone(),
                dest: base_jar.clone(),
                sha1: dl.sha1.clone(),
                label: format!("{}.jar", client_id),
            });
            seen_dest.insert(base_jar.clone());
        }
    }

    let libs_dir = game_dir.join("libraries");
    let mut native_jars: Vec<PathBuf> = Vec::new();
    let all_libs: Vec<&LibraryJson> = child
        .libraries
        .iter()
        .chain(parent.into_iter().flat_map(|p| p.libraries.iter()))
        .collect();

    for lib in all_libs {
        if !rules_allow(lib.rules.as_deref()) {
            continue;
        }
        if let Some(dl) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            let rel = dl.path.clone().or_else(|| maven_to_path(&lib.name));
            if let Some(rel) = rel {
                let dest = libs_dir.join(&rel);
                if seen_dest.insert(dest.clone()) {
                    if !dl.url.is_empty() && !dest.is_file() {
                        tasks.push(DownloadTask {
                            url: dl.url.clone(),
                            dest,
                            sha1: dl.sha1.clone(),
                            label: lib.name.clone(),
                        });
                    }
                }
            }
        } else if let Some(rel) = maven_to_path(&lib.name) {
            let dest = libs_dir.join(&rel);
            if seen_dest.insert(dest.clone()) && !dest.is_file() {
                let base_url = lib
                    .url
                    .as_deref()
                    .unwrap_or("https://libraries.minecraft.net/");
                if base_url.starts_with("http://") || base_url.starts_with("https://") {
                    let full_url = if base_url.ends_with('/') {
                        format!("{}{}", base_url, rel)
                    } else {
                        format!("{}/{}", base_url, rel)
                    };
                    tasks.push(DownloadTask {
                        url: full_url,
                        dest,
                        sha1: None,
                        label: lib.name.clone(),
                    });
                }
            }
        }

        if let Some(natives) = &lib.natives {
            let os_key = current_os_name();
            if let Some(classifier_tpl) = natives.get(os_key) {
                let arch_bits = if cfg!(target_pointer_width = "64") {
                    "64"
                } else {
                    "32"
                };
                let classifier = classifier_tpl.replace("${arch}", arch_bits);
                if let Some(dl) = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier))
                {
                    let rel = dl
                        .path
                        .clone()
                        .or_else(|| maven_to_path(&format!("{}:{}", lib.name, classifier)));
                    if let Some(rel) = rel {
                        let dest = libs_dir.join(&rel);
                        native_jars.push(dest.clone());
                        if seen_dest.insert(dest.clone()) && !dest.is_file() && !dl.url.is_empty() {
                            tasks.push(DownloadTask {
                                url: dl.url.clone(),
                                dest,
                                sha1: dl.sha1.clone(),
                                label: format!("{}:{}", lib.name, classifier),
                            });
                        }
                    }
                }
            }
        }
    }

    let asset_index_ref = child
        .asset_index
        .as_ref()
        .or_else(|| parent.and_then(|p| p.asset_index.as_ref()));

    if let Some(ai) = asset_index_ref {
        let index_path = game_dir
            .join("assets")
            .join("indexes")
            .join(format!("{}.json", ai.id));
        if !index_path.is_file() {
            on_progress(DownloadProgress {
                current_file: format!("{}.json", ai.id),
                done: 0,
                total: 1,
                speed_bps: 0,
            });
            download_single(&ai.url, &index_path, ai.sha1.as_deref(), verify_hashes)?;
        }

        if let Ok(bytes) = fs::read(&index_path) {
            if let Ok(index) = serde_json::from_slice::<AssetIndexJson>(&bytes) {
                let objects_dir = game_dir.join("assets").join("objects");
                for (name, obj) in index.objects {
                    if obj.hash.len() < 2 {
                        continue;
                    }
                    let prefix = &obj.hash[..2];
                    let dest = objects_dir.join(prefix).join(&obj.hash);
                    if seen_dest.insert(dest.clone()) {
                        let needs_dl = if let Ok(meta) = fs::metadata(&dest) {
                            meta.len() != obj.size
                        } else {
                            true
                        };
                        if needs_dl {
                            let url = format!(
                                "https://resources.download.minecraft.net/{}/{}",
                                prefix, obj.hash
                            );
                            tasks.push(DownloadTask {
                                url,
                                dest,
                                sha1: Some(obj.hash),
                                label: name,
                            });
                        }
                    }
                }
            }
        }
    }

    if !tasks.is_empty() {
        run_parallel_downloads(
            tasks,
            verify_hashes,
            concurrency.clamp(1, 16),
            cancel,
            &on_progress,
        )?;
    }

    if !native_jars.is_empty() {
        let natives_dir = game_dir.join("versions").join(&child.id).join("natives");
        let _ = fs::create_dir_all(&natives_dir);
        on_progress(DownloadProgress {
            current_file: format!("{} архивов", native_jars.len()),
            done: 0,
            total: native_jars.len(),
            speed_bps: 0,
        });
        for jar in native_jars {
            if jar.is_file() {
                let _ = extract_natives_jar(&jar, &natives_dir);
            }
        }
    }

    Ok(())
}

fn run_parallel_downloads(
    tasks: Vec<DownloadTask>,
    verify_hashes: bool,
    workers: usize,
    cancel: &Arc<AtomicBool>,
    on_progress: &Arc<impl Fn(DownloadProgress) + Send + Sync + 'static>,
) -> Result<(), String> {
    let total = tasks.len();
    let queue = Arc::new(Mutex::new(tasks.into_iter()));
    let done = Arc::new(AtomicUsize::new(0));
    let bytes_dl = Arc::new(AtomicU64::new(0));
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let start = std::time::Instant::now();

    let mut handles = Vec::new();
    for _ in 0..workers {
        let queue = Arc::clone(&queue);
        let done = Arc::clone(&done);
        let bytes_dl = Arc::clone(&bytes_dl);
        let first_err = Arc::clone(&first_err);
        let cancel = Arc::clone(cancel);
        let on_progress = Arc::clone(on_progress);

        handles.push(thread::spawn(move || loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let task = {
                let mut q = queue.lock().unwrap();
                q.next()
            };
            let Some(task) = task else {
                break;
            };
            match download_single(&task.url, &task.dest, task.sha1.as_deref(), verify_hashes) {
                Ok(n) => {
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    let total_bytes = bytes_dl.fetch_add(n, Ordering::Relaxed) + n;
                    let elapsed = start.elapsed().as_secs_f64().max(0.05);
                    let speed = (total_bytes as f64 / elapsed) as u64;
                    on_progress(DownloadProgress {
                        current_file: task.label,
                        done: cur_done,
                        total,
                        speed_bps: speed,
                    });
                }
                Err(e) => {
                    let mut err_slot = first_err.lock().unwrap();
                    if err_slot.is_none() {
                        *err_slot = Some(format!("{} ({}): {}", task.label, task.url, e));
                    }
                    break;
                }
            }
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Загрузка отменена пользователем".to_string());
    }
    if let Some(err) = first_err.lock().unwrap().take() {
        return Err(err);
    }
    Ok(())
}

fn download_single(
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    verify: bool,
) -> Result<u64, String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir: {}", e))?;
    }

    let mut last_err = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            thread::sleep(std::time::Duration::from_millis(250 * attempt as u64));
        }
        let resp = match ureq::get(url)
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };
        let tmp = dest.with_extension("part");
        let mut reader = resp.into_reader();
        let mut file = match File::create(&tmp) {
            Ok(f) => f,
            Err(e) => return Err(format!("create tmp: {}", e)),
        };
        let written = match io::copy(&mut reader, &mut file) {
            Ok(n) => n,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                last_err = e.to_string();
                continue;
            }
        };
        drop(file);

        if verify {
            if let Some(exp) = expected_sha1 {
                if let Ok(actual) = file_sha1(&tmp) {
                    if !actual.eq_ignore_ascii_case(exp) {
                        let _ = fs::remove_file(&tmp);
                        last_err = format!("SHA1 mismatch (got {}, exp {})", actual, exp);
                        continue;
                    }
                }
            }
        }
        fs::rename(&tmp, dest).map_err(|e| format!("rename: {}", e))?;
        return Ok(written);
    }
    Err(last_err)
}

fn file_sha1(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 32 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn extract_natives_jar(jar_path: &Path, out_dir: &Path) -> Result<(), String> {
    let file = File::open(jar_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|error| error.to_string())?.to_string();
        if entry.is_dir() || name.starts_with("META-INF/") {
            continue;
        }
        let keep = name.ends_with(".so")
            || name.contains(".so.")
            || name.ends_with(".dll")
            || name.ends_with(".dylib");
        if !keep {
            continue;
        }
        let target = out_dir.join(
            Path::new(&name)
                .file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new(&name)),
        );
        if !target.is_file() {
            let mut out = File::create(&target).map_err(|e| e.to_string())?;
            io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
