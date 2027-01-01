use crate::models::account::Account;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::Duration;

pub const MILWHY_API_URL: &str = "https://milwhy.lol";
pub const MILWHY_SITE_URL: &str = "https://milwhy.lol/account.html";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ApiUser {
    pub id: i64,
    pub uuid: String,
    pub username: String,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub skin_model: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub cape_url: Option<String>,
    #[serde(default)]
    pub cape_animation_url: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub playtime_secs: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Achievement {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub unlocked: bool,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub current: u64,
    #[serde(default)]
    pub target: u64,
    #[serde(default)]
    pub unit: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct AchievementsResponse {
    #[serde(default)]
    pub achievements: Vec<Achievement>,
    #[serde(default)]
    pub unlocked_count: usize,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub tenure_days: u64,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub is_owner: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct SyncState {
    #[serde(default)]
    pub theme: serde_json::Value,
    #[serde(default)]
    pub settings: serde_json::Value,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct SharedBuildCode {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub uses: u64,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct SharedBuildInfo {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub build: serde_json::Value,
    #[serde(default)]
    pub uses: u64,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct IncomingBuild {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub sender_id: i64,
    #[serde(default)]
    pub sender_username: String,
    #[serde(default)]
    pub sender_uuid: String,
    #[serde(default)]
    pub sender_skin_url: Option<String>,
    #[serde(default)]
    pub sender_is_owner: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct IncomingBuildsResponse {
    #[serde(default)]
    pub incoming: Vec<IncomingBuild>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ServerInvite {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub sender_id: i64,
    #[serde(default)]
    pub target_id: i64,
    #[serde(default)]
    pub sender_username: String,
    #[serde(default)]
    pub target_username: String,
    #[serde(default)]
    pub sender_uuid: String,
    #[serde(default)]
    pub sender_skin_url: Option<String>,
    #[serde(default)]
    pub sender_is_owner: bool,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ServerInvitesResponse {
    #[serde(default)]
    pub incoming: Vec<ServerInvite>,
    #[serde(default)]
    pub outgoing: Vec<ServerInvite>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub refresh_token: String,
    pub user: ApiUser,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FriendPresence {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub is_public_server: bool,
    #[serde(default)]
    pub mc_version: Option<String>,
    #[serde(default)]
    pub server_host: Option<String>,
    #[serde(default)]
    pub server_port: Option<u16>,
    #[serde(default)]
    pub server_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FriendEntry {
    pub id: i64,
    pub user_id: i64,
    pub uuid: String,
    pub username: String,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub presence: FriendPresence,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct FriendsResponse {
    #[serde(default)]
    pub friends: Vec<FriendEntry>,
    #[serde(default)]
    pub incoming: Vec<FriendEntry>,
    #[serde(default)]
    pub outgoing: Vec<FriendEntry>,
}

#[derive(Debug, Clone)]
pub struct QuickConnectTarget {
    pub host: String,
    pub port: u16,
    pub mc_version: String,
}

fn clean_base(api_url: &str) -> String {
    api_url.trim().trim_end_matches('/').to_string()
}

fn extract_error(resp_err: ureq::Error) -> String {
    match resp_err {
        ureq::Error::Status(_, resp) => {
            let text = resp.into_string().unwrap_or_default();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(d) = v.get("detail").and_then(|x| x.as_str()) {
                    return d.to_string();
                }
            }
            if text.is_empty() {
                "Ошибка сервера".to_string()
            } else {
                text
            }
        }
        ureq::Error::Transport(t) => format!("Нет связи с сервером: {}", t),
    }
}

pub fn user_to_account(user: &ApiUser) -> Account {
    Account::new_milwhy(
        user.username.clone(),
        user.uuid.clone(),
        user.skin_url.clone(),
        user.avatar_url.clone(),
    )
}

pub const SESSION_EXPIRED: &str = "Сессия Milwhy истекла, войдите снова";

#[derive(Default)]
struct Session {
    access: String,
    refresh: Option<String>,
}

static SESSION: Mutex<Session> = Mutex::new(Session {
    access: String::new(),
    refresh: None,
});

fn session() -> std::sync::MutexGuard<'static, Session> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

fn store_session(s: &mut Session, auth: &AuthResponse) {
    s.access = auth.access_token.clone();
    s.refresh = Some(auth.refresh_token.clone());
    if save_refresh_token(&auth.refresh_token).is_err() {
        delete_refresh_token();
    }
}

fn refresh_locked(api_url: &str, s: &mut Session) -> Result<AuthResponse, RefreshError> {
    let Some(token) = load_refresh_token().or_else(|| s.refresh.clone()) else {
        return Err(RefreshError::Unauthorized);
    };
    ureq::get(&format!("{}/health", clean_base(api_url)))
        .timeout(Duration::from_secs(90))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(|e| RefreshError::Transient(extract_error(e)))?;
    match refresh_checked(api_url, &token) {
        Ok(auth) => {
            store_session(s, &auth);
            Ok(auth)
        }
        Err(e) => {
            if matches!(e, RefreshError::Unauthorized) {
                *s = Session::default();
                delete_refresh_token();
            }
            Err(e)
        }
    }
}

pub fn restore_session(api_url: &str) -> Result<AuthResponse, RefreshError> {
    refresh_locked(api_url, &mut session())
}

pub fn end_session(api_url: &str) {
    let mut s = session();
    if let Some(rt) = load_refresh_token().or_else(|| s.refresh.take()) {
        let _ = logout(api_url, &rt);
    }
    *s = Session::default();
    delete_refresh_token();
}

fn authorized<T>(
    api_url: &str,
    call: impl Fn(&str) -> Result<T, ureq::Error>,
) -> Result<T, String> {
    let used = session().access.clone();
    match call(&used) {
        Err(ureq::Error::Status(401, _)) => {}
        other => return other.map_err(extract_error),
    }
    let fresh = {
        let mut s = session();
        if s.access == used {
            refresh_locked(api_url, &mut s).map_err(|e| match e {
                RefreshError::Unauthorized => SESSION_EXPIRED.to_string(),
                RefreshError::Transient(msg) => msg,
            })?;
        }
        s.access.clone()
    };
    call(&fresh).map_err(extract_error)
}

pub enum RefreshError {
    Unauthorized,
    Transient(String),
}

pub fn register(api_url: &str, username: &str, password: &str) -> Result<AuthResponse, String> {
    let url = format!("{}/auth/register", clean_base(api_url));
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(30))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_json(serde_json::json!({
            "username": username.trim(),
            "password": password,
        }))
        .map_err(extract_error)?;
    let auth = resp
        .into_json::<AuthResponse>()
        .map_err(|e| e.to_string())?;
    store_session(&mut session(), &auth);
    Ok(auth)
}

pub fn login(api_url: &str, username: &str, password: &str) -> Result<AuthResponse, String> {
    let url = format!("{}/auth/login", clean_base(api_url));
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(30))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_json(serde_json::json!({
            "username": username.trim(),
            "password": password,
        }))
        .map_err(extract_error)?;
    let auth = resp
        .into_json::<AuthResponse>()
        .map_err(|e| e.to_string())?;
    store_session(&mut session(), &auth);
    Ok(auth)
}

fn refresh_checked(api_url: &str, refresh_token: &str) -> Result<AuthResponse, RefreshError> {
    let url = format!("{}/auth/refresh", clean_base(api_url));
    let resp = match ureq::post(&url)
        .timeout(Duration::from_secs(30))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_json(serde_json::json!({
            "refresh_token": refresh_token,
        })) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let msg = extract_error(ureq::Error::Status(code, r));
            if code == 401 || code == 403 {
                return Err(RefreshError::Unauthorized);
            }
            return Err(RefreshError::Transient(msg));
        }
        Err(e) => return Err(RefreshError::Transient(extract_error(e))),
    };
    resp.into_json::<AuthResponse>()
        .map_err(|e| RefreshError::Transient(e.to_string()))
}

fn logout(api_url: &str, refresh_token: &str) -> Result<(), String> {
    let url = format!("{}/auth/logout", clean_base(api_url));
    let _ = ureq::post(&url)
        .timeout(Duration::from_secs(10))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_json(serde_json::json!({
            "refresh_token": refresh_token,
        }));
    Ok(())
}

pub fn fetch_friends(api_url: &str) -> Result<FriendsResponse, String> {
    let url = format!("{}/friends", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    resp.into_json::<FriendsResponse>()
        .map_err(|e| e.to_string())
}

pub fn send_friend_request(api_url: &str, username: &str) -> Result<String, String> {
    let url = format!("{}/friends/request", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({ "username": username.trim() }))
    })?;
    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let st = v
        .get("status")
        .and_then(|s| s.as_str())
        .unwrap_or("pending");
    Ok(if st == "accepted" {
        format!("{} добавлен в друзья", username.trim())
    } else {
        format!("Заявка отправлена: {}", username.trim())
    })
}

pub fn accept_friend_request(api_url: &str, request_id: i64) -> Result<(), String> {
    let url = format!("{}/friends/accept", clean_base(api_url));
    authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({ "request_id": request_id }))
    })?;
    Ok(())
}

pub fn reject_friend_request(api_url: &str, request_id: i64) -> Result<(), String> {
    let url = format!("{}/friends/reject", clean_base(api_url));
    authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({ "request_id": request_id }))
    })?;
    Ok(())
}

