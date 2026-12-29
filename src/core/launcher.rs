use crate::core::downloader::{maven_to_path, rules_allow};
use crate::core::ely::ensure_authlib_injector;
use crate::core::java::{gamemode_available, pick_best_java, JavaInstall};
use crate::core::milwhy_agent;
use crate::core::milwhy_api::{mc_supports_quick_play, QuickConnectTarget, MILWHY_API_URL};
use crate::models::account::{Account, AccountType};
use crate::models::config::{GpuMode, JvmPreset, LauncherConfig};
use crate::models::profile::ProfileOverrides;
use crate::models::version::{ModLoader, VersionJson};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Sender;
use std::thread;

#[derive(Debug, Clone)]
pub struct LaunchCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
    pub display_line: String,
}

pub fn build_launch_command(
    cfg: &LauncherConfig,
    account: &Account,
    child: &VersionJson,
    parent: Option<&VersionJson>,
    java_installs: &[JavaInstall],
    total_ram_mb: u32,
    profile: Option<&ProfileOverrides>,
    quick_connect: Option<&QuickConnectTarget>,
    ipc_session: Option<(u16, &str)>,
) -> Result<LaunchCommand, String> {
    let game_dir = cfg.game_dir_path();
    let instance_dir = profile
        .and_then(|p| p.custom_game_dir.as_deref())
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| cfg.instance_dir(&child.id));
    let _ = fs::create_dir_all(&instance_dir);
    let version_chain = collect_version_chain(&game_dir, child, parent);
    let milwhy_plan = milwhy_agent::build_plan(&version_chain, profile);

    let required_java = child
        .java_version
        .as_ref()
        .or_else(|| parent.and_then(|p| p.java_version.as_ref()))
        .map(|j| j.major_version)
        .unwrap_or(17);

    let effective_java_mode = profile
        .and_then(|p| p.custom_java_path.as_deref())
        .filter(|s| !s.trim().is_empty() && *s != "auto")
        .unwrap_or(&cfg.java_mode);
    let java_bin =
        pick_best_java(java_installs, effective_java_mode, required_java).ok_or_else(|| {
            "Java не найдена! Установите OpenJDK или укажите путь в настройках.".to_string()
        })?;

    let natives_dir = game_dir.join("versions").join(&child.id).join("natives");
    let _ = fs::create_dir_all(&natives_dir);

    let libs_dir = game_dir.join("libraries");
    let mut cp_entries: Vec<String> = Vec::new();
    let mut seen_ga = HashSet::new();

    for lib in child
        .libraries
        .iter()
        .chain(parent.into_iter().flat_map(|p| p.libraries.iter()))
    {
        if !rules_allow(lib.rules.as_deref()) {
            continue;
        }
        let parts: Vec<&str> = lib.name.split(':').collect();
        let dedupe_key = if parts.len() >= 4 {
            format!("{}:{}:{}", parts[0], parts[1], parts[3])
        } else if parts.len() >= 2 {
            format!("{}:{}", parts[0], parts[1])
        } else {
            lib.name.clone()
        };
        if !seen_ga.insert(dedupe_key) {
            continue;
        }
        let rel = lib
            .downloads
            .as_ref()
            .and_then(|d| d.artifact.as_ref())
            .and_then(|a| a.path.clone())
            .or_else(|| maven_to_path(&lib.name));
        if let Some(rel) = rel {
            let jar_path = libs_dir.join(&rel);
            if jar_path.is_file() {
                cp_entries.push(jar_path.to_string_lossy().to_string());
            }
        }
    }

    let client_id = child
        .jar
        .as_deref()
        .or_else(|| parent.map(|p| p.id.as_str()))
        .unwrap_or(&child.id);
    let child_jar = game_dir
        .join("versions")
        .join(&child.id)
        .join(format!("{}.jar", child.id));
    let base_jar = game_dir
        .join("versions")
        .join(client_id)
        .join(format!("{}.jar", client_id));
    let chosen_jar = if child_jar.is_file() {
        child_jar
    } else if base_jar.is_file() {
        base_jar
    } else {
        return Err(format!("Не найден client.jar для версии {}", child.id));
    };
    cp_entries.push(chosen_jar.to_string_lossy().to_string());

    let cp_sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = cp_entries.join(cp_sep);

    let main_class = child
        .main_class
        .as_deref()
        .or_else(|| parent.and_then(|p| p.main_class.as_deref()))
        .ok_or_else(|| "В JSON версии отсутствует mainClass".to_string())?;

    let assets_index = child
        .asset_index
        .as_ref()
        .map(|a| a.id.as_str())
        .or_else(|| child.assets.as_deref())
        .or_else(|| {
            parent
                .and_then(|p| p.asset_index.as_ref())
                .map(|a| a.id.as_str())
        })
        .or_else(|| parent.and_then(|p| p.assets.as_deref()))
        .unwrap_or("legacy");

    let mut vars: HashMap<&str, String> = HashMap::new();
    vars.insert("auth_player_name", account.username.clone());
    vars.insert("version_name", child.id.clone());
    vars.insert("game_directory", instance_dir.to_string_lossy().to_string());
    vars.insert(
        "assets_root",
        game_dir.join("assets").to_string_lossy().to_string(),
    );
    vars.insert(
        "game_assets",
        game_dir
            .join("assets")
            .join("virtual")
            .join("legacy")
            .to_string_lossy()
            .to_string(),
    );
    vars.insert("assets_index_name", assets_index.to_string());
    vars.insert("auth_uuid", account.uuid.clone());
    vars.insert("auth_access_token", account.display_token());
    vars.insert("clientid", "0".to_string());
    vars.insert("auth_xuid", "0".to_string());
    vars.insert("user_type", account.mojang_user_type().to_string());
    vars.insert(
        "version_type",
        child.kind.clone().unwrap_or_else(|| "release".to_string()),
    );
    vars.insert(
        "natives_directory",
        natives_dir.to_string_lossy().to_string(),
    );
    vars.insert("launcher_name", "MilwhyLauncher".to_string());
    vars.insert("launcher_version", env!("CARGO_PKG_VERSION").to_string());
    vars.insert("classpath", classpath.clone());
    vars.insert("classpath_separator", cp_sep.to_string());
    vars.insert("library_directory", libs_dir.to_string_lossy().to_string());
    vars.insert("user_properties", "{}".to_string());
    let eff_width = profile
        .and_then(|p| p.custom_width)
        .unwrap_or(cfg.window_width);
    let eff_height = profile
        .and_then(|p| p.custom_height)
        .unwrap_or(cfg.window_height);
    let eff_fullscreen = profile
        .and_then(|p| p.custom_fullscreen)
        .unwrap_or(cfg.fullscreen);
    vars.insert("resolution_width", eff_width.to_string());
    vars.insert("resolution_height", eff_height.to_string());

    let mut args: Vec<String> = Vec::new();

    let xmx = profile
        .and_then(|p| p.custom_memory_mb)
        .unwrap_or_else(|| cfg.effective_memory_mb(total_ram_mb))
        .clamp(512, total_ram_mb.max(1024));
    let xms = if cfg.max_xms {
        xmx
    } else {
        (xmx / 2).clamp(256, 1024)
    };
    args.push(format!("-Xms{}M", xms));
    args.push(format!("-Xmx{}M", xmx));

    match cfg.jvm_preset {
        JvmPreset::Off => {}
        JvmPreset::DefaultG1 => {
            for f in [
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+UseG1GC",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:MaxGCPauseMillis=50",
                "-XX:G1HeapRegionSize=32M",
                "-Dfml.ignoreInvalidMinecraftCertificates=true",
            ] {
                args.push(f.to_string());
            }
        }
        JvmPreset::Aikar => {
            for f in [
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+DisableExplicitGC",
                "-XX:+AlwaysPreTouch",
                "-XX:G1NewSizePercent=30",
                "-XX:G1MaxNewSizePercent=40",
                "-XX:G1HeapRegionSize=8M",
                "-XX:G1ReservePercent=20",
                "-XX:G1HeapWastePercent=5",
                "-XX:G1MixedGCCountTarget=4",
                "-XX:InitiatingHeapOccupancyPercent=15",
                "-XX:G1MixedGCLiveThresholdPercent=90",
                "-XX:G1RSetUpdatingPauseTimePercent=5",
                "-XX:SurvivorRatio=32",
                "-XX:+PerfDisableSharedMem",
                "-XX:MaxTenuringThreshold=1",
            ] {
                args.push(f.to_string());
            }
        }
        JvmPreset::GenerationalZgc => {
            args.push("-XX:+UseZGC".to_string());
            args.push("-XX:+ZGenerational".to_string());
            args.push("-XX:+UnlockExperimentalVMOptions".to_string());
        }
        JvmPreset::Custom => {}
    }

    for tok in split_args(&cfg.custom_jvm_args) {
        args.push(tok);
    }
    if let Some(p_jvm) = profile.and_then(|p| p.custom_jvm_args.as_deref()) {
        for tok in split_args(p_jvm) {
            args.push(tok);
        }
    }

    if (account.account_type == AccountType::ElyBy || account.use_ely_skin)
        && cfg.use_authlib_injector
    {
        if let Ok(agent_path) = ensure_authlib_injector() {
            let auth_url = if cfg.ely_auth_url.trim().is_empty() {
                "ely.by"
            } else {
                cfg.ely_auth_url.trim()
            };
            args.push(format!("-javaagent:{}={}", agent_path.display(), auth_url));
        }
    }

    if cfg.uses_milwhy_skins(account) {
        if let Ok(agent_path) = ensure_authlib_injector() {
            args.push(format!(
                "-javaagent:{}={}",
                agent_path.display(),
                MILWHY_API_URL
            ));
        }
        if let Some((mapped_version, url)) = milwhy_plan.mappings.as_ref() {
            match milwhy_agent::ensure_mappings(mapped_version, url) {
                Ok(path) => args.push(format!("-Dmilwhy.mappings={}", path.display())),
                Err(e) => eprintln!("[MILWHY] Маппинги версии не загружены: {e}"),
            }
        }
        match milwhy_plan.mode {
            milwhy_agent::MappingMode::Native => {
                args.push("-Dmilwhy.mode=native".to_string());
            }
            milwhy_agent::MappingMode::Intermediary => {
                args.push("-Dmilwhy.mode=intermediary".to_string());
            }
            milwhy_agent::MappingMode::None => {}
        }
        if let Some(platform_version) = milwhy_plan.platform_version.as_ref() {
            match milwhy_agent::ensure_platform_mappings(platform_version) {
                Ok(path) => args.push(format!("-Dmilwhy.platform={}", path.display())),
                Err(e) => eprintln!(
                    "[MILWHY] Платформенные маппинги {} не загружены: {e}",
                    platform_version
                ),
            }
        }
        if !milwhy_plan.tab_enabled {
            args.push("-Dmilwhy.tab=false".to_string());
        }
        if let Ok(agent_path) = milwhy_agent::ensure_agent() {
            args.push(format!(
                "-javaagent:{}={}",
                agent_path.display(),
                MILWHY_API_URL
            ));
        }
        if let Some(icon_version) = milwhy_plan.icon_version.as_ref() {
            if let Err(e) = milwhy_agent::install_icon_pack(&instance_dir, icon_version) {
                eprintln!("[MILWHY] Иконка TAB не установлена: {e}");
            }
        }
    }

    if matches!(milwhy_plan.loader, ModLoader::Fabric | ModLoader::Quilt) {
        args.push("-Dfabric.debug.disableClassPathIsolation=true".to_string());
    }
    args.push("-Dfile.encoding=UTF-8".to_string());
    if let Some((ipc_port, ipc_tok)) = ipc_session {
        args.push(format!("-Dmilwhy.ipc.port={}", ipc_port));
        args.push(format!("-Dmilwhy.ipc.token={}", ipc_tok));
    }

    let has_modern =
        child.arguments.is_some() || parent.and_then(|p| p.arguments.as_ref()).is_some();
    if has_modern {
        let mut jvm_args_json = Vec::new();
        if let Some(p) = parent {
            if let Some(a) = &p.arguments {
                jvm_args_json.extend(a.jvm.iter());
            }
        }
        if let Some(a) = &child.arguments {
            jvm_args_json.extend(a.jvm.iter());
        }
        let expanded = expand_json_args(&jvm_args_json, &vars, false);
        let has_cp = expanded.iter().any(|s| s == "-cp" || s == "-classpath");
        args.extend(expanded);
        if !has_cp {
            args.push(format!("-Djava.library.path={}", natives_dir.display()));
            args.push("-cp".to_string());
            args.push(classpath.clone());
        }
    } else {
        args.push(format!("-Djava.library.path={}", natives_dir.display()));
        args.push("-cp".to_string());
        args.push(classpath.clone());
    }

    args.push(main_class.to_string());

    if has_modern {
        let mut game_args_json = Vec::new();
        if let Some(p) = parent {
            if let Some(a) = &p.arguments {
                game_args_json.extend(a.game.iter());
            }
        }
        if let Some(a) = &child.arguments {
            game_args_json.extend(a.game.iter());
        }
        let expanded = expand_json_args(&game_args_json, &vars, true);
        args.extend(expanded);
    } else if let Some(legacy) = child
        .minecraft_arguments
        .as_deref()
        .or_else(|| parent.and_then(|p| p.minecraft_arguments.as_deref()))
    {
        for tok in legacy.split_whitespace() {
            args.push(substitute_vars(tok, &vars));
        }
    }

    if eff_fullscreen {
        if !args.iter().any(|a| a == "--fullscreen") {
            args.push("--fullscreen".to_string());
        }
    } else if !args.iter().any(|a| a == "--width") {
        args.push("--width".to_string());
        args.push(eff_width.to_string());
        args.push("--height".to_string());
        args.push(eff_height.to_string());
    }

    for tok in split_args(&cfg.custom_game_args) {
        args.push(tok);
    }
    if let Some(p_game) = profile.and_then(|p| p.custom_game_args.as_deref()) {
        for tok in split_args(p_game) {
            args.push(tok);
        }
    }
    if let Some(qc) = quick_connect {
        let host = qc.host.trim();
        if !host.is_empty() {
            if mc_supports_quick_play(&qc.mc_version) {
                args.push("--quickPlayMultiplayer".to_string());
                args.push(format!("{}:{}", host, qc.port));
            } else {
                args.push("--server".to_string());
                args.push(host.to_string());
                args.push("--port".to_string());
                args.push(qc.port.to_string());
            }
        }
    }

    let (program, final_args) = if cfg.use_gamemode && gamemode_available() {
        let mut wrapped = vec![java_bin.to_string_lossy().to_string()];
        wrapped.extend(args);
        ("gamemoderun".to_string(), wrapped)
    } else {
        (java_bin.to_string_lossy().to_string(), args)
    };

    let mut env = Vec::new();
    #[cfg(target_os = "linux")]
    match cfg.gpu_mode {
        GpuMode::Auto => {}
        GpuMode::Integrated => {
            env.push(("DRI_PRIME".to_string(), "0".to_string()));
        }
        GpuMode::Discrete => {
            env.push(("DRI_PRIME".to_string(), "1".to_string()));
            env.push(("__NV_PRIME_RENDER_OFFLOAD".to_string(), "1".to_string()));
            env.push((
                "__GLX_VENDOR_LIBRARY_NAME".to_string(),
                "nvidia".to_string(),
            ));
        }
    }

    let mut redacted = vec![program.clone()];
    let mut skip_next = false;
    for a in &final_args {
        if skip_next {
            redacted.push("<HIDDEN>".to_string());
            skip_next = false;
            continue;
        }
        if a == "--accessToken" {
            redacted.push(a.clone());
            skip_next = true;
        } else if a.len() > 260 && a.contains(':') {
            redacted.push(format!("<classpath: {} jars>", cp_entries.len()));
        } else {
            redacted.push(a.clone());
        }
    }

    Ok(LaunchCommand {
        program,
        args: final_args,
        env,
        cwd: instance_dir,
        display_line: redacted.join(" "),
    })
}

