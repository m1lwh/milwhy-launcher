use crate::core::storage::{authlib_injector_path, skins_cache_dir};
use crate::models::account::Account;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use uuid::Uuid;

const ELY_AUTH_BASE: &str = "https://authserver.ely.by/auth";
const ELY_OAUTH_AUTH_URL: &str = "https://account.ely.by/oauth2/v1";
const ELY_OAUTH_TOKEN_URL: &str = "https://account.ely.by/api/oauth2/v1/token";
const ELY_ACCOUNT_INFO_URL: &str = "https://account.ely.by/api/account/v1/info";
const AUTHLIB_LATEST_META: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";
const AUTHLIB_FALLBACK_URL: &str =
    "https://github.com/yushijinhun/authlib-injector/releases/latest/download/authlib-injector.jar";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthAgent<'a> {
    name: &'a str,
    version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticateReq<'a> {
    agent: AuthAgent<'a>,
    username: &'a str,
    password: &'a str,
    client_token: &'a str,
    request_user: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenReq<'a> {
    access_token: &'a str,
    client_token: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SelectedProfile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticateResp {
    access_token: String,
    client_token: String,
    selected_profile: SelectedProfile,
}

#[derive(Deserialize)]
struct ElyErrorResp {
    #[serde(default)]
    error: String,
    #[serde(rename = "errorMessage", default)]
    error_message: String,
}

#[derive(Deserialize)]
struct AuthlibLatestMeta {
    download_url: String,
}

#[derive(Deserialize)]
struct OAuthTokenResp {
    access_token: String,
    #[serde(default)]
    #[allow(dead_code)]
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct ElyAccountInfoResp {
    #[serde(default)]
    uuid: String,
    username: String,
    #[serde(default)]
    email: Option<String>,
}

pub fn authenticate_ely_browser(
    client_id: &str,
    client_secret: &str,
    port: u16,
) -> Result<Account, String> {
    let cid = if client_id.trim().is_empty() {
        "milwhy-launcher"
    } else {
        client_id.trim()
    };
    let csec = client_secret.trim();

    let listener = TcpListener::bind(("127.0.0.1", port))
        .or_else(|_| TcpListener::bind("127.0.0.1:0"))
        .map_err(|e| format!("Не удалось открыть локальный порт для входа: {}", e))?;
    let actual_port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;

    let redirect_uri = format!("http://127.0.0.1:{}/callback", actual_port);
    let state = Uuid::new_v4().simple().to_string();

    let code_verifier = format!(
        "{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let code_challenge = base64url_no_pad(&sha256_bytes(code_verifier.as_bytes()));

    let auth_url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=account_info+minecraft_server_session+offline_access&state={}&code_challenge={}&code_challenge_method=S256",
        ELY_OAUTH_AUTH_URL,
        url_enc(cid),
        url_enc(&redirect_uri),
        state,
        url_enc(&code_challenge)
    );

    open_browser_url(&auth_url);

    let deadline = Instant::now() + Duration::from_secs(180);
    let mut code: Option<String> = None;
    let mut error_msg: Option<String> = None;

    while Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                // On Windows and macOS the connection inherits the listener's non-blocking mode,
                // so the browser's request would be read before it arrives and get lost.
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let path_query = first_line.split_whitespace().nth(1).unwrap_or("");
                if path_query.starts_with("/callback") {
                    let query = path_query.split_once('?').map(|x| x.1).unwrap_or("");
                    let mut got_state = String::new();
                    for pair in query.split('&') {
                        if let Some((k, v)) = pair.split_once('=') {
                            match k {
                                "code" => code = Some(url_dec(v)),
                                "state" => got_state = url_dec(v),
                                "error" => error_msg = Some(url_dec(v)),
                                "error_description" => error_msg = Some(url_dec(v)),
                                _ => {}
                            }
                        }
                    }
                    if !got_state.is_empty() && got_state != state {
                        code = None;
                        error_msg = Some("Несовпадение OAuth state".to_string());
                    }

                    let ok = code.is_some();
                    let body = if ok {
                        "<!doctype html><html lang='ru'><meta charset='utf-8'><title>Milwhy Launcher</title><body style='margin:0;height:100vh;display:flex;align-items:center;justify-content:center;background:#07090e;color:#f1f5f9;font-family:system-ui,sans-serif'><div style='text-align:center;padding:32px 40px;border-radius:16px;background:#10151d;border:1px solid #12ec84'><div style='font-size:38px;color:#12ec84;margin-bottom:8px'>&#10003;</div><h2 style='margin:0 0 8px'>Вход выполнен!</h2><p style='margin:0;color:#94a3b8'>Можете закрыть эту вкладку и вернуться в Milwhy Launcher.</p></div></body></html>"
                    } else {
                        "<!doctype html><html lang='ru'><meta charset='utf-8'><title>Milwhy Launcher</title><body style='margin:0;height:100vh;display:flex;align-items:center;justify-content:center;background:#07090e;color:#f1f5f9;font-family:system-ui,sans-serif'><div style='text-align:center;padding:32px 40px;border-radius:16px;background:#10151d;border:1px solid #ef4444'><h2 style='margin:0 0 8px;color:#ef4444'>Ошибка входа</h2><p style='margin:0;color:#94a3b8'>Вернитесь в Milwhy Launcher и попробуйте снова.</p></div></body></html>"
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                    break;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(format!("Ошибка callback-сервера: {}", e)),
        }
    }

    if let Some(err) = error_msg {
        return Err(format!("Ely.by отменил вход: {}", err));
    }
    let auth_code = code.ok_or_else(|| "Время ожидания входа в браузере истекло".to_string())?;

    let mut form = format!(
        "client_id={}&redirect_uri={}&grant_type=authorization_code&code={}&code_verifier={}",
        url_enc(cid),
        url_enc(&redirect_uri),
        url_enc(&auth_code),
        url_enc(&code_verifier)
    );
    if !csec.is_empty() {
        form.push_str(&format!("&client_secret={}", url_enc(csec)));
    }
    let token_resp = ureq::post(ELY_OAUTH_TOKEN_URL)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_string(&form)
        .map_err(|e| match e {
            ureq::Error::Status(code, resp) => {
                let body = resp.into_string().unwrap_or_default();
                format!("Ошибка обмена кода Ely.by ({}): {}", code, body)
            }
            other => format!("Ошибка обмена кода Ely.by: {}", other),
        })?;
    let token: OAuthTokenResp = token_resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON токена Ely.by: {}", e))?;

    let info_resp = ureq::get(ELY_ACCOUNT_INFO_URL)
        .set("Authorization", &format!("Bearer {}", token.access_token))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Не удалось получить профиль Ely.by: {}", e))?;
    let info: ElyAccountInfoResp = info_resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON профиля Ely.by: {}", e))?;

    let clean_uuid = info.uuid.replace('-', "");
    let client_token = Uuid::new_v4().simple().to_string();
    Ok(Account::new_ely(
        info.username,
        if clean_uuid.is_empty() {
            crate::models::account::offline_uuid("ely")
        } else {
            clean_uuid
        },
        token.access_token,
        client_token,
        info.email,
    ))
}

pub fn open_browser_url(url: &str) {
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        // Not `cmd /C start`: cmd treats `&` as a command separator and cuts the address there.
        let _ = webbrowser::open(url);
    }
}