pub fn delete_friend(api_url: &str, friend_id: i64) -> Result<(), String> {
    let url = format!("{}/friends/{}", clean_base(api_url), friend_id);
    authorized(api_url, |access_token| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    Ok(())
}

pub fn fetch_achievements(api_url: &str) -> Result<AchievementsResponse, String> {
    let url = format!("{}/me/achievements", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    resp.into_json::<AchievementsResponse>()
        .map_err(|e| e.to_string())
}

pub fn update_playtime(api_url: &str, playtime_secs: u64) -> Result<AchievementsResponse, String> {
    let url = format!("{}/me/playtime", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({ "playtime_secs": playtime_secs }))
    })?;
    resp.into_json::<AchievementsResponse>()
        .map_err(|e| e.to_string())
}

pub fn fetch_sync(api_url: &str) -> Result<SyncState, String> {
    let url = format!("{}/me/sync", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    resp.into_json::<SyncState>().map_err(|e| e.to_string())
}

pub fn push_sync(
    api_url: &str,
    theme: serde_json::Value,
    settings: serde_json::Value,
) -> Result<SyncState, String> {
    let url = format!("{}/me/sync", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::request("PUT", &url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({
                "theme": theme,
                "settings": settings,
            }))
    })?;
    resp.into_json::<SyncState>().map_err(|e| e.to_string())
}