fn collect_version_chain(
    game_dir: &std::path::Path,
    child: &VersionJson,
    parent: Option<&VersionJson>,
) -> Vec<VersionJson> {
    let mut chain = Vec::new();
    let mut seen = HashSet::new();
    let mut current = Some(child.clone());
    while let Some(v) = current {
        if !seen.insert(v.id.clone()) {
            break;
        }
        let next_id = v.inherits_from.clone();
        chain.push(v);
        current = match next_id {
            Some(id) => {
                if let Some(p) = parent.filter(|p| p.id == id) {
                    Some(p.clone())
                } else {
                    crate::core::mojang::load_version_json(game_dir, &id).ok()
                }
            }
            None => None,
        };
    }
    if let Some(p) = parent {
        if !seen.contains(&p.id) {
            chain.push(p.clone());
        }
    }
    chain
}

fn expand_json_args(items: &[&Value], vars: &HashMap<&str, String>, is_game: bool) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(s) => {
                out.push(substitute_vars(s, vars));
            }
            Value::Object(map) => {
                let rules_ok = if let Some(Value::Array(arr)) = map.get("rules") {
                    let parsed: Vec<crate::models::version::RuleJson> = arr
                        .iter()
                        .filter_map(|v| serde_json::from_value(v.clone()).ok())
                        .collect();
                    if parsed
                        .iter()
                        .any(|r| r.features.as_ref().map(|f| !f.is_empty()).unwrap_or(false))
                    {
                        false
                    } else {
                        rules_allow(Some(&parsed))
                    }
                } else {
                    true
                };
                if !rules_ok {
                    continue;
                }
                match map.get("value") {
                    Some(Value::String(s)) => {
                        let v = substitute_vars(s, vars);
                        if !is_game || !v.is_empty() {
                            out.push(v);
                        }
                    }
                    Some(Value::Array(arr)) => {
                        for elem in arr {
                            if let Some(s) = elem.as_str() {
                                out.push(substitute_vars(s, vars));
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

fn substitute_vars(template: &str, vars: &HashMap<&str, String>) -> String {
    let mut result = template.to_string();
    for (k, v) in vars {
        let needle = format!("${{{}}}", k);
        if result.contains(&needle) {
            result = result.replace(&needle, v);
        }
    }
    result
}

fn split_args(input: &str) -> Vec<String> {
    input
        .split_whitespace()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub enum ProcessEvent {
    Log(String),
}

pub fn spawn_game(cmd: LaunchCommand, tx: Sender<ProcessEvent>) -> Result<Child, String> {
    let mut command = Command::new(&cmd.program);
    command
        .args(&cmd.args)
        .current_dir(&cmd.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in cmd.env {
        command.env(k, v);
    }

    let mut child = command
        .spawn()
        .map_err(|e| format!("Ошибка запуска {}: {}", cmd.program, e))?;

    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                if tx_out.send(ProcessEvent::Log(line)).is_err() {
                    break;
                }
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx;
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if tx_err
                    .send(ProcessEvent::Log(format!("[ERR] {}", line)))
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    Ok(child)
}
