use crate::models::config::{LauncherConfig, ServerFavorite};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ServerStatus {
    pub host: String,
    pub port: u16,
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    pub version: String,
    pub motd: String,
    pub ping_ms: u32,
    pub error: Option<String>,
}

fn write_varint(buf: &mut Vec<u8>, value: i32) {
    let mut v = value as u32;
    loop {
        if v & !0x7F == 0 {
            buf.push(v as u8);
            break;
        }
        buf.push(((v & 0x7F) as u8) | 0x80);
        v >>= 7;
    }
}

fn read_varint_from<R: Read>(reader: &mut R) -> Result<i32, String> {
    let mut num: u32 = 0;
    let mut shift = 0u32;
    loop {
        let mut byte = [0u8; 1];
        reader
            .read_exact(&mut byte)
            .map_err(|e| format!("Сервер закрыл соединение: {}", e))?;
        num |= ((byte[0] & 0x7F) as u32) << shift;
        if byte[0] & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err("Слишком длинный ответ сервера".to_string());
        }
    }
    Ok(num as i32)
}

fn write_string(buf: &mut Vec<u8>, value: &str) {
    write_varint(buf, value.len() as i32);
    buf.extend_from_slice(value.as_bytes());
}

fn read_varint_slice(data: &[u8], pos: &mut usize) -> Result<i32, String> {
    let mut num: u32 = 0;
    let mut shift = 0u32;
    loop {
        if *pos >= data.len() {
            return Err("Короткий ответ сервера".to_string());
        }
        let b = data[*pos];
        *pos += 1;
        num |= ((b & 0x7F) as u32) << shift;
        if b & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err("Некорректный ответ сервера".to_string());
        }
    }
    Ok(num as i32)
}

pub fn sanitize_motd(raw: &str) -> String {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            let _ = chars.next();
        } else if !ch.is_control() {
            out.push(ch);
        }
    }
    out.trim().chars().take(90).collect()
}