pub fn share_build(
    api_url: &str,
    name: &str,
    mc_version: &str,
    loader: &str,
    build: serde_json::Value,
) -> Result<SharedBuildCode, String> {
    let url = format!("{}/builds/share", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(45))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({
                "name": name,
                "mc_version": mc_version,
                "loader": loader,
                "build": build,
            }))
    })?;
    resp.into_json::<SharedBuildCode>()
        .map_err(|e| e.to_string())
}

pub fn send_build_to_friend(
    api_url: &str,
    friend_id: i64,
    name: &str,
    mc_version: &str,
    loader: &str,
    build: serde_json::Value,
) -> Result<String, String> {
    let url = format!("{}/builds/send", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(45))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({
                "friend_id": friend_id,
                "name": name,
                "mc_version": mc_version,
                "loader": loader,
                "build": build,
            }))
    })?;
    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let target = v
        .get("target_username")
        .and_then(|x| x.as_str())
        .unwrap_or("другу");
    Ok(format!(
        "Сборка отправлена другу: {}. Принять или отклонить её можно во вкладке «Сборки».",
        target
    ))
}

pub fn fetch_incoming_builds(api_url: &str) -> Result<Vec<IncomingBuild>, String> {
    let url = format!("{}/builds/incoming", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    let data: IncomingBuildsResponse = resp.into_json().map_err(|e| e.to_string())?;
    Ok(data.incoming)
}

pub fn accept_incoming_build(api_url: &str, share_id: i64) -> Result<SharedBuildInfo, String> {
    let url = format!(
        "{}/builds/incoming/{}/accept",
        clean_base(api_url),
        share_id
    );
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(20))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_string("")
    })?;
    resp.into_json::<SharedBuildInfo>()
        .map_err(|e| e.to_string())
}

