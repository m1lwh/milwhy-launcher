use std::thread;

pub fn send_system_notification(title: &str, body: &str) {
    let t = title.trim().to_string();
    let b = body.trim().to_string();
    if t.is_empty() && b.is_empty() {
        return;
    }
    thread::spawn(move || {
        send_blocking(&t, &b);
    });
}

#[cfg(target_os = "linux")]
fn send_blocking(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send")
        .arg("--app-name=Milwhy Launcher")
        .arg("--expire-time=5500")
        .arg(title)
        .arg(body)
        .spawn();
}

#[cfg(target_os = "macos")]
fn send_blocking(title: &str, body: &str) {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display notification \"{}\" with title \"{}\"",
        esc(body),
        esc(title)
    );
    let _ = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .spawn();
}

#[cfg(target_os = "windows")]
fn send_blocking(title: &str, body: &str) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let esc = |s: &str| s.replace('\'', "''").replace('<', "").replace('>', "");
    let script = format!(
        "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; \
        $t = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); \
        $x = $t.GetElementsByTagName('text'); \
        $x.Item(0).AppendChild($t.CreateTextNode('{}')) | Out-Null; \
        $x.Item(1).AppendChild($t.CreateTextNode('{}')) | Out-Null; \
        [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Milwhy Launcher').Show([Windows.UI.Notifications.ToastNotification]::new($t))",
        esc(title),
        esc(body)
    );
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
