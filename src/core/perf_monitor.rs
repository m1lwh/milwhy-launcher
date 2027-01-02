use crate::core::milwhy_api::{self, MonitorAction, MonitorAiResponse, MILWHY_API_URL};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChatThread {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub build_id: String,
    pub mc_version: String,
    pub created_at: u64,
    pub messages: Vec<AiChatMessage>,
    #[serde(default)]
    pub actions: Vec<MonitorAction>,
}

fn ai_chats_path() -> std::path::PathBuf {
    crate::core::storage::config_dir().join("ai_chats.json")
}

pub fn load_ai_chats() -> Vec<AiChatThread> {
    let raw = match fs::read_to_string(ai_chats_path()) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    serde_json::from_str::<Vec<AiChatThread>>(&raw).unwrap_or_default()
}

pub fn save_ai_chats(chats: &[AiChatThread]) {
    let to_save: Vec<&AiChatThread> = chats
        .iter()
        .filter(|c| c.kind == "monitor" || c.messages.iter().any(|m| m.role == "user"))
        .collect();
    let path = ai_chats_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&to_save) {
        let _ = fs::write(path, json);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorSample {
    pub elapsed_secs: f32,
    pub cpu_pct: f32,
    pub ram_mb: f32,
    pub fps: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct MonitorReport {
    pub build_id: String,
    pub mc_version: String,
    pub duration_secs: u64,
    pub samples: Vec<MonitorSample>,
    pub avg_cpu: f32,
    pub peak_cpu: f32,
    pub avg_ram_mb: f32,
    pub peak_ram_mb: f32,
    pub avg_fps: Option<f32>,
    pub min_fps: Option<f32>,
    pub lag_warnings: usize,
    pub ai_loading: bool,
    pub ai_text: String,
    pub ai_actions: Vec<MonitorAction>,
    pub ai_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorAccess {
    Owner,
    Plus,
    TrialAvailable,
    Locked,
}

impl MonitorAccess {
    pub fn can_use(self) -> bool {
        !matches!(self, MonitorAccess::Locked)
    }
}

#[cfg(target_os = "linux")]
pub fn sample_process(pid: u32, prev: Option<(u64, u64)>) -> (f32, f32, Option<(u64, u64)>) {
    let mut ram_mb = 0.0f32;
    if let Ok(status) = fs::read_to_string(format!("/proc/{}/status", pid)) {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(kb_str) = rest.split_whitespace().next() {
                    if let Ok(kb) = kb_str.parse::<f32>() {
                        ram_mb = kb / 1024.0;
                    }
                }
                break;
            }
        }
    }

    let mut proc_ticks: Option<u64> = None;
    if let Ok(stat) = fs::read_to_string(format!("/proc/{}/stat", pid)) {
        if let Some(rparen) = stat.rfind(')') {
            let fields: Vec<&str> = stat[rparen + 2..].split_whitespace().collect();
            if fields.len() > 14 {
                let utime = fields[11].parse::<u64>().unwrap_or(0);
                let stime = fields[12].parse::<u64>().unwrap_or(0);
                let cutime = fields[13].parse::<u64>().unwrap_or(0);
                let cstime = fields[14].parse::<u64>().unwrap_or(0);
                proc_ticks = Some(utime + stime + cutime + cstime);
            }
        }
    }

    let mut total_ticks: Option<u64> = None;
    if let Ok(proc_stat) = fs::read_to_string("/proc/stat") {
        if let Some(cpu_line) = proc_stat.lines().next() {
            let sum: u64 = cpu_line
                .split_whitespace()
                .skip(1)
                .filter_map(|s| s.parse::<u64>().ok())
                .sum();
            total_ticks = Some(sum);
        }
    }

    let mut cpu_pct = 0.0f32;
    let next_prev = match (proc_ticks, total_ticks) {
        (Some(pt), Some(tt)) => {
            if let Some((prev_pt, prev_tt)) = prev {
                let d_proc = pt.saturating_sub(prev_pt) as f32;
                let d_total = tt.saturating_sub(prev_tt) as f32;
                if d_total > 0.0 {
                    let cores = std::thread::available_parallelism()
                        .map(|n| n.get() as f32)
                        .unwrap_or(1.0);
                    cpu_pct = ((d_proc / d_total) * 100.0 * cores).clamp(0.0, 100.0 * cores);
                }
            }
            Some((pt, tt))
        }
        _ => prev,
    };

    (cpu_pct, ram_mb, next_prev)
}

#[cfg(not(target_os = "linux"))]
pub fn sample_process(_pid: u32, prev: Option<(u64, u64)>) -> (f32, f32, Option<(u64, u64)>) {
    (0.0, 0.0, prev)
}

pub fn parse_fps_from_log(line: &str) -> Option<f32> {
    let lower = line.to_lowercase();
    if let Some(idx) = lower.find("fps") {
        let before = lower[..idx].trim_end();
        let num_str: String = before
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if let Ok(v) = num_str.parse::<f32>() {
            if (1.0..=2000.0).contains(&v) {
                return Some(v);
            }
        }
    }
    None
}

fn sanitize_line(line: &str) -> String {
    let mut s = line.to_string();
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            s = s.replace(&home, "~");
        }
    }
    for marker in ["accessToken", "refresh_token", "clientToken", "Authorization:"] {
        if s.contains(marker) {
            return "[строка скрыта: содержит данные авторизации]".to_string();
        }
    }
    s
}