pub fn decline_incoming_build(api_url: &str, share_id: i64) -> Result<(), String> {
    let url = format!(
        "{}/builds/incoming/{}/decline",
        clean_base(api_url),
        share_id
    );
    authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_string("")
    })?;
    Ok(())
}

pub fn fetch_shared_build(api_url: &str, code: &str) -> Result<SharedBuildInfo, String> {
    let url = format!(
        "{}/builds/{}",
        clean_base(api_url),
        code.trim().to_uppercase()
    );
    let resp = ureq::get(&url)
        .timeout(Duration::from_secs(20))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(extract_error)?;
    resp.into_json::<SharedBuildInfo>()
        .map_err(|e| e.to_string())
}

pub fn fetch_server_invites(api_url: &str) -> Result<ServerInvitesResponse, String> {
    let url = format!("{}/servers/invites", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    resp.into_json::<ServerInvitesResponse>()
        .map_err(|e| e.to_string())
}

pub fn send_server_invite(
    api_url: &str,
    friend_id: i64,
    host: &str,
    port: u16,
    name: &str,
    mc_version: &str,
) -> Result<String, String> {
    let url = format!("{}/servers/invites", clean_base(api_url));
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({
                "friend_id": friend_id,
                "host": host,
                "port": port,
                "name": name,
                "mc_version": mc_version,
            }))
    })?;
    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
    let target = v
        .get("target_username")
        .and_then(|x| x.as_str())
        .unwrap_or("другу");
    Ok(format!("Приглашение отправлено: {}", target))
}

pub fn delete_server_invite(api_url: &str, invite_id: i64) -> Result<(), String> {
    let url = format!("{}/servers/invites/{}", clean_base(api_url), invite_id);
    authorized(api_url, |access_token| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    Ok(())
}

fn image_path(api_url: &str, image_url: &str) -> Result<String, String> {
    let base = clean_base(api_url);
    let path = image_url
        .strip_prefix(&base)
        .filter(|path| {
            path.starts_with("/users/")
                || path.starts_with("/skins/")
                || path.starts_with("/textures/")
        })
        .ok_or_else(|| "Недопустимый адрес изображения".to_string())?;
    Ok(format!("{}{}", base, path))
}

pub fn fetch_profile_image(api_url: &str, image_url: &str) -> Result<Vec<u8>, String> {
    let url = image_path(api_url, image_url)?;
    let response = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    read_limited_image(response, 8 * 1024 * 1024, "аватар")
}

fn read_limited_image(
    response: ureq::Response,
    limit: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Не удалось загрузить {}: {}", label, e))?;
    if bytes.len() > limit {
        return Err(format!(
            "Файл {} превышает {} MB",
            label,
            limit / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

pub fn upload_texture(
    api_url: &str,
    kind: &str,
    model: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<ApiUser, String> {
    let url = format!("{}/me/skin", clean_base(api_url));
    let boundary = format!("----MilwhyBoundary{}", uuid::Uuid::new_v4().simple());
    let content_type = if kind == "cape_gif" || filename.to_lowercase().ends_with(".gif") {
        "image/gif"
    } else {
        "image/png"
    };
    let safe_name: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_name = if safe_name.is_empty() {
        if content_type == "image/gif" {
            "cape.gif".to_string()
        } else {
            "texture.png".to_string()
        }
    } else {
        safe_name
    };
    let mut body = Vec::with_capacity(bytes.len() + 512);
    let mut field = |name: &str, value: &str| {
        body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
        );
        body.extend_from_slice(value.as_bytes());
        body.extend_from_slice(b"\r\n");
    };
    field("kind", kind);
    field("model", model);
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{safe_name}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    let response = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(45))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .set(
                "Content-Type",
                &format!("multipart/form-data; boundary={}", boundary),
            )
            .send_bytes(&body)
    })?;
    response
        .into_json::<ApiUser>()
        .map_err(|e| format!("Некорректный ответ сервера: {}", e))
}

pub fn update_presence(
    api_url: &str,
    status: &str,
    is_public_server: bool,
    mc_version: Option<&str>,
    server_host: Option<&str>,
    server_port: Option<u16>,
    server_name: Option<&str>,
) -> Result<(), String> {
    let url = format!("{}/presence/update", clean_base(api_url));
    let _ = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(10))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(serde_json::json!({
                "status": status,
                "is_public_server": is_public_server,
                "mc_version": mc_version,
                "server_host": server_host,
                "server_port": server_port,
                "server_name": server_name,
            }))
    })?;
    Ok(())
}