fn parse_status_json(
    text: &str,
    host: &str,
    port: u16,
    ping_ms: u32,
) -> Result<ServerStatus, String> {
    let root: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Некорректный ответ сервера: {}", e))?;
    let players = root.get("players");
    let players_online = players
        .and_then(|p| p.get("online"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let players_max = players
        .and_then(|p| p.get("max"))
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    let version = root
        .get("version")
        .and_then(|v| v.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let motd_raw = match root.get("description") {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Object(obj)) => obj
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|item| match item {
                serde_json::Value::String(s) => Some(s.as_str()),
                serde_json::Value::Object(o) => o.get("text").and_then(|v| v.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    };
    Ok(ServerStatus {
        host: host.to_string(),
        port,
        online: true,
        players_online,
        players_max,
        version,
        motd: sanitize_motd(&motd_raw),
        ping_ms,
        error: None,
    })
}

pub fn ping_server_offline(host: &str, port: u16) -> ServerStatus {
    ServerStatus {
        host: host.to_string(),
        port,
        online: false,
        error: Some("Сервер не отвечает".to_string()),
        ..Default::default()
    }
}

pub fn ping_server(host: &str, port: u16) -> ServerStatus {
    let clean_host = host.trim();
    if clean_host.is_empty() || clean_host.len() > 253 || clean_host.contains(' ') {
        return ServerStatus {
            host: host.to_string(),
            port,
            online: false,
            error: Some("Некорректный адрес сервера".to_string()),
            ..Default::default()
        };
    }
    let started = Instant::now();
    let addrs = match (clean_host, port).to_socket_addrs() {
        Ok(a) => a,
        Err(e) => {
            return ServerStatus {
                host: clean_host.to_string(),
                port,
                online: false,
                error: Some(format!("Адрес не найден: {}", e)),
                ..Default::default()
            }
        }
    };
    let mut last_err = String::new();
    for addr in addrs.take(4) {
        let stream_res = TcpStream::connect_timeout(&addr, Duration::from_secs(3));
        let mut stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                last_err = e.to_string();
                continue;
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(4)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
        let res = (|| -> Result<ServerStatus, String> {
            let mut handshake = Vec::new();
            write_varint(&mut handshake, 0);
            write_varint(&mut handshake, 0x7F); // protocol version placeholder
            write_string(&mut handshake, clean_host);
            handshake.extend_from_slice(&port.to_be_bytes());
            write_varint(&mut handshake, 1);
            let mut packet = Vec::new();
            write_varint(&mut packet, handshake.len() as i32);
            packet.extend_from_slice(&handshake);
            stream.write_all(&packet).map_err(|e| e.to_string())?;
            stream.write_all(&[0x01, 0x00]).map_err(|e| e.to_string())?;
            stream.flush().ok();
            let _len = read_varint_from(&mut stream)?;
            let _id = read_varint_from(&mut stream)?;
            let json_len = read_varint_from(&mut stream)?;
            if json_len <= 0 || json_len > 1024 * 1024 {
                return Err("Некорректный размер ответа сервера".to_string());
            }
            let mut data = vec![0u8; json_len as usize];
            stream.read_exact(&mut data).map_err(|e| e.to_string())?;
            let ping_ms = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
            let text = String::from_utf8_lossy(&data);
            parse_status_json(&text, clean_host, port, ping_ms)
        })();
        match res {
            Ok(status) => return status,
            Err(e) => last_err = e,
        }
    }
    ServerStatus {
        host: clean_host.to_string(),
        port,
        online: false,
        error: Some(if last_err.is_empty() {
            "Сервер не отвечает".to_string()
        } else {
            format!("Сервер не отвечает: {}", last_err)
        }),
        ..Default::default()
    }
}

pub fn ping_favorites(favorites: &[ServerFavorite]) -> Vec<ServerStatus> {
    let mut statuses = Vec::new();
    for fav in favorites {
        let mut st = ping_server(&fav.host, fav.port);
        if st.version.is_empty() && !fav.mc_version.is_empty() {
            st.version = fav.mc_version.clone();
        }
        statuses.push(st);
    }
    statuses
}

pub fn add_favorite(
    cfg: &mut LauncherConfig,
    name: &str,
    host: &str,
    port: u16,
    mc_version: &str,
) -> Result<(), String> {
    let host = host.trim().trim_end_matches('.');
    if host.is_empty() || host.len() > 253 || host.contains(' ') || host.contains('/') {
        return Err("Некорректный адрес сервера".to_string());
    }
    let clean_name = name.trim().chars().take(48).collect::<String>();
    if cfg
        .favorite_servers
        .iter()
        .any(|f| f.host.eq_ignore_ascii_case(host) && f.port == port)
    {
        return Err("Сервер уже в избранном".to_string());
    }
    if cfg.favorite_servers.len() >= 50 {
        return Err("Достигнут лимит избранных серверов (50)".to_string());
    }
    cfg.favorite_servers.push(ServerFavorite {
        name: clean_name,
        host: host.to_string(),
        port,
        mc_version: mc_version.trim().to_string(),
        added_at: crate::core::backups::unix_now(),
    });
    Ok(())
}

pub fn remove_favorite(cfg: &mut LauncherConfig, host: &str, port: u16) -> bool {
    let before = cfg.favorite_servers.len();
    cfg.favorite_servers
        .retain(|f| !(f.host.eq_ignore_ascii_case(host) && f.port == port));
    cfg.favorite_servers.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_status_json_and_motd() {
        let raw = r#"{"version":{"name":"Paper 1.21.1"},"players":{"max":20,"online":7},"description":{"text":"§aПривет §lмир"}}"#;
        let st = parse_status_json(raw, "example.org", 25565, 42).unwrap();
        assert!(st.online);
        assert_eq!(st.players_online, 7);
        assert_eq!(st.players_max, 20);
        assert_eq!(st.version, "Paper 1.21.1");
        assert_eq!(st.motd, "Привет мир");
        assert_eq!(st.ping_ms, 42);
        assert_eq!(sanitize_motd("§cRed§r\nText"), "RedText");
    }

    #[test]
    fn favorites_validate_deduplicate_and_limit() {
        let mut cfg = LauncherConfig::default();
        assert!(add_favorite(&mut cfg, "Дом", "mc.example.org", 25565, "1.21.1").is_ok());
        assert!(add_favorite(&mut cfg, "Дом", "MC.EXAMPLE.ORG", 25565, "").is_err());
        assert!(add_favorite(&mut cfg, "Плохой", "bad host", 25565, "").is_err());
        assert_eq!(cfg.favorite_servers[0].address(), "mc.example.org");
        assert!(remove_favorite(&mut cfg, "mc.example.org", 25565));
        assert!(cfg.favorite_servers.is_empty());
    }

    #[test]
    fn invalid_host_does_not_panic() {
        let st = ping_server("", 25565);
        assert!(!st.online);
        assert!(st.error.is_some());
    }
}