fn url_enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn url_dec(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn sha256_bytes(input: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = input.to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn base64url_no_pad(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((data.len() * 4 + 2) / 3);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        }
    }
    out
}

pub fn authenticate_ely(login: &str, password: &str, totp_code: Option<&str>) -> Result<Account, String> {
    let login = login.trim();
    if login.is_empty() || password.is_empty() {
        return Err("Введите логин/email и пароль Ely.by".to_string());
    }
    let full_password = match totp_code.map(str::trim).filter(|c| !c.is_empty()) {
        Some(code) => format!("{}:{}", password, code),
        None => password.to_string(),
    };
    let client_token = Uuid::new_v4().simple().to_string();
    let payload = AuthenticateReq {
        agent: AuthAgent {
            name: "Minecraft",
            version: 1,
        },
        username: login,
        password: &full_password,
        client_token: &client_token,
        request_user: false,
    };

    let url = format!("{}/authenticate", ELY_AUTH_BASE);
    let resp = ureq::post(&url)
        .set("Content-Type", "application/json")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_json(&payload);

    match resp {
        Ok(r) => {
            let parsed: AuthenticateResp = r
                .into_json()
                .map_err(|e| format!("Ошибка разбора ответа Ely.by: {}", e))?;
            Ok(Account::new_ely(
                parsed.selected_profile.name,
                parsed.selected_profile.id,
                parsed.access_token,
                parsed.client_token,
                if login.contains('@') {
                    Some(login.to_string())
                } else {
                    None
                },
            ))
        }
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(login_error_text(code, &body))
        }
        Err(e) => Err(format!("Ошибка сети Ely.by: {}", e)),
    }
}

fn login_error_text(code: u16, body: &str) -> String {
    let Ok(err) = serde_json::from_str::<ElyErrorResp>(body) else {
        return format!("Ely.by ошибка HTTP {}: {}", code, body);
    };
    let msg = err.error_message.to_lowercase();
    if ["two factor", "2fa", "totp", "token"].iter().any(|s| msg.contains(s)) {
        return "Требуется код 2FA! Введите 6-значный код в поле ниже.".to_string();
    }
    if msg.contains("invalid credentials") {
        return "Неверный логин или пароль Ely.by. Проверьте их или нажмите «Войти через Ely.by»"
            .to_string();
    }
    format!("Ely.by ({}): {} - {}", code, err.error, err.error_message)
}

