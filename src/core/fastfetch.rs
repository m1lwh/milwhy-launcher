use super::fastfetch_logos::embedded_logo;
use serde_json::Value;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct LogoChip {
    pub ch: char,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub title: String,
    pub os_name: String,
    pub os_id: String,
    pub palette: Vec<[u8; 3]>,
    pub logo: Vec<Vec<LogoChip>>,
    pub details: Vec<(String, String)>,
}

impl SystemInfo {
    pub fn primary(&self) -> [u8; 3] {
        self.palette
            .first()
            .copied()
            .unwrap_or([86, 182, 255])
    }

    pub fn secondary(&self) -> [u8; 3] {
        self.palette
            .get(1)
            .copied()
            .unwrap_or([235, 235, 245])
    }

    pub fn plain_text(&self) -> String {
        let title = if self.title.is_empty() {
            "milwhy"
        } else {
            &self.title
        };
        let mut out = String::new();
        out.push_str(title);
        out.push('\n');
        out.push_str(&"-".repeat(title.chars().count()));
        out.push('\n');
        for (key, value) in &self.details {
            out.push_str(key);
            out.push_str(": ");
            out.push_str(value);
            out.push('\n');
        }
        out
    }
}

static SLOT: OnceLock<Arc<Mutex<Option<SystemInfo>>>> = OnceLock::new();

/// Returns a shared slot that is filled in the background on first access.
pub fn shared() -> Arc<Mutex<Option<SystemInfo>>> {
    SLOT.get_or_init(|| {
        let slot = Arc::new(Mutex::new(None));
        let out = slot.clone();
        let _ = std::thread::Builder::new()
            .name("milwhy-fastfetch".to_string())
            .spawn(move || {
                let info = detect();
                if let Ok(mut guard) = out.lock() {
                    *guard = Some(info);
                }
            });
        slot
    })
    .clone()
}

pub fn detect() -> SystemInfo {
    if let Some(info) = detect_fastfetch() {
        return info;
    }
    detect_native()
}

fn detect_fastfetch() -> Option<SystemInfo> {
    let raw = run_fastfetch(&["--format", "json"], Duration::from_secs(4))?;
    let arr: Vec<Value> = serde_json::from_slice(&raw).ok()?;
    let mut info = parse_fastfetch_json(&arr)?;
    let palette = palette_for(&info.os_id);
    info.palette = palette.clone();

    let mut logo = fetch_fastfetch_logo(&info.os_id, &palette);
    if logo.is_none() {
        let key = logo_key(&info.os_id);
        if key != info.os_id {
            logo = fetch_fastfetch_logo(key, &palette);
        }
    }
    if logo.is_none() {
        logo = Some(embedded_colored_logo(&info.os_id, &palette));
    }
    info.logo = logo.unwrap_or_default();
    Some(info)
}

fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn run_fastfetch(args: &[&str], timeout: Duration) -> Option<Vec<u8>> {
    let mut cmd = hidden_command("fastfetch");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if !status.success() {
                    return None;
                }
                let out = child.wait_with_output().ok()?;
                return Some(out.stdout);
            }
            Ok(None) => {
                if started.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn parse_fastfetch_json(arr: &[Value]) -> Option<SystemInfo> {
    let mut title = String::new();
    let mut os_id = String::new();
    let mut os_name = String::new();
    let mut details: Vec<(String, String)> = Vec::new();

    let arch = arr
        .iter()
        .find(|x| jstr(x, "type") == "Kernel")
        .and_then(|x| x.get("result"))
        .map(|r| jstr(r, "architecture").to_string())
        .unwrap_or_default();

    for item in arr {
        let ty = jstr(item, "type");
        let Some(res) = item.get("result") else {
            continue;
        };
        if res.is_null() {
            continue;
        }
        match ty {
            "Title" => {
                let user = jstr(res, "userName");
                let host = jstr(res, "hostName");
                if !host.is_empty() {
                    title = if user.is_empty() {
                        host.to_string()
                    } else {
                        format!("{}@{}", user, host)
                    };
                }
            }
            "OS" => {
                os_id = jstr(res, "id").to_lowercase();
                let pretty = jstr(res, "prettyName").trim();
                let name = jstr(res, "name").trim();
                let version = jstr(res, "version").trim();
                os_name = if !pretty.is_empty() {
                    pretty.to_string()
                } else if !name.is_empty() {
                    if version.is_empty() || name.contains(version) {
                        name.to_string()
                    } else {
                        format!("{} {}", name, version)
                    }
                } else {
                    "Unknown OS".to_string()
                };
                let mut val = os_name.clone();
                if !arch.is_empty() && !val.to_lowercase().contains(&arch.to_lowercase()) {
                    val.push(' ');
                    val.push_str(&arch);
                }
                details.push(("OS".to_string(), val));
            }
            "Host" => {
                let name = jstr(res, "name").trim();
                let vendor = jstr(res, "vendor").trim();
                let val = if !name.is_empty() { name } else { vendor };
                if !val.is_empty() {
                    details.push(("Host".to_string(), val.to_string()));
                }
            }
            "Kernel" => {
                let name = jstr(res, "name").trim();
                let release = jstr(res, "release").trim();
                let val = format!("{} {}", name, release).trim().to_string();
                if !val.is_empty() {
                    details.push(("Kernel".to_string(), val));
                }
            }
            "Uptime" => {
                let ms = jnum(res, "uptime");
                if ms > 0.0 {
                    details.push(("Uptime".to_string(), format_uptime((ms / 1000.0) as u64)));
                }
            }
            "Packages" => {
                if let Some(val) = format_packages(res) {
                    details.push(("Packages".to_string(), val));
                }
            }
            "Shell" => {
                let name = jstr(res, "prettyName").trim();
                let version = jstr(res, "version").trim();
                let val = if name.is_empty() {
                    String::new()
                } else if version.is_empty() {
                    name.to_string()
                } else {
                    format!("{} {}", name, version)
                };
                if !val.is_empty() {
                    details.push(("Shell".to_string(), val));
                }
            }
            "Display" => {
                if let Some(val) = format_display(res) {
                    details.push(("Display".to_string(), val));
                }
            }
            "DE" => {
                let val = plain_value(res);
                if !val.is_empty() {
                    details.push(("DE".to_string(), val));
                }
            }
            "WM" => {
                let name = jstr(res, "prettyName");
                let name = if name.is_empty() {
                    jstr(res, "processName")
                } else {
                    name
                };
                let proto = jstr(res, "protocolName");
                let val = if name.is_empty() {
                    String::new()
                } else if proto.is_empty() {
                    name.to_string()
                } else {
                    format!("{} ({})", name, proto)
                };
                if !val.is_empty() {
                    details.push(("WM".to_string(), val));
                }
            }
            "WMTheme" | "Theme" | "Icons" => {
                let val = plain_value(res);
                if !val.is_empty() {
                    details.push((ty.to_string(), val));
                }
            }
            "Font" => {
                let display = jstr(res, "display").trim();
                let val = if !display.is_empty() {
                    display.to_string()
                } else {
                    let mut fonts: Vec<String> = Vec::new();
                    if let Some(list) = res.get("fonts").and_then(Value::as_array) {
                        for f in list {
                            if let Some(s) = f.as_str() {
                                let s = s.trim();
                                if !s.is_empty() && !fonts.iter().any(|x| x == s) {
                                    fonts.push(s.to_string());
                                }
                            }
                        }
                    }
                    fonts.join(", ")
                };
                if !val.is_empty() {
                    details.push(("Font".to_string(), val));
                }
            }
            "Cursor" => {
                let theme = jstr(res, "theme").trim();
                let size = jstr(res, "size").trim();
                let val = match (theme.is_empty(), size.is_empty()) {
                    (false, false) => format!("{} ({}px)", theme, size),
                    (false, true) => theme.to_string(),
                    (true, false) => format!("{}px", size),
                    (true, true) => String::new(),
                };
                if !val.is_empty() {
                    details.push(("Cursor".to_string(), val));
                }
            }
            "Terminal" => {
                let name = jstr(res, "prettyName").trim();
                if !name.is_empty() {
                    details.push(("Terminal".to_string(), name.to_string()));
                }
            }
            "TerminalFont" => {
                let val = plain_value(res);
                if !val.is_empty() {
                    details.push(("Terminal Font".to_string(), val));
                }
            }
            "CPU" => {
                if let Some(val) = format_cpu(res) {
                    details.push(("CPU".to_string(), val));
                }
            }
            "GPU" => {
                if let Some(val) = format_gpu(res) {
                    details.push(("GPU".to_string(), val));
                }
            }
            "Memory" => {
                if let Some(val) = format_memory(res) {
                    details.push(("Memory".to_string(), val));
                }
            }
            "Swap" => {
                if let Some(val) = format_memory(res) {
                    details.push(("Swap".to_string(), val));
                }
            }
            "Disk" => {
                if let Some((label, val)) = format_disk(res) {
                    details.push((label, val));
                }
            }
            "LocalIp" => {
                if let Some(val) = format_local_ip(res) {
                    details.push(("Local IP".to_string(), val));
                }
            }
            "Battery" => {
                if let Some(val) = format_battery(res) {
                    details.push(("Battery".to_string(), val));
                }
            }
            "PowerAdapter" => {
                if let Some(val) = format_power_adapter(res) {
                    details.push(("Power Adapter".to_string(), val));
                }
            }
            "Locale" => {
                if let Some(s) = res.as_str() {
                    let s = s.trim();
                    if !s.is_empty() {
                        details.push(("Locale".to_string(), s.to_string()));
                    }
                }
            }
            _ => {}
        }
    }

    if os_id.is_empty() && os_name.is_empty() && details.is_empty() && title.is_empty() {
        return None;
    }
    if title.is_empty() {
        title = native_title();
    }
    if os_id.is_empty() {
        os_id = std::env::consts::OS.to_string();
    }
    if os_name.is_empty() {
        os_name = os_id.clone();
    }
    Some(SystemInfo {
        title,
        os_name,
        os_id,
        palette: palette_for("linux"),
        logo: Vec::new(),
        details,
    })
}

fn jstr<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn jnum(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn plain_value(v: &Value) -> String {
    fn collect(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                let s = s.trim();
                if !s.is_empty() && !out.iter().any(|x| x == s) {
                    out.push(s.to_string());
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    collect(item, out);
                }
            }
            Value::Object(map) => {
                for val in map.values() {
                    collect(val, out);
                }
            }
            _ => {}
        }
    }
    let mut items = Vec::new();
    collect(v, &mut items);
    items.join(", ")
}

fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{} {}", days, if days == 1 { "day" } else { "days" }));
    }
    if hours > 0 || days > 0 {
        parts.push(format!("{} {}", hours, if hours == 1 { "hour" } else { "hours" }));
    }
    parts.push(format!("{} {}", mins, if mins == 1 { "min" } else { "mins" }));
    parts.join(", ")
}

fn format_packages(res: &Value) -> Option<String> {
    let obj = res.as_object()?;
    let known: &[(&str, &str)] = &[
        ("dpkg", "dpkg"),
        ("rpm", "rpm"),
        ("pacman", "pacman"),
        ("apk", "apk"),
        ("flatpakSystem", "flatpak-system"),
        ("flatpakUser", "flatpak-user"),
        ("snap", "snap"),
        ("brew", "brew"),
        ("brewCask", "brew-cask"),
        ("nixSystem", "nix-system"),
        ("nixUser", "nix-user"),
        ("nixDefault", "nix-default"),
        ("emerge", "emerge"),
        ("eopkg", "eopkg"),
        ("choco", "choco"),
        ("winget", "winget"),
        ("scoop", "scoop"),
        ("guixSystem", "guix-system"),
        ("guixUser", "guix-user"),
        ("guixHome", "guix-home"),
        ("mport", "mport"),
        ("hpkgSystem", "hpkg-system"),
        ("hpkgUser", "hpkg-user"),
    ];
    let mut parts = Vec::new();
    for (key, label) in known {
        if let Some(n) = obj.get(*key).and_then(Value::as_u64) {
            if n > 0 {
                parts.push(format!("{} ({})", n, label));
            }
        }
    }
    if parts.is_empty() {
        if let Some(n) = obj.get("all").and_then(Value::as_u64) {
            if n > 0 {
                parts.push(n.to_string());
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

fn format_display(res: &Value) -> Option<String> {
    let arr = res.as_array()?;
    let d = arr
        .iter()
        .find(|d| d.get("primary").and_then(Value::as_bool) == Some(true))
        .or_else(|| arr.first())?;
    let w = d
        .pointer("/scaled/width")
        .and_then(Value::as_u64)
        .or_else(|| d.pointer("/output/width").and_then(Value::as_u64))?;
    let h = d
        .pointer("/scaled/height")
        .and_then(Value::as_u64)
        .or_else(|| d.pointer("/output/height").and_then(Value::as_u64))?;
    let refresh = d
        .pointer("/output/refreshRate")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if refresh > 0.5 {
        Some(format!("{}x{} @ {} Hz", w, h, refresh.round() as u64))
    } else {
        Some(format!("{}x{}", w, h))
    }
}

fn format_cpu(res: &Value) -> Option<String> {
    let name = jstr(res, "cpu").trim();
    if name.is_empty() {
        return None;
    }
    let mut out = name.to_string();
    let cores = res
        .pointer("/cores/logical")
        .and_then(Value::as_u64)
        .or_else(|| res.pointer("/cores/physical").and_then(Value::as_u64))
        .unwrap_or(0);
    if cores > 0 {
        out.push_str(&format!(" ({})", cores));
    }
    let max = res
        .pointer("/frequency/max")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if max > 0.0 {
        out.push_str(&format!(" @ {:.2} GHz", max / 1000.0));
    }
    Some(out)
}

fn format_gpu(res: &Value) -> Option<String> {
    let arr = res.as_array()?;
    let mut names: Vec<String> = Vec::new();
    for g in arr {
        let name = jstr(g, "name").trim();
        if name.is_empty() {
            continue;
        }
        let vendor = jstr(g, "vendor").trim();
        let item = if !vendor.is_empty()
            && !name.to_lowercase().contains(&vendor.to_lowercase())
        {
            format!("{} {}", vendor, name)
        } else {
            name.to_string()
        };
        if !names.iter().any(|x| x == &item) {
            names.push(item);
        }
    }
    if names.is_empty() {
        None
    } else {
        Some(names.join(", "))
    }
}

fn format_memory(res: &Value) -> Option<String> {
    let total = jnum(res, "total");
    let used = jnum(res, "used");
    if total <= 0.0 {
        return None;
    }
    let pct = (used / total * 100.0).clamp(0.0, 100.0);
    Some(format!(
        "{} / {} ({:.0}%)",
        format_bytes(used),
        format_bytes(total),
        pct
    ))
}

fn format_disk(res: &Value) -> Option<(String, String)> {
    let arr = res.as_array()?;
    let d = arr
        .iter()
        .find(|d| jstr(d, "mountpoint") == "/")
        .or_else(|| arr.first())?;
    let mount = jstr(d, "mountpoint");
    let mount = if mount.is_empty() { "/" } else { mount };
    let total = d.pointer("/bytes/total").and_then(Value::as_f64).unwrap_or(0.0);
    let used = d.pointer("/bytes/used").and_then(Value::as_f64).unwrap_or(0.0);
    if total <= 0.0 {
        return None;
    }
    let fs = jstr(d, "filesystem").trim();
    let mut val = format!(
        "{} / {} ({:.0}%)",
        format_bytes(used),
        format_bytes(total),
        (used / total * 100.0).clamp(0.0, 100.0)
    );
    if !fs.is_empty() {
        val.push_str(" - ");
        val.push_str(fs);
    }
    Some((format!("Disk ({})", mount), val))
}

fn format_local_ip(res: &Value) -> Option<String> {
    let arr = res.as_array()?;
    let mut ips: Vec<String> = Vec::new();
    for item in arr {
        let ip = {
            let v4 = jstr(item, "ipv4").trim();
            if !v4.is_empty() {
                v4
            } else {
                jstr(item, "ipv6").trim()
            }
        };
        if !ip.is_empty() && !ips.iter().any(|x| x == ip) {
            ips.push(ip.to_string());
        }
    }
    if ips.is_empty() {
        None
    } else {
        Some(ips.join(", "))
    }
}

fn format_battery(res: &Value) -> Option<String> {
    let arr = res.as_array()?;
    let b = arr.first()?;
    let cap = b
        .get("capacity")
        .and_then(Value::as_f64)
        .or_else(|| b.pointer("/capacity").and_then(Value::as_f64))
        .unwrap_or(-1.0);
    let status = jstr(b, "status").trim();
    if cap >= 0.0 {
        let mut out = format!("{:.0}%", cap);
        if !status.is_empty() {
            out.push_str(&format!(" [{}]", status));
        }
        Some(out)
    } else if !status.is_empty() {
        Some(status.to_string())
    } else {
        None
    }
}

fn format_power_adapter(res: &Value) -> Option<String> {
    let arr = res.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let name = arr
        .iter()
        .map(|x| jstr(x, "name").trim())
        .find(|s| !s.is_empty());
    Some(name.unwrap_or("Connected").to_string())
}

fn format_bytes(bytes: f64) -> String {
    const KIB: f64 = 1024.0;
    let mib = bytes / (KIB * KIB);
    if mib >= 1024.0 {
        format!("{:.2} GiB", mib / 1024.0)
    } else if mib >= 1.0 {
        format!("{:.0} MiB", mib)
    } else {
        format!("{:.0} KiB", bytes / KIB)
    }
}

fn fetch_fastfetch_logo(os_id: &str, palette: &[[u8; 3]]) -> Option<Vec<Vec<LogoChip>>> {
    let mut candidates: Vec<String> = Vec::new();
    let trimmed = os_id.trim();
    if !trimmed.is_empty() {
        candidates.push(trimmed.to_string());
    }
    let key = logo_key(trimmed);
    if !candidates.iter().any(|x| x == key) {
        candidates.push(key.to_string());
    }
    for cand in candidates {
        let args = [
            "--logo",
            cand.as_str(),
            "--logo-type",
            "builtin",
            "--structure",
            "Title",
            "--pipe",
            "false",
            "--logo-padding",
            "0",
        ];
        if let Some(raw) = run_fastfetch(&args, Duration::from_secs(2)) {
            if let Some(logo) = parse_colored_logo(&raw, palette) {
                return Some(logo);
            }
        }
    }
    None
}

fn parse_colored_logo(bytes: &[u8], palette: &[[u8; 3]]) -> Option<Vec<Vec<LogoChip>>> {
    let text = String::from_utf8_lossy(bytes);
    let mut chars = text.chars().peekable();
    let mut lines: Vec<Vec<LogoChip>> = Vec::new();
    let mut cur: Vec<LogoChip> = Vec::new();
    let mut sgr: u8 = 37;

    while let Some(ch) = chars.next() {
        match ch {
            '\x1b' => {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    let mut params = String::new();
                    let mut final_ch = None;
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            final_ch = Some(c);
                            break;
                        }
                        params.push(c);
                    }
                    match final_ch {
                        Some('m') => apply_sgr(&params, &mut sgr),
                        _ => break,
                    }
                } else if chars.peek() == Some(&']') {
                    chars.next();
                    for c in chars.by_ref() {
                        if c == '\x07' {
                            break;
                        }
                    }
                } else {
                    let _ = chars.next();
                }
            }
            '\n' => {
                while matches!(cur.last(), Some(LogoChip { ch: ' ', .. })) {
                    cur.pop();
                }
                lines.push(std::mem::take(&mut cur));
            }
            '\r' => {}
            c if c.is_control() => {}
            c => cur.push(LogoChip {
                ch: c,
                color: ansi_rgb(sgr, palette),
            }),
        }
    }
    while matches!(cur.last(), Some(LogoChip { ch: ' ', .. })) {
        cur.pop();
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }
    while lines.first().map(|l| l.is_empty()).unwrap_or(false) {
        lines.remove(0);
    }
    if lines.iter().any(|l| !l.is_empty()) {
        Some(lines)
    } else {
        None
    }
}

fn apply_sgr(params: &str, sgr: &mut u8) {
    if params.is_empty() {
        *sgr = 37;
        return;
    }
    let codes: Vec<u8> = params
        .split(';')
        .filter_map(|p| p.parse::<u8>().ok())
        .collect();
    let mut i = 0;
    while i < codes.len() {
        let c = codes[i];
        match c {
            0 => *sgr = 37,
            30..=37 => *sgr = c,
            90..=97 => *sgr = c - 60,
            39 => *sgr = 37,
            38 => {
                if codes.get(i + 1) == Some(&5) {
                    if let Some(n) = codes.get(i + 2) {
                        *sgr = if *n >= 8 { 37 } else { 31 + (*n % 6) };
                    }
                    i += 2;
                } else if codes.get(i + 1) == Some(&2) {
                    i += 4;
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn ansi_rgb(sgr: u8, palette: &[[u8; 3]]) -> [u8; 3] {
    let primary = palette.first().copied().unwrap_or([86, 182, 255]);
    let secondary = palette.get(1).copied().unwrap_or([235, 235, 245]);
    match sgr {
        30 => [86, 92, 108],
        31..=36 => primary,
        37 => secondary,
        _ => secondary,
    }
}

fn embedded_colored_logo(os_id: &str, palette: &[[u8; 3]]) -> Vec<Vec<LogoChip>> {
    let key = logo_key(os_id);
    let raw = embedded_logo(key)
        .or_else(|| embedded_logo("linux"))
        .unwrap_or("  Linux  ");
    let primary = palette.first().copied().unwrap_or([86, 182, 255]);
    let secondary = palette.get(1).copied().unwrap_or([235, 235, 245]);
    raw.lines()
        .map(|line| {
            line.chars()
                .map(|ch| {
                    let color = match ch {
                        ' ' => secondary,
                        '$' | '@' | '#' | '%' | '&' | 'M' | 'W' | 'm' | 'w' => primary,
                        '.' | ',' | ':' | ';' | '\'' | '"' | '`' | '-' | '_' | '~' | '='
                        | '|' | '/' | '\\' | '(' | ')' | '[' | ']' | '<' | '>' | '+' | '*' => {
                            secondary
                        }
                        _ => primary,
                    };
                    LogoChip { ch, color }
                })
                .collect()
        })
        .collect()
}

pub fn logo_key(os_id: &str) -> &'static str {
    let id = os_id.trim().to_lowercase();
    let id = id.as_str();
    let exact = match id {
        "debian" | "deb" => Some("debian"),
        "ubuntu" => Some("ubuntu"),
        "linuxmint" | "mint" | "cinnamon" => Some("linuxmint"),
        "arch" | "archlinux" | "archlinuxarm" => Some("arch"),
        "manjaro" | "manjaro-arm" => Some("manjaro"),
        "endeavouros" => Some("endeavouros"),
        "fedora" | "fedora-linux" => Some("fedora"),
        "opensuse-tumbleweed" => Some("opensuse-tumbleweed"),
        "opensuse-leap" => Some("opensuse-leap"),
        "opensuse" | "suse" | "sles" | "sled" => Some("opensuse"),
        "kali" => Some("kali"),
        "gentoo" => Some("gentoo"),
        "nixos" | "nix" => Some("nixos"),
        "alpine" => Some("alpine"),
        "void" => Some("void"),
        "pop" => Some("pop"),
        "elementary" | "elementaryos" => Some("elementary"),
        "zorin" => Some("zorin"),
        "rocky" | "rockylinux" => Some("rocky"),
        "almalinux" | "alma" => Some("almalinux"),
        "centos" => Some("centos"),
        "rhel" | "redhat" | "redhatenterprise" => Some("rhel"),
        "android" => Some("android"),
        "windows" | "win32" | "msys" | "cygwin" => Some("windows"),
        "macos" | "osx" | "darwin" | "apple" => Some("macos"),
        "freebsd" => Some("freebsd"),
        "openbsd" => Some("openbsd"),
        "netbsd" => Some("netbsd"),
        "garuda" => Some("garuda"),
        "artix" => Some("artix"),
        "cachyos" => Some("cachyos"),
        "mx" | "mxlinux" => Some("mx"),
        "raspbian" | "raspberrypi" | "raspios" => Some("raspbian"),
        "parrot" => Some("parrot"),
        "tails" => Some("tails"),
        "deepin" => Some("deepin"),
        "kubuntu" => Some("kubuntu"),
        "lubuntu" => Some("lubuntu"),
        "xubuntu" | "budgie" => Some("ubuntu"),
        "solus" => Some("solus"),
        "linux" => Some("linux"),
        _ => None,
    };
    if let Some(k) = exact {
        return k;
    }
    if id.contains("windows") {
        "windows"
    } else if id.contains("macos") || id.contains("mac os") || id.contains("darwin") {
        "macos"
    } else if id.contains("debian") {
        "debian"
    } else if id.contains("ubuntu") {
        "ubuntu"
    } else if id.contains("mint") {
        "linuxmint"
    } else if id.contains("endeavour") {
        "endeavouros"
    } else if id.contains("manjaro") {
        "manjaro"
    } else if id.contains("arch") {
        "arch"
    } else if id.contains("fedora") {
        "fedora"
    } else if id.contains("suse") {
        "opensuse"
    } else if id.contains("kali") {
        "kali"
    } else if id.contains("gentoo") {
        "gentoo"
    } else if id.contains("nix") {
        "nixos"
    } else if id.contains("alpine") {
        "alpine"
    } else if id.contains("void") {
        "void"
    } else if id.contains("rocky") {
        "rocky"
    } else if id.contains("alma") {
        "almalinux"
    } else if id.contains("centos") {
        "centos"
    } else if id.contains("rhel") || id.contains("red hat") {
        "rhel"
    } else {
        "linux"
    }
}

fn palette_for(os_id: &str) -> Vec<[u8; 3]> {
    let key = logo_key(os_id);
    let (primary, secondary) = match key {
        "debian" => ([215, 10, 83], [235, 235, 242]),
        "ubuntu" => ([233, 84, 32], [245, 245, 245]),
        "linuxmint" => ([135, 208, 127], [245, 245, 245]),
        "arch" => ([23, 147, 209], [245, 245, 245]),
        "manjaro" => ([52, 190, 126], [245, 245, 245]),
        "endeavouros" => ([124, 85, 217], [245, 245, 245]),
        "fedora" => ([60, 110, 209], [245, 245, 245]),
        "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" => {
            ([115, 186, 44], [245, 245, 245])
        }
        "kali" => ([37, 117, 190], [245, 245, 245]),
        "gentoo" => ([129, 84, 171], [245, 245, 245]),
        "nixos" => ([82, 119, 195], [245, 245, 245]),
        "alpine" => ([13, 89, 169], [245, 245, 245]),
        "void" => ([63, 145, 90], [245, 245, 245]),
        "pop" => ([72, 186, 176], [245, 245, 245]),
        "elementary" => ([80, 160, 240], [245, 245, 245]),
        "zorin" => ([21, 161, 206], [245, 245, 245]),
        "rocky" => ([16, 185, 129], [245, 245, 245]),
        "almalinux" => ([232, 88, 44], [245, 245, 245]),
        "centos" => ([159, 66, 143], [245, 245, 245]),
        "rhel" => ([238, 64, 64], [245, 245, 245]),
        "android" => ([61, 220, 132], [245, 245, 245]),
        "windows" => ([0, 120, 215], [245, 245, 245]),
        "macos" => ([225, 228, 236], [170, 176, 190]),
        "freebsd" => ([171, 47, 52], [245, 245, 245]),
        "openbsd" => ([245, 200, 0], [245, 245, 245]),
        "netbsd" => ([255, 140, 0], [245, 245, 245]),
        "garuda" => ([255, 70, 80], [245, 245, 245]),
        "artix" => ([35, 160, 235], [245, 245, 245]),
        "cachyos" => ([82, 170, 255], [245, 245, 245]),
        "mx" => ([64, 146, 217], [245, 245, 245]),
        "raspbian" => ([190, 50, 80], [245, 245, 245]),
        "parrot" => ([58, 185, 200], [245, 245, 245]),
        "tails" => ([86, 54, 146], [245, 245, 245]),
        "deepin" => ([45, 145, 255], [245, 245, 245]),
        "kubuntu" => ([0, 120, 215], [245, 245, 245]),
        "lubuntu" => ([0, 130, 200], [245, 245, 245]),
        "solus" => ([82, 160, 220], [245, 245, 245]),
        "linux" => ([245, 197, 66], [245, 245, 245]),
        _ => ([86, 182, 255], [235, 235, 245]),
    };
    vec![primary, secondary]
}

fn native_title() -> String {
    let user = env_first(&["USER", "LOGNAME", "USERNAME"]).unwrap_or_default();
    let host = native_hostname().unwrap_or_default();
    if user.is_empty() {
        host
    } else if host.is_empty() {
        user
    } else {
        format!("{}@{}", user, host)
    }
}

fn env_first(keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Ok(v) = std::env::var(k) {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn native_hostname() -> Option<String> {
    for path in ["/etc/hostname", "/proc/sys/kernel/hostname"] {
        if let Some(v) = read_trim(path) {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    env_first(&["HOSTNAME", "COMPUTERNAME"]).or_else(|| command_stdout("hostname", &[]))
}

fn read_trim(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
}

fn parse_os_release() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    if let Ok(text) = std::fs::read_to_string("/etc/os-release") {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                map.insert(k.trim().to_string(), v.to_string());
            }
        }
    } else if let Ok(text) = std::fs::read_to_string("/usr/lib/os-release") {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                map.insert(k.trim().to_string(), v.to_string());
            }
        }
    }
    map
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let out = hidden_command(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn read_proc_uptime() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/uptime").ok()?;
    let first = text.split_whitespace().next()?;
    first.parse::<f64>().ok().map(|v| v as u64)
}

fn read_proc_cpu() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    let mut model = String::new();
    let mut cores = 0u32;
    for line in text.lines() {
        if line.starts_with("processor") {
            cores += 1;
        } else if model.is_empty() {
            if let Some((k, v)) = line.split_once(':') {
                if k.trim() == "model name" || k.trim() == "Hardware" || k.trim() == "Model" {
                    model = v.trim().to_string();
                }
            }
        }
    }
    if model.is_empty() {
        return None;
    }
    if cores > 0 {
        Some(format!("{} ({})", model, cores))
    } else {
        Some(model)
    }
}

fn read_meminfo() -> Option<(f64, f64, f64, f64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = 0.0;
    let mut available = 0.0;
    let mut swap_total = 0.0;
    let mut swap_free = 0.0;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let kb: f64 = v
            .split_whitespace()
            .next()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);
        match k.trim() {
            "MemTotal" => total = kb * 1024.0,
            "MemAvailable" => available = kb * 1024.0,
            "SwapTotal" => swap_total = kb * 1024.0,
            "SwapFree" => swap_free = kb * 1024.0,
            _ => {}
        }
    }
    if total <= 0.0 {
        None
    } else {
        Some((total, available, swap_total, swap_free))
    }
}

fn detect_native() -> SystemInfo {
    let mut title = native_title();
    let mut os_id = std::env::consts::OS.to_string();
    let mut os_name = match std::env::consts::OS {
        "linux" => "Linux".to_string(),
        "macos" => "macOS".to_string(),
        "windows" => "Windows".to_string(),
        "freebsd" => "FreeBSD".to_string(),
        "openbsd" => "OpenBSD".to_string(),
        "netbsd" => "NetBSD".to_string(),
        other => other.to_string(),
    };
    let mut details: Vec<(String, String)> = Vec::new();
    let arch = std::env::consts::ARCH;

    #[cfg(target_os = "linux")]
    {
        let rel = parse_os_release();
        if let Some(id) = rel.get("ID").filter(|s| !s.is_empty()) {
            os_id = id.to_lowercase();
        }
        if let Some(pretty) = rel.get("PRETTY_NAME").filter(|s| !s.is_empty()) {
            os_name = pretty.clone();
        } else if let Some(name) = rel.get("NAME").filter(|s| !s.is_empty()) {
            let ver = rel.get("VERSION_ID").map(|s| s.as_str()).unwrap_or("");
            os_name = if ver.is_empty() || name.contains(ver) {
                name.clone()
            } else {
                format!("{} {}", name, ver)
            };
        }
        let os_val = if os_name.to_lowercase().contains(arch) {
            os_name.clone()
        } else {
            format!("{} {}", os_name, arch)
        };
        details.push(("OS".to_string(), os_val));
        if let Some(host) = native_hostname() {
            details.push(("Host".to_string(), host));
        }
        if let Some(k) = read_trim("/proc/sys/kernel/osrelease").or_else(|| command_stdout("uname", &["-r"])) {
            details.push(("Kernel".to_string(), format!("Linux {}", k)));
        }
        if let Some(up) = read_proc_uptime() {
            details.push(("Uptime".to_string(), format_uptime(up)));
        }
        if let Some(shell) = env_first(&["SHELL"]) {
            let name = std::path::Path::new(&shell)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&shell)
                .to_string();
            details.push(("Shell".to_string(), name));
        }
        if let Some(de) = env_first(&["XDG_CURRENT_DESKTOP", "DESKTOP_SESSION"]) {
            details.push(("DE".to_string(), de));
        }
        if let Some(cpu) = read_proc_cpu() {
            details.push(("CPU".to_string(), cpu));
        }
        if let Some((total, available, swap_total, swap_free)) = read_meminfo() {
            let used = (total - available).max(0.0);
            details.push((
                "Memory".to_string(),
                format!(
                    "{} / {} ({:.0}%)",
                    format_bytes(used),
                    format_bytes(total),
                    (used / total * 100.0).clamp(0.0, 100.0)
                ),
            ));
            if swap_total > 0.0 {
                let swap_used = (swap_total - swap_free).max(0.0);
                details.push((
                    "Swap".to_string(),
                    format!(
                        "{} / {} ({:.0}%)",
                        format_bytes(swap_used),
                        format_bytes(swap_total),
                        (swap_used / swap_total * 100.0).clamp(0.0, 100.0)
                    ),
                ));
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(name) = command_stdout("sw_vers", &[]).and_then(|t| macos_name(&t)) {
            os_name = name;
        }
        details.push(("OS".to_string(), format!("{} {}", os_name, arch)));
        if let Some(host) = native_hostname() {
            details.push(("Host".to_string(), host));
        }
        if let Some(k) = command_stdout("uname", &["-r"]) {
            details.push(("Kernel".to_string(), format!("Darwin {}", k)));
        }
        if let Some(shell) = env_first(&["SHELL"]) {
            let name = std::path::Path::new(&shell)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&shell)
                .to_string();
            details.push(("Shell".to_string(), name));
        }
        if let Some(cpu) = command_stdout("sysctl", &["-n", "machdep.cpu.brand_string"]) {
            details.push(("CPU".to_string(), cpu));
        }
        if let Some(total) = command_stdout("sysctl", &["-n", "hw.memsize"])
            .and_then(|s| s.parse::<f64>().ok())
        {
            details.push(("Memory".to_string(), format_bytes(total)));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let reg = command_stdout(
            "reg",
            &["query", r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion"],
        )
        .unwrap_or_default();
        if let Some(name) = windows_name(&reg) {
            os_name = name;
        }
        os_id = "windows".to_string();
        details.push(("OS".to_string(), format!("{} {}", os_name, arch)));
        if let Some(host) = native_hostname() {
            details.push(("Host".to_string(), host));
        }
        if let Some(build) = reg_value(&reg, "CurrentBuild") {
            details.push(("Kernel".to_string(), format!("Windows NT build {}", build)));
        }
        if let Some(shell) = env_first(&["COMSPEC"]) {
            let name = std::path::Path::new(&shell)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&shell)
                .to_string();
            details.push(("Shell".to_string(), name));
        }
        let cpu = command_stdout(
            "reg",
            &["query", r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0"],
        )
        .and_then(|t| reg_value(&t, "ProcessorNameString").map(str::to_string))
        .or_else(|| env_first(&["PROCESSOR_IDENTIFIER"]));
        if let Some(cpu) = cpu {
            if let Some(cores) = env_first(&["NUMBER_OF_PROCESSORS"]) {
                details.push(("CPU".to_string(), format!("{} ({})", cpu, cores)));
            } else {
                details.push(("CPU".to_string(), cpu));
            }
        }
    }

    if cfg!(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "windows"
    ))) {
        details.push(("OS".to_string(), format!("{} {}", os_name, arch)));
    }

    if let Some(locale) = env_first(&["LC_ALL", "LC_MESSAGES", "LANG"]) {
        details.push(("Locale".to_string(), locale));
    }
    if title.is_empty() {
        title = "milwhy".to_string();
    }

    let palette = palette_for(&os_id);
    let logo = embedded_colored_logo(&os_id, &palette);
    SystemInfo {
        title,
        os_name,
        os_id,
        palette,
        logo,
        details,
    }
}

/// Finds a string value in `reg query` output: `    Name    REG_SZ    Data`.
#[cfg(any(target_os = "windows", test))]
fn reg_value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once("REG_SZ")?;
        let value = value.trim();
        (key.trim() == name && !value.is_empty()).then_some(value)
    })
}

