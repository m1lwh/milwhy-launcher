use std::sync::OnceLock;

/// Space for an i3bar that may overlap the bottom of a tiled VM window.
pub const I3_BOTTOM_INSET: f32 = 24.0;

pub fn is_i3() -> bool {
    static IS_I3: OnceLock<bool> = OnceLock::new();
    *IS_I3.get_or_init(detect_i3)
}

#[cfg(target_os = "linux")]
fn detect_i3() -> bool {
    if std::env::var_os("I3SOCK").is_some_and(|value| !value.is_empty()) {
        return true;
    }
    for key in [
        "XDG_CURRENT_DESKTOP",
        "DESKTOP_SESSION",
        "XDG_SESSION_DESKTOP",
    ] {
        if std::env::var(key).is_ok_and(|value| {
            value
                .split([':', ';'])
                .any(|part| part.eq_ignore_ascii_case("i3") || part.eq_ignore_ascii_case("i3wm"))
        }) {
            return true;
        }
    }
    // Desktop variables are often absent when launched from a terminal.
    let property = |args: &[&str]| -> Option<String> {
        let output = std::process::Command::new("xprop")
            .args(args)
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let Some(root) = property(&["-root", "_NET_SUPPORTING_WM_CHECK"]) else {
        return false;
    };
    let Some(window) = root
        .split_whitespace()
        .last()
        .filter(|id| id.starts_with("0x"))
    else {
        return false;
    };
    property(&["-id", window, "_NET_WM_NAME"])
        .is_some_and(|name| name.to_ascii_lowercase().contains("\"i3\""))
}

#[cfg(not(target_os = "linux"))]
fn detect_i3() -> bool {
    false
}