pub fn refresh_ely_token(account: &Account) -> Result<Account, String> {
    let access_token = account
        .access_token
        .as_deref()
        .ok_or_else(|| "Нет access_token".to_string())?;
    let client_token = account
        .client_token
        .as_deref()
        .ok_or_else(|| "Нет client_token".to_string())?;

    let payload = TokenReq {
        access_token,
        client_token,
    };
    let resp = ureq::post(&format!("{}/refresh", ELY_AUTH_BASE))
        .set("Content-Type", "application/json")
        .send_json(&payload)
        .map_err(|e| format!("Не удалось обновить токен Ely.by: {}", e))?;
    let parsed: AuthenticateResp = resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON refresh Ely.by: {}", e))?;
    let mut updated = account.clone();
    updated.username = parsed.selected_profile.name;
    updated.uuid = parsed.selected_profile.id;
    updated.access_token = Some(parsed.access_token);
    updated.client_token = Some(parsed.client_token);
    Ok(updated)
}

pub fn ensure_authlib_injector() -> Result<PathBuf, String> {
    let target = authlib_injector_path();
    if target.is_file() {
        if let Ok(meta) = fs::metadata(&target) {
            if meta.len() > 100_000 {
                return Ok(target);
            }
        }
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir authlib: {}", e))?;
    }

    let download_url = ureq::get(AUTHLIB_LATEST_META)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .ok()
        .and_then(|r| r.into_json::<AuthlibLatestMeta>().ok())
        .map(|m| m.download_url)
        .unwrap_or_else(|| AUTHLIB_FALLBACK_URL.to_string());

    let resp = ureq::get(&download_url)
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| format!("Не удалось скачать authlib-injector.jar: {}", e))?;
    let mut bytes = Vec::new();
    resp.into_reader()
        .take(20 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Ошибка чтения authlib-injector.jar: {}", e))?;
    fs::write(&target, bytes).map_err(|e| format!("Ошибка записи authlib-injector.jar: {}", e))?;
    Ok(target)
}

pub fn fetch_skin_head_rgba(username: &str) -> Result<(usize, usize, Vec<u8>), String> {
    fetch_skin_head_rgba_with_fallback(username, None)
}

pub fn fetch_skin_head_rgba_with_fallback(
    username: &str,
    preferred_url: Option<&str>,
) -> Result<(usize, usize, Vec<u8>), String> {
    let cache = skins_cache_dir();
    let _ = fs::create_dir_all(&cache);
    let safe_name: String = username
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let file_path = cache.join(format!("{}.png", safe_name));

    let mut urls: Vec<String> = Vec::new();
    if let Some(u) = preferred_url.map(str::trim).filter(|s| !s.is_empty()) {
        urls.push(u.to_string());
    }
    urls.push(format!("http://skinsystem.ely.by/skins/{}.png", safe_name));

    let mut bytes: Option<Vec<u8>> = None;
    for url in urls {
        if let Ok(resp) = ureq::get(&url)
            .timeout(std::time::Duration::from_secs(12))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
        {
            let mut buf = Vec::new();
            let _ = resp.into_reader().take(2 * 1024 * 1024).read_to_end(&mut buf);
            if !buf.is_empty() && image::load_from_memory(&buf).is_ok() {
                let _ = fs::write(&file_path, &buf);
                bytes = Some(buf);
                break;
            }
        }
    }
    let bytes = match bytes {
        Some(b) => b,
        None => fs::read(&file_path).map_err(|_| "Скин не найден".to_string())?,
    };

    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("PNG ошибка: {}", e))?
        .to_rgba8();
    if img.width() < 64 || img.height() < 32 {
        return Err("Неподдерживаемый размер скина".to_string());
    }

    let mut head = image::RgbaImage::new(8, 8);
    for y in 0..8 {
        for x in 0..8 {
            let base = *img.get_pixel(8 + x, 8 + y);
            let hat = *img.get_pixel(40 + x, 8 + y);
            let out = if hat[3] > 20 {
                let a = hat[3] as f32 / 255.0;
                image::Rgba([
                    ((hat[0] as f32 * a) + (base[0] as f32 * (1.0 - a))) as u8,
                    ((hat[1] as f32 * a) + (base[1] as f32 * (1.0 - a))) as u8,
                    ((hat[2] as f32 * a) + (base[2] as f32 * (1.0 - a))) as u8,
                    255,
                ])
            } else {
                image::Rgba([base[0], base[1], base[2], 255])
            };
            head.put_pixel(x, y, out);
        }
    }

    let scaled = image::imageops::resize(&head, 64, 64, image::imageops::FilterType::Nearest);
    Ok((64, 64, scaled.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_errors_are_explained() {
        let text = |msg: &str| {
            let body = format!(r#"{{"error":"ForbiddenOperationException","errorMessage":"{msg}"}}"#);
            login_error_text(401, &body)
        };
        assert!(text("Invalid credentials. Invalid username or password.").starts_with("Неверный логин"));
        assert!(text("Account protected with two factor auth.").contains("2FA"));
        assert!(text("Something else").contains("Something else"));
        assert!(login_error_text(502, "<html>").contains("502"));
    }
}
