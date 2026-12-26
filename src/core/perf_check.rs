use crate::core::java::JavaInstall;
use crate::models::config::{GpuMode, JvmPreset, LauncherConfig};
use crate::models::profile::infer_mc_from_id;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct PerfReport {
    pub reasons: Vec<String>,
    pub rec_gpu: Option<GpuMode>,
    pub rec_memory_mb: Option<u32>,
    pub rec_jvm: Option<JvmPreset>,
    pub rec_gamemode: Option<bool>,
    pub rec_max_xms: Option<bool>,
}

impl PerfReport {
    pub fn has_issues(&self) -> bool {
        !self.reasons.is_empty()
    }
}

#[derive(Debug, Default)]
struct GpuInventory {
    has_intel_or_igpu: bool,
    has_discrete: bool,
    discrete_name: String,
    using_nouveau: bool,
}

fn detect_gpus() -> GpuInventory {
    let mut inv = GpuInventory::default();
    let Ok(rd) = fs::read_dir("/sys/class/drm") else {
        return inv;
    };
    let mut card_count = 0usize;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev_dir = entry.path().join("device");
        let vendor = fs::read_to_string(dev_dir.join("vendor"))
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let driver = fs::read_link(dev_dir.join("driver"))
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        card_count += 1;

        match vendor.as_str() {
            "0x8086" => inv.has_intel_or_igpu = true,
            "0x10de" => {
                inv.has_discrete = true;
                inv.discrete_name = "NVIDIA".to_string();
                if driver == "nouveau" {
                    inv.using_nouveau = true;
                }
            }
            "0x1002" => {
                if card_count > 1 || inv.has_intel_or_igpu {
                    inv.has_discrete = true;
                    inv.discrete_name = "AMD".to_string();
                }
            }
            _ => {}
        }
    }
    inv
}

fn required_java_for_mc(mc_ver: &str) -> u32 {
    if mc_ver.starts_with("1.16")
        || mc_ver.starts_with("1.15")
        || mc_ver.starts_with("1.14")
        || mc_ver.starts_with("1.13")
        || mc_ver.starts_with("1.12")
        || mc_ver.starts_with("1.11")
        || mc_ver.starts_with("1.10")
        || mc_ver.starts_with("1.9")
        || mc_ver.starts_with("1.8")
        || mc_ver.starts_with("1.7")
    {
        8
    } else if mc_ver.starts_with("1.17")
        || mc_ver.starts_with("1.18")
        || mc_ver.starts_with("1.19")
        || mc_ver.starts_with("1.20.0")
        || mc_ver.starts_with("1.20.1")
        || mc_ver.starts_with("1.20.2")
        || mc_ver.starts_with("1.20.3")
        || mc_ver.starts_with("1.20.4")
    {
        17
    } else {
        21
    }
}

pub fn analyze_launch_config(
    cfg: &LauncherConfig,
    version_id: &str,
    java_installs: &[JavaInstall],
    gamemode_ok: bool,
    total_ram_mb: u32,
) -> PerfReport {
    let mut report = PerfReport {
        reasons: Vec::new(),
        rec_gpu: None,
        rec_memory_mb: None,
        rec_jvm: None,
        rec_gamemode: None,
        rec_max_xms: None,
    };

    let mc_ver = infer_mc_from_id(version_id);
    let gpus = detect_gpus();

    if gpus.has_discrete && cfg.gpu_mode == GpuMode::Integrated {
        report.reasons.push(format!(
            "Выбрана встроенная видеокарта, хотя в системе есть дискретная ({})",
            gpus.discrete_name
        ));
        report.rec_gpu = Some(GpuMode::Discrete);
    }
    if gpus.using_nouveau {
        report.reasons.push(
            "Обнаружен открытый драйвер nouveau для NVIDIA - проприетарный драйвер даст значительно выше FPS"
                .to_string(),
        );
    }

    if gamemode_ok && !cfg.use_gamemode {
        report
            .reasons
            .push("Выключен Feral GameMode (доступен в системе)".to_string());
        report.rec_gamemode = Some(true);
    }

    if matches!(cfg.jvm_preset, JvmPreset::Off) {
        report
            .reasons
            .push("Отключены оптимизированные флаги JVM (G1GC / Aikar)".to_string());
        report.rec_jvm = Some(JvmPreset::DefaultG1);
    }

    let eff_ram = cfg.effective_memory_mb(total_ram_mb);
    let rec_ram = cfg.recommended_memory_mb(total_ram_mb);
    let is_modded = {
        let l = version_id.to_lowercase();
        l.contains("fabric") || l.contains("forge") || l.contains("neoforge") || l.contains("quilt")
    };
    let min_good = if is_modded { 2048 } else { 1536 };
    if eff_ram < min_good {
        report.reasons.push(format!(
            "Выделено мало ОЗУ ({} MB) - рекомендуется {} MB",
            eff_ram, rec_ram
        ));
        report.rec_memory_mb = Some(rec_ram);
    } else if total_ram_mb >= 4096 && eff_ram > (total_ram_mb * 4 / 5) {
        report.reasons.push(format!(
            "Выделено слишком много ОЗУ ({} MB из {} MB) - возможны фризы из-за swap",
            eff_ram, total_ram_mb
        ));
        report.rec_memory_mb = Some(rec_ram);
    }

    if total_ram_mb >= 6144 && !cfg.max_xms {
        report
            .reasons
            .push("Выключена опция Xms = Xmx (помогает убрать микрофризы GC)".to_string());
        report.rec_max_xms = Some(true);
    }

    let req_java = required_java_for_mc(&mc_ver);
    if cfg.java_mode != "auto" && !cfg.java_mode.trim().is_empty() {
        let p = Path::new(cfg.java_mode.trim());
        if let Some(inst) = java_installs.iter().find(|j| j.path == p) {
            if (req_java == 8 && inst.major >= 17) || (req_java >= 21 && inst.major < 21) {
                report.reasons.push(format!(
                    "Выбранная Java {} не оптимальна для Minecraft {} (рекомендуется Java {})",
                    inst.major, mc_ver, req_java
                ));
            }
        }
    } else if req_java == 8 && !java_installs.iter().any(|j| j.major == 8) {
        report.reasons.push(format!(
            "Для старой версии {} не найдена Java 8 (можно скачать в Настройках)",
            mc_ver
        ));
    }

    report
}