pub fn mc_supports_quick_play(version_id: &str) -> bool {
    let lower = version_id.to_lowercase();
    let mut parts = lower
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    major > 1 || (major == 1 && minor >= 20)
}

pub fn send_loopback_connect(
    port: u16,
    token: &str,
    host: &str,
    mc_port: u16,
) -> Result<(), String> {
    let addr: SocketAddr = format!("127.0.0.1:{}", port)
        .parse()
        .map_err(|e| format!("{}", e))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(800))
        .map_err(|e| format!("Хук клиента не отвечает: {}", e))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let payload = serde_json::json!({
        "token": token,
        "action": "connect",
        "host": host,
        "port": mc_port,
    });
    let mut line = payload.to_string();
    line.push('\n');
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("Ошибка отправки команды клиенту: {}", e))?;
    let _ = stream.flush();
    Ok(())
}

#[cfg(target_os = "macos")]
const KEYRING_SERVICE: &str = "milwhy-launcher";
#[cfg(target_os = "macos")]
const KEYRING_ACCOUNT: &str = "refresh_token";
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(not(target_os = "macos"))]
fn session_token_path() -> std::path::PathBuf {
    crate::core::storage::config_dir().join(".session")
}

pub fn save_refresh_token(token: &str) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        let path = session_token_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&path, token.trim()).map_err(|e| format!("save session: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let st = Command::new("security")
            .args([
                "add-generic-password",
                "-U",
                "-a",
                KEYRING_ACCOUNT,
                "-s",
                KEYRING_SERVICE,
                "-w",
                token,
            ])
            .status()
            .map_err(|e| format!("security: {}", e))?;
        if st.success() {
            Ok(())
        } else {
            Err("Не удалось сохранить токен в macOS Keychain".to_string())
        }
    }
}

pub fn load_refresh_token() -> Option<String> {
    #[cfg(not(target_os = "macos"))]
    {
        let path = session_token_path();
        let raw = std::fs::read_to_string(&path).ok()?;
        let trimmed = raw.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("security")
            .args([
                "find-generic-password",
                "-a",
                KEYRING_ACCOUNT,
                "-s",
                KEYRING_SERVICE,
                "-w",
            ])
            .output()
            .ok()?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

pub fn delete_refresh_token() {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = std::fs::remove_file(session_token_path());
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("security")
            .args([
                "delete-generic-password",
                "-a",
                KEYRING_ACCOUNT,
                "-s",
                KEYRING_SERVICE,
            ])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn expired_access_token_is_renewed_once_for_parallel_requests() {
        let api = std::env::var("MILWHY_TEST_API").expect("MILWHY_TEST_API");
        assert!(
            std::env::var("XDG_CONFIG_HOME").is_ok(),
            "would overwrite the real session"
        );
        let name = format!("t{}", std::process::id());
        register(&api, &name, "Password123").unwrap();
        for _ in 0..2 {
            std::thread::sleep(Duration::from_millis(2200));
            std::thread::scope(|scope| {
                let calls: Vec<_> = (0..6)
                    .map(|_| scope.spawn(|| fetch_friends(&api)))
                    .collect();
                for c in calls {
                    c.join().unwrap().unwrap();
                }
            });
        }
        assert!(restore_session(&api).is_ok());
        end_session(&api);
        assert_eq!(fetch_friends(&api).unwrap_err(), SESSION_EXPIRED);
    }
}