#[cfg(any(target_os = "windows", test))]
fn windows_name(reg: &str) -> Option<String> {
    let mut name = reg_value(reg, "ProductName")?.to_string();
    let build: u32 = reg_value(reg, "CurrentBuild")
        .and_then(|b| b.parse().ok())
        .unwrap_or(0);
    // Windows 11 still reports itself as "Windows 10" in ProductName.
    if build >= 22000 {
        name = name.replace("Windows 10", "Windows 11");
    }
    // "23H2" on Windows 10/11, "Service Pack 1" on Windows 7.
    if let Some(v) = reg_value(reg, "DisplayVersion").or_else(|| reg_value(reg, "CSDVersion")) {
        name = format!("{} {}", name, v);
    }
    Some(name)
}

/// Parses `sw_vers` output, which has the same shape on every macOS / Mac OS X.
#[cfg(any(target_os = "macos", test))]
fn macos_name(text: &str) -> Option<String> {
    let field = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':').map(str::trim))
    };
    Some(format!("{} {}", field("ProductName")?, field("ProductVersion")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_formatting() {
        assert_eq!(format_uptime(45), "0 mins");
        assert_eq!(format_uptime(3600 + 120), "1 hour, 2 mins");
        assert_eq!(format_uptime(86_400 * 2 + 3600), "2 days, 1 hour, 0 mins");
    }

    #[test]
    fn format_bytes_works() {
        assert_eq!(format_bytes(1024.0 * 1024.0 * 1024.0), "1.00 GiB");
        assert_eq!(format_bytes(1024.0 * 1024.0 * 512.0), "512 MiB");
    }

    #[test]
    fn detect_smoke() {
        let info = detect();
        assert!(!info.title.is_empty());
        assert!(!info.details.is_empty());
        assert!(!info.logo.is_empty());
    }

    #[test]
    fn native_detect_smoke() {
        let info = detect_native();
        assert!(!info.title.is_empty());
        assert!(!info.details.is_empty());
        assert!(!info.logo.is_empty());
    }

    #[test]
    fn windows_versions_are_named() {
        let reg = |product: &str, build: &str, extra: &str| {
            windows_name(&format!(
                "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\r\n    CurrentBuild    REG_SZ    {build}\r\n    \
                 ProductName    REG_SZ    {product}\r\n{extra}"
            ))
            .unwrap()
        };
        let sp1 = "    CSDVersion    REG_SZ    Service Pack 1\r\n";
        let h2 = "    DisplayVersion    REG_SZ    23H2\r\n";
        assert_eq!(reg("Windows 7 Professional", "7601", sp1), "Windows 7 Professional Service Pack 1");
        assert_eq!(reg("Windows 8.1 Pro", "9600", ""), "Windows 8.1 Pro");
        assert_eq!(reg("Windows 10 Pro", "19045", ""), "Windows 10 Pro");
        assert_eq!(reg("Windows 10 Pro", "22631", h2), "Windows 11 Pro 23H2");
        assert_eq!(windows_name(""), None);
    }

    #[test]
    fn macos_versions_are_named() {
        let old = "ProductName:\tMac OS X\nProductVersion:\t10.13.6\nBuildVersion:\t17G65";
        let new = "ProductName:\t\tmacOS\nProductVersion:\t\t15.1\nBuildVersion:\t\t24B83";
        assert_eq!(macos_name(old).unwrap(), "Mac OS X 10.13.6");
        assert_eq!(macos_name(new).unwrap(), "macOS 15.1");
    }

    #[test]
    fn versioned_os_ids_get_their_logo() {
        assert_eq!(logo_key("Windows 11"), "windows");
        assert_eq!(logo_key("Mac OS X"), "macos");
        assert_eq!(logo_key("some-unknown-distro"), "linux");
    }
}