pub fn build_report_skeleton(
    build_id: String,
    mc_version: String,
    duration_secs: u64,
    samples: Vec<MonitorSample>,
    lag_warnings: usize,
) -> MonitorReport {
    let (avg_cpu, peak_cpu, avg_ram, peak_ram) = if samples.is_empty() {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        let n = samples.len() as f32;
        let sum_cpu: f32 = samples.iter().map(|s| s.cpu_pct).sum();
        let max_cpu: f32 = samples.iter().map(|s| s.cpu_pct).fold(0.0, f32::max);
        let sum_ram: f32 = samples.iter().map(|s| s.ram_mb).sum();
        let max_ram: f32 = samples.iter().map(|s| s.ram_mb).fold(0.0, f32::max);
        (sum_cpu / n, max_cpu, sum_ram / n, max_ram)
    };
    let fps_vals: Vec<f32> = samples.iter().filter_map(|s| s.fps).collect();
    let (avg_fps, min_fps) = if fps_vals.is_empty() {
        (None, None)
    } else {
        let sum: f32 = fps_vals.iter().sum();
        let mn: f32 = fps_vals.iter().copied().fold(f32::INFINITY, f32::min);
        (Some(sum / fps_vals.len() as f32), Some(mn))
    };

    MonitorReport {
        build_id,
        mc_version,
        duration_secs,
        samples,
        avg_cpu,
        peak_cpu,
        avg_ram_mb: avg_ram,
        peak_ram_mb: peak_ram,
        avg_fps,
        min_fps,
        lag_warnings,
        ai_loading: true,
        ai_text: String::new(),
        ai_actions: Vec::new(),
        ai_error: None,
    }
}

pub fn build_logs_excerpt(logs: &[String]) -> String {
    let mut important: Vec<String> = Vec::new();
    for line in logs {
        let l = line.to_lowercase();
        if l.contains("error")
            || l.contains("warn")
            || l.contains("exception")
            || l.contains("can't keep up")
            || l.contains("outofmemory")
            || l.contains("gc ")
            || l.contains("shader")
            || l.contains("opengl")
            || l.contains("fps")
            || l.contains("lag")
        {
            important.push(sanitize_line(line));
        }
    }
    if important.len() > 140 {
        let start = important.len() - 140;
        important = important[start..].to_vec();
    }
    let tail_start = logs.len().saturating_sub(120);
    let tail: Vec<String> = logs[tail_start..].iter().map(|s| sanitize_line(s)).collect();

    let mut excerpt = String::new();
    if !important.is_empty() {
        excerpt.push_str("=== ВАЖНЫЕ СТРОКИ (WARN/ERROR/LAG/GC/OPENGL) ===\n");
        for l in important {
            if excerpt.len() > 14_000 {
                break;
            }
            excerpt.push_str(&l);
            excerpt.push('\n');
        }
    }
    excerpt.push_str("\n=== ПОСЛЕДНИЕ СТРОКИ ЛОГА ===\n");
    for l in tail {
        if excerpt.len() > 24_000 {
            break;
        }
        excerpt.push_str(&l);
        excerpt.push('\n');
    }
    excerpt
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_logs_via_backend(
    build_id: &str,
    mc_version: &str,
    duration_secs: u64,
    avg_cpu: f32,
    peak_cpu: f32,
    avg_ram_mb: f32,
    peak_ram_mb: f32,
    avg_fps: Option<f32>,
    min_fps: Option<f32>,
    lag_warnings: usize,
    logs: &[String],
    current_java: &str,
    current_ram_mb: u32,
    current_jvm_preset: &str,
    installed_mods: &[String],
) -> Result<MonitorAiResponse, String> {
    let excerpt = build_logs_excerpt(logs);
    milwhy_api::analyze_monitor_session(
        MILWHY_API_URL,
        build_id,
        mc_version,
        duration_secs,
        avg_cpu,
        peak_cpu,
        avg_ram_mb,
        peak_ram_mb,
        avg_fps,
        min_fps,
        lag_warnings,
        &excerpt,
        current_java,
        current_ram_mb,
        current_jvm_preset,
        installed_mods,
    )
}
