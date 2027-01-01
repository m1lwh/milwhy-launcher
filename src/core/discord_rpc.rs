use serde_json::json;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const DISCORD_APP_ID: &str = "1586313030310961214";
pub const DISCORD_INVITE_URL: &str = "https://discord.gg/JNFGarY2VF";
pub const SITE_URL: &str = "https://milwhy.lol/";
pub const DONATION_ALERTS_URL: &str = "https://www.donationalerts.com/r/m1lwh";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub enabled: bool,
    pub app_id: String,
    pub details: String,
    pub state: String,
    pub start_timestamp: u64,
    pub large_text: String,
    pub small_text: String,
    pub site_url: String,
    pub discord_url: String,
}

enum RpcCmd {
    Update(PresenceSnapshot),
    Clear,
    Shutdown,
}

pub struct DiscordRpcHandle {
    tx: Sender<RpcCmd>,
    last_sent: Option<PresenceSnapshot>,
}

impl DiscordRpcHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || rpc_worker(rx));
        Self {
            tx,
            last_sent: None,
        }
    }

    pub fn update(&mut self, snap: PresenceSnapshot) {
        if self.last_sent.as_ref() == Some(&snap) {
            return;
        }
        self.last_sent = Some(snap.clone());
        let _ = self.tx.send(RpcCmd::Update(snap));
    }

    pub fn clear(&mut self) {
        if self.last_sent.is_some() {
            self.last_sent = None;
            let _ = self.tx.send(RpcCmd::Clear);
        }
    }
}

impl Drop for DiscordRpcHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(RpcCmd::Shutdown);
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(unix)]
type IpcStream = std::os::unix::net::UnixStream;

#[cfg(unix)]
fn candidate_socket_paths() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Some(val) = std::env::var_os(var) {
            let base = PathBuf::from(val);
            dirs.push(base.clone());
            dirs.push(base.join("app/com.discordapp.Discord"));
            dirs.push(base.join("snap.discord"));
            dirs.push(base.join("discord-ipc"));
        }
    }
    dirs.push(PathBuf::from("/tmp"));
    let mut paths = Vec::new();
    for d in dirs {
        for i in 0..10 {
            paths.push(d.join(format!("discord-ipc-{}", i)));
        }
    }
    paths
}

#[cfg(unix)]
fn connect_ipc(app_id: &str) -> Option<IpcStream> {
    if app_id.trim().is_empty() {
        return None;
    }
    for path in candidate_socket_paths() {
        if !path.exists() {
            continue;
        }
        if let Ok(mut stream) = IpcStream::connect(&path) {
            let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
            let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
            let handshake = json!({
                "v": 1,
                "client_id": app_id.trim(),
            });
            if write_frame(&mut stream, 0, &handshake.to_string()).is_ok() {
                let _ = read_frame(&mut stream);
                return Some(stream);
            }
        }
    }
    None
}

#[cfg(not(unix))]
struct IpcStream;

#[cfg(not(unix))]
fn connect_ipc(_app_id: &str) -> Option<IpcStream> {
    None
}

fn write_frame<W: Write>(writer: &mut W, opcode: u32, payload: &str) -> std::io::Result<()> {
    let bytes = payload.as_bytes();
    let mut header = [0u8; 8];
    header[0..4].copy_from_slice(&opcode.to_le_bytes());
    header[4..8].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    writer.write_all(&header)?;
    writer.write_all(bytes)?;
    writer.flush()
}

fn read_frame<R: Read>(reader: &mut R) -> std::io::Result<String> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 65536 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).to_string())
}

#[cfg(unix)]
fn send_activity(stream: &mut IpcStream, snap: &PresenceSnapshot) -> std::io::Result<()> {
    let mut buttons = Vec::new();
    let site = snap.site_url.trim();
    if site.starts_with("http://") || site.starts_with("https://") {
        buttons.push(json!({
            "label": "Сайт Milwhy",
            "url": site,
        }));
    }
    let dc = snap.discord_url.trim();
    if dc.starts_with("http://") || dc.starts_with("https://") {
        buttons.push(json!({
            "label": "Discord-канал",
            "url": dc,
        }));
    }

    let mut activity = json!({
        "details": snap.details,
        "state": snap.state,
        "timestamps": {
            "start": snap.start_timestamp,
        },
        "assets": {
            "large_image": "milwhy_logo",
            "large_text": snap.large_text,
        },
    });
    if !buttons.is_empty() {
        activity["buttons"] = serde_json::Value::Array(buttons);
    }

    let nonce = format!("{}", unix_now_secs());
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": activity,
        },
        "nonce": nonce,
    });
    write_frame(stream, 1, &payload.to_string())?;
    let _ = read_frame(stream);
    Ok(())
}

#[cfg(unix)]
fn clear_activity(stream: &mut IpcStream) -> std::io::Result<()> {
    let payload = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": std::process::id(),
            "activity": serde_json::Value::Null,
        },
        "nonce": format!("{}", unix_now_secs()),
    });
    write_frame(stream, 1, &payload.to_string())?;
    let _ = read_frame(stream);
    Ok(())
}

#[cfg(unix)]
fn rpc_worker(rx: Receiver<RpcCmd>) {
    let mut stream: Option<IpcStream> = None;
    let mut current_app_id = String::new();
    let mut pending: Option<PresenceSnapshot> = None;
    let mut dirty = false;

    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(RpcCmd::Update(snap)) => {
                if !snap.enabled || snap.app_id.trim().is_empty() {
                    if let Some(mut s) = stream.take() {
                        let _ = clear_activity(&mut s);
                    }
                    pending = None;
                    dirty = false;
                    continue;
                }
                if current_app_id != snap.app_id {
                    stream = None;
                    current_app_id = snap.app_id.clone();
                }
                pending = Some(snap);
                dirty = true;
            }
            Ok(RpcCmd::Clear) => {
                if let Some(mut s) = stream.take() {
                    let _ = clear_activity(&mut s);
                }
                pending = None;
                dirty = false;
                continue;
            }
            Ok(RpcCmd::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut s) = stream.take() {
                    let _ = clear_activity(&mut s);
                }
                break;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }

        if let Some(ref snap) = pending {
            let reconnected = if stream.is_none() {
                stream = connect_ipc(&snap.app_id);
                stream.is_some()
            } else {
                false
            };
            if dirty || reconnected {
                if let Some(ref mut s) = stream {
                    if send_activity(s, snap).is_ok() {
                        dirty = false;
                    } else {
                        stream = None;
                    }
                }
            }
        }
    }
}

#[cfg(not(unix))]
fn rpc_worker(rx: Receiver<RpcCmd>) {
    while let Ok(cmd) = rx.recv() {
        if matches!(cmd, RpcCmd::Shutdown) {
            break;
        }
    }
}
