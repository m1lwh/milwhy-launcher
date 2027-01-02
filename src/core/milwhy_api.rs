use crate::models::account::Account;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::Mutex;
use std::time::Duration;

pub const MILWHY_API_URL: &str = "https://milwhy.lol";
pub const MILWHY_SITE_URL: &str = "https://milwhy.lol/account.html";
pub const MILWHY_PROFILE_URL: &str = "https://milwhy.lol/profile.html";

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
    pub has_plus: bool,
    #[serde(default)]
    pub plus_lifetime: bool,
    #[serde(default)]
    pub plus_tier: String,
    #[serde(default)]
    pub monitor_trial_used: bool,
    #[serde(default)]
    pub plus_ai_used: u32,
    #[serde(default = "default_plus_ai_limit")]
    pub plus_ai_limit: u32,
    #[serde(default)]
    pub plus_ai_unlimited: bool,
    #[serde(default)]
    pub plus_ai_reset_at: u64,
    #[serde(default)]
    pub playtime_secs: u64,
}

fn default_plus_ai_limit() -> u32 {
    100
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
    pub sender_has_plus: bool,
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
    pub sender_has_plus: bool,
    #[serde(default)]
    pub target_is_owner: bool,
    #[serde(default)]
    pub target_has_plus: bool,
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
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub has_plus: bool,
    #[serde(default)]
    pub plus_lifetime: bool,
    #[serde(default)]
    pub plus_tier: String,
    #[serde(default)]
    pub presence: FriendPresence,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct PublicProfile {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub has_custom_skin: bool,
    #[serde(default)]
    pub skin_model: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub has_plus: bool,
    #[serde(default)]
    pub plus_lifetime: bool,
    #[serde(default)]
    pub plus_tier: String,
    #[serde(default)]
    pub profile_visibility: String,
    #[serde(default)]
    pub is_self: bool,
    #[serde(default)]
    pub is_friend: bool,
    #[serde(default)]
    pub relationship: String,
    #[serde(default)]
    pub can_send_friend_request: bool,
    #[serde(default)]
    pub allow_friend_requests: bool,
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub profile_status: String,
    #[serde(default)]
    pub profile_bio: String,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub followers_count: u64,
    #[serde(default)]
    pub following_count: u64,
    #[serde(default)]
    pub is_following: bool,
    #[serde(default)]
    pub published_builds_count: usize,
    #[serde(default)]
    pub created_at: u64,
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

pub fn fetch_public_profile(api_url: &str, uuid_or_name: &str) -> Result<PublicProfile, String> {
    let clean = uuid_or_name.trim();
    if clean.is_empty() {
        return Err("Введите никнейм игрока".to_string());
    }
    let url = format!(
        "{}/users/{}/profile",
        clean_base(api_url),
        url_encode_segment(clean)
    );
    let resp = authorized(api_url, |access_token| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .call()
    })?;
    resp.into_json::<PublicProfile>()
        .map_err(|e| e.to_string())
}

pub fn fetch_user_achievements(
    api_url: &str,
    uuid_or_name: &str,
) -> Result<AchievementsResponse, String> {
    let clean = uuid_or_name.trim();
    if clean.is_empty() {
        return Err("Введите никнейм игрока".to_string());
    }
    let url = format!(
        "{}/users/{}/achievements",
        clean_base(api_url),
        url_encode_segment(clean)
    );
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

fn url_encode_segment(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorAction {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MonitorAiResponse {
    pub analysis: String,
    #[serde(default)]
    pub actions: Vec<MonitorAction>,
    #[serde(default)]
    pub trial_used: bool,
    #[serde(default)]
    pub has_plus: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_monitor_session(
    api_url: &str,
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
    logs_excerpt: &str,
    current_java: &str,
    current_ram_mb: u32,
    current_jvm_preset: &str,
    installed_mods: &[String],
) -> Result<MonitorAiResponse, String> {
    let url = format!("{}/ai/monitor", clean_base(api_url));
    let body = serde_json::json!({
        "build_id": build_id,
        "mc_version": mc_version,
        "duration_secs": duration_secs,
        "avg_cpu": avg_cpu,
        "peak_cpu": peak_cpu,
        "avg_ram_mb": avg_ram_mb,
        "peak_ram_mb": peak_ram_mb,
        "avg_fps": avg_fps,
        "min_fps": min_fps,
        "lag_warnings": lag_warnings,
        "logs_excerpt": logs_excerpt,
        "current_java": current_java,
        "current_ram_mb": current_ram_mb,
        "current_jvm_preset": current_jvm_preset,
        "installed_mods": installed_mods,
    });
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(50))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(body.clone())
    })?;
    resp.into_json::<MonitorAiResponse>()
        .map_err(|e| format!("Ошибка ответа сервера: {}", e))
}

#[derive(Debug, Clone, Deserialize)]
pub struct AiChatReply {
    pub answer: String,
    #[serde(default)]
    pub plus_ai_used: Option<u32>,
    #[serde(default)]
    pub plus_ai_limit: Option<u32>,
    #[serde(default)]
    pub plus_ai_unlimited: Option<bool>,
    #[serde(default)]
    pub plus_ai_reset_at: Option<u64>,
}

pub fn send_ai_chat_message(
    api_url: &str,
    message: &str,
    context: &str,
    history: &[(String, String)],
) -> Result<AiChatReply, String> {
    let url = format!("{}/ai/plus-chat", clean_base(api_url));
    let hist_json: Vec<serde_json::Value> = history
        .iter()
        .map(|(r, t)| serde_json::json!({ "role": r, "text": t }))
        .collect();
    let body = serde_json::json!({
        "message": message,
        "context": context,
        "history": hist_json,
    });
    let resp = authorized(api_url, |access_token| {
        ureq::post(&url)
            .timeout(Duration::from_secs(45))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", access_token))
            .send_json(body.clone())
    })?;
    resp.into_json::<AiChatReply>()
        .map_err(|e| format!("Ошибка ответа сервера: {}", e))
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

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ShowcaseQuota {
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub used: usize,
    #[serde(default)]
    pub unlimited: bool,
    #[serde(default)]
    pub can_publish: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ShowcaseImage {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub position: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ShowcaseComment {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub user_has_plus: bool,
    #[serde(default)]
    pub user_is_owner: bool,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub can_delete: bool,
    #[serde(default)]
    pub can_moderate: bool,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ShowcaseBuild {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub loader_version: String,
    #[serde(default)]
    pub mod_count: usize,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub owner_uuid: String,
    #[serde(default)]
    pub owner_has_plus: bool,
    #[serde(default)]
    pub owner_is_owner: bool,
    #[serde(default)]
    pub owner_avatar_url: Option<String>,
    #[serde(default)]
    pub owner_skin_url: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub banner_url: Option<String>,
    #[serde(default)]
    pub images: Vec<ShowcaseImage>,
    #[serde(default)]
    pub projects: Vec<serde_json::Value>,
    #[serde(default)]
    pub comments: Vec<ShowcaseComment>,
    #[serde(default)]
    pub likes_count: u64,
    #[serde(default)]
    pub installs_count: u64,
    #[serde(default)]
    pub comments_count: u64,
    #[serde(default)]
    pub liked_by_me: bool,
    #[serde(default)]
    pub author_followed: bool,
    #[serde(default)]
    pub is_mine: bool,
    #[serde(default)]
    pub can_manage: bool,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct ShowcaseListResp {
    #[serde(default)]
    builds: Vec<ShowcaseBuild>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct ShowcaseCommentsResp {
    #[serde(default)]
    comments: Vec<ShowcaseComment>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct LikeToggleResp {
    #[serde(default)]
    pub liked: bool,
    #[serde(default)]
    pub likes_count: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct FollowToggleResp {
    #[serde(default)]
    pub following: bool,
    #[serde(default)]
    pub followers_count: u64,
}

pub fn fetch_showcase_quota(api_url: &str) -> Result<ShowcaseQuota, String> {
    let url = format!("{}/showcase/quota", clean_base(api_url));
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ShowcaseQuota>().map_err(|e| e.to_string())
}

pub fn fetch_showcase_builds(
    api_url: &str,
    sort: &str,
    query: &str,
    author: &str,
) -> Result<Vec<ShowcaseBuild>, String> {
    let url = format!(
        "{}/showcase/builds?sort={}&q={}&author={}&limit=40",
        clean_base(api_url),
        url_encode_segment(sort),
        url_encode_segment(query.trim()),
        url_encode_segment(author.trim()),
    );
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ShowcaseListResp>()
        .map(|r| r.builds)
        .map_err(|e| e.to_string())
}

pub fn fetch_showcase_detail(api_url: &str, code: &str) -> Result<ShowcaseBuild, String> {
    let url = format!(
        "{}/showcase/builds/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ShowcaseBuild>().map_err(|e| e.to_string())
}

pub fn publish_showcase_build(
    api_url: &str,
    name: &str,
    summary: &str,
    description: &str,
    mc_version: &str,
    loader: &str,
    loader_version: &str,
    build: serde_json::Value,
) -> Result<ShowcaseBuild, String> {
    let url = format!("{}/showcase/builds", clean_base(api_url));
    let body = serde_json::json!({
        "name": name,
        "summary": summary,
        "description": description,
        "mc_version": mc_version,
        "loader": loader,
        "loader_version": loader_version,
        "build": build,
    });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(25))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<ShowcaseBuild>().map_err(|e| e.to_string())
}

pub fn update_showcase_build(
    api_url: &str,
    code: &str,
    name: &str,
    summary: &str,
    description: &str,
) -> Result<ShowcaseBuild, String> {
    let url = format!(
        "{}/showcase/builds/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let body = serde_json::json!({
        "name": name,
        "summary": summary,
        "description": description,
    });
    let resp = authorized(api_url, |tok| {
        ureq::patch(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<ShowcaseBuild>().map_err(|e| e.to_string())
}

pub fn delete_showcase_build(api_url: &str, code: &str) -> Result<(), String> {
    let url = format!(
        "{}/showcase/builds/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    Ok(())
}

pub fn upload_showcase_media(
    api_url: &str,
    code: &str,
    kind: &str,
    filename: &str,
    bytes: &[u8],
) -> Result<ShowcaseBuild, String> {
    let url = format!(
        "{}/showcase/builds/{}/media",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let boundary = format!("----MilwhyShowcase{}", uuid::Uuid::new_v4().simple());
    let lower = filename.to_lowercase();
    let content_type = if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else {
        "image/png"
    };
    let safe_name: String = filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-')
        .take(64)
        .collect();
    let safe_name = if safe_name.is_empty() {
        "image.png".to_string()
    } else {
        safe_name
    };
    let mut body = Vec::with_capacity(bytes.len() + 512);
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"kind\"\r\n\r\n{}\r\n",
            kind
        )
        .as_bytes(),
    );
    body.extend_from_slice(format!("--{}\r\n", boundary).as_bytes());
    body.extend_from_slice(
        format!(
            "Content-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
            safe_name, content_type
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n");
    body.extend_from_slice(format!("--{}--\r\n", boundary).as_bytes());
    let ctype = format!("multipart/form-data; boundary={}", boundary);
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(45))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .set("Content-Type", &ctype)
            .send_bytes(&body)
    })?;
    resp.into_json::<ShowcaseBuild>().map_err(|e| e.to_string())
}

pub fn delete_showcase_image(
    api_url: &str,
    code: &str,
    image_id: i64,
) -> Result<ShowcaseBuild, String> {
    let url = format!(
        "{}/showcase/builds/{}/images/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase()),
        image_id
    );
    let resp = authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ShowcaseBuild>().map_err(|e| e.to_string())
}

pub fn toggle_showcase_like(api_url: &str, code: &str) -> Result<LikeToggleResp, String> {
    let url = format!(
        "{}/showcase/builds/{}/like",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<LikeToggleResp>().map_err(|e| e.to_string())
}

pub fn add_showcase_comment(
    api_url: &str,
    code: &str,
    text: &str,
) -> Result<Vec<ShowcaseComment>, String> {
    let url = format!(
        "{}/showcase/builds/{}/comments",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let body = serde_json::json!({ "body": text });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<ShowcaseCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
}

pub fn delete_showcase_comment(
    api_url: &str,
    code: &str,
    comment_id: i64,
) -> Result<Vec<ShowcaseComment>, String> {
    let url = format!(
        "{}/showcase/builds/{}/comments/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase()),
        comment_id
    );
    let resp = authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ShowcaseCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
}

pub fn moderate_showcase_comment(
    api_url: &str,
    code: &str,
    comment_id: i64,
    action: &str,
) -> Result<Vec<ShowcaseComment>, String> {
    let url = format!(
        "{}/showcase/builds/{}/comments/{}/moderate",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase()),
        comment_id
    );
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_form(&[("action", action)])
    })?;
    resp.into_json::<ShowcaseCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
}

pub fn toggle_follow_user(api_url: &str, username: &str) -> Result<FollowToggleResp, String> {
    let url = format!(
        "{}/users/{}/follow",
        clean_base(api_url),
        url_encode_segment(username.trim())
    );
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<FollowToggleResp>()
        .map_err(|e| e.to_string())
}

pub fn install_showcase_build(api_url: &str, code: &str) -> Result<SharedBuildInfo, String> {
    let url = format!(
        "{}/showcase/builds/{}/install",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(20))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(extract_error)?;
    resp.into_json::<SharedBuildInfo>().map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct CoopQuota {
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub limit: usize,
    #[serde(default)]
    pub used: usize,
    #[serde(default)]
    pub can_create: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct CoopRoom {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub owner_has_plus: bool,
    #[serde(default)]
    pub owner_is_owner: bool,
    #[serde(default)]
    pub build_name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub friends_only: bool,
    #[serde(default)]
    pub is_mine: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub expires_at: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoopRoomsResponse {
    #[serde(default)]
    pub quota: CoopQuota,
    #[serde(default)]
    pub my_rooms: Vec<CoopRoom>,
    #[serde(default)]
    pub friend_rooms: Vec<CoopRoom>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoopCreateResp {
    pub room: CoopRoom,
    pub quota: CoopQuota,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct CoopRoomOnlyResp {
    room: CoopRoom,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct CoopCloseResp {
    #[serde(default)]
    quota: CoopQuota,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CoopJoinTarget {
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub build_name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
}

pub fn fetch_coop_rooms(api_url: &str) -> Result<CoopRoomsResponse, String> {
    let url = format!("{}/coop/rooms", clean_base(api_url));
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<CoopRoomsResponse>()
        .map_err(|e| e.to_string())
}

pub fn create_coop_room(
    api_url: &str,
    build_name: &str,
    mc_version: &str,
    loader: &str,
    address: &str,
    friends_only: bool,
) -> Result<CoopCreateResp, String> {
    let url = format!("{}/coop/rooms", clean_base(api_url));
    let body = serde_json::json!({
        "build_name": build_name,
        "mc_version": mc_version,
        "loader": loader,
        "address": address,
        "friends_only": friends_only,
    });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<CoopCreateResp>().map_err(|e| e.to_string())
}

pub fn update_coop_room_address(
    api_url: &str,
    code: &str,
    address: &str,
) -> Result<CoopRoom, String> {
    let url = format!(
        "{}/coop/rooms/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let body = serde_json::json!({ "address": address });
    let resp = authorized(api_url, |tok| {
        ureq::patch(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<CoopRoomOnlyResp>()
        .map(|r| r.room)
        .map_err(|e| e.to_string())
}

pub fn close_coop_room(api_url: &str, code: &str) -> Result<CoopQuota, String> {
    let url = format!(
        "{}/coop/rooms/{}",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let resp = authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<CoopCloseResp>()
        .map(|r| r.quota)
        .map_err(|e| e.to_string())
}

pub fn join_coop_room(api_url: &str, code: &str) -> Result<CoopJoinTarget, String> {
    let url = format!(
        "{}/coop/rooms/{}/join",
        clean_base(api_url),
        url_encode_segment(&code.trim().to_uppercase())
    );
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<CoopJoinTarget>().map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ActivityItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub user_has_plus: bool,
    #[serde(default)]
    pub user_is_owner: bool,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub build_code: String,
    #[serde(default)]
    pub playtime_secs: u64,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ActivityFeedResp {
    #[serde(default)]
    pub items: Vec<ActivityItem>,
    #[serde(default)]
    pub friends_count: usize,
}

pub fn fetch_activity_feed(api_url: &str, kind: &str) -> Result<ActivityFeedResp, String> {
    let url = format!(
        "{}/feed/activity?kind={}&limit=60",
        clean_base(api_url),
        url_encode_segment(kind)
    );
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ActivityFeedResp>()
        .map_err(|e| e.to_string())
}

// --- Direct Messages ---

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct DmConversation {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub uuid: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub has_plus: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub presence: FriendPresence,
    #[serde(default)]
    pub last_message: String,
    #[serde(default)]
    pub last_from_me: bool,
    #[serde(default)]
    pub last_at: u64,
    #[serde(default)]
    pub unread_count: usize,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DmConversationsResp {
    #[serde(default)]
    pub conversations: Vec<DmConversation>,
    #[serde(default)]
    pub unread_total: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct DmMessage {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub sender_id: i64,
    #[serde(default)]
    pub from_me: bool,
    #[serde(default)]
    pub sender_name: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub delivered: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct DmThreadResp {
    #[serde(default)]
    pub peer: String,
    #[serde(default)]
    pub peer_has_plus: bool,
    #[serde(default)]
    pub peer_is_owner: bool,
    #[serde(default)]
    pub messages: Vec<DmMessage>,
}

pub fn fetch_dm_conversations(api_url: &str) -> Result<DmConversationsResp, String> {
    let url = format!("{}/dm/conversations", clean_base(api_url));
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<DmConversationsResp>()
        .map_err(|e| e.to_string())
}

pub fn fetch_dm_thread(api_url: &str, username: &str) -> Result<DmThreadResp, String> {
    let url = format!(
        "{}/dm/{}",
        clean_base(api_url),
        url_encode_segment(username.trim())
    );
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<DmThreadResp>().map_err(|e| e.to_string())
}

pub fn send_dm_message(
    api_url: &str,
    username: &str,
    text: &str,
) -> Result<DmThreadResp, String> {
    let url = format!(
        "{}/dm/{}",
        clean_base(api_url),
        url_encode_segment(username.trim())
    );
    let body = serde_json::json!({ "body": text });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<DmThreadResp>().map_err(|e| e.to_string())
}

pub fn delete_dm_message(api_url: &str, msg_id: i64) -> Result<(), String> {
    let url = format!("{}/dm/messages/{}", clean_base(api_url), msg_id);
    authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    Ok(())
}

// --- Game Lobbies ---

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LobbyMember {
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub has_plus: bool,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub presence: FriendPresence,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LobbyServerOption {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub proposed_by: String,
    #[serde(default)]
    pub votes: usize,
    #[serde(default)]
    pub voted_by_me: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct GameLobby {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub mc_version: String,
    #[serde(default)]
    pub loader: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub is_owner: bool,
    #[serde(default)]
    pub my_ready: bool,
    #[serde(default)]
    pub ready_count: usize,
    #[serde(default)]
    pub members_count: usize,
    #[serde(default)]
    pub members: Vec<LobbyMember>,
    #[serde(default)]
    pub servers: Vec<LobbyServerOption>,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct LobbiesListResp {
    #[serde(default)]
    lobbies: Vec<GameLobby>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct LobbyOneResp {
    lobby: GameLobby,
}

pub fn fetch_lobbies(api_url: &str) -> Result<Vec<GameLobby>, String> {
    let url = format!("{}/lobbies", clean_base(api_url));
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<LobbiesListResp>()
        .map(|r| r.lobbies)
        .map_err(|e| e.to_string())
}

pub fn create_lobby(
    api_url: &str,
    name: &str,
    mc_version: &str,
    loader: &str,
) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies", clean_base(api_url));
    let body = serde_json::json!({
        "name": name,
        "mc_version": mc_version,
        "loader": loader,
    });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn invite_to_lobby(api_url: &str, lobby_id: i64, username: &str) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies/{}/invite", clean_base(api_url), lobby_id);
    let body = serde_json::json!({ "username": username });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn set_lobby_ready(api_url: &str, lobby_id: i64, ready: bool) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies/{}/ready", clean_base(api_url), lobby_id);
    let body = serde_json::json!({ "ready": ready });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn add_lobby_server(
    api_url: &str,
    lobby_id: i64,
    name: &str,
    host: &str,
) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies/{}/servers", clean_base(api_url), lobby_id);
    let body = serde_json::json!({ "name": name, "host": host, "port": 25565 });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn vote_lobby_server(api_url: &str, lobby_id: i64, server_id: i64) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies/{}/vote", clean_base(api_url), lobby_id);
    let body = serde_json::json!({ "server_id": server_id });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn set_lobby_status(api_url: &str, lobby_id: i64, status: &str) -> Result<GameLobby, String> {
    let url = format!("{}/lobbies/{}/status", clean_base(api_url), lobby_id);
    let body = serde_json::json!({ "status": status });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<LobbyOneResp>()
        .map(|r| r.lobby)
        .map_err(|e| e.to_string())
}

pub fn delete_or_leave_lobby(api_url: &str, lobby_id: i64) -> Result<(), String> {
    let url = format!("{}/lobbies/{}", clean_base(api_url), lobby_id);
    authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    Ok(())
}

// --- Community Themes ---

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ThemeQuota {
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub limit: usize,
    #[serde(default)]
    pub used: usize,
    #[serde(default)]
    pub can_publish: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ThemeComment {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub user_id: i64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub user_has_plus: bool,
    #[serde(default)]
    pub user_is_owner: bool,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub can_delete: bool,
    #[serde(default)]
    pub can_moderate: bool,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct CommunityTheme {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub owner_id: i64,
    #[serde(default)]
    pub owner_name: String,
    #[serde(default)]
    pub owner_has_plus: bool,
    #[serde(default)]
    pub owner_is_owner: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub theme: serde_json::Value,
    #[serde(default)]
    pub dominant_hex: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub avg_rating: f64,
    #[serde(default)]
    pub ratings_count: usize,
    #[serde(default)]
    pub my_rating: u8,
    #[serde(default)]
    pub installs_count: u64,
    #[serde(default)]
    pub comments_count: u64,
    #[serde(default)]
    pub can_manage: bool,
    #[serde(default)]
    pub comments: Vec<ThemeComment>,
    #[serde(default)]
    pub created_at: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct ThemesListResp {
    #[serde(default)]
    themes: Vec<CommunityTheme>,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct ThemeCommentsResp {
    #[serde(default)]
    comments: Vec<ThemeComment>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ThemeRateResp {
    #[serde(default)]
    pub avg_rating: f64,
    #[serde(default)]
    pub ratings_count: usize,
    #[serde(default)]
    pub my_rating: u8,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ThemeInstallResp {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub theme: serde_json::Value,
}

pub fn fetch_theme_quota(api_url: &str) -> Result<ThemeQuota, String> {
    let url = format!("{}/themes/quota", clean_base(api_url));
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ThemeQuota>().map_err(|e| e.to_string())
}

pub fn fetch_themes(api_url: &str, sort: &str, q: &str) -> Result<Vec<CommunityTheme>, String> {
    let url = format!(
        "{}/themes?sort={}&q={}&limit=40",
        clean_base(api_url),
        url_encode_segment(sort),
        url_encode_segment(q.trim()),
    );
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ThemesListResp>()
        .map(|r| r.themes)
        .map_err(|e| e.to_string())
}

pub fn fetch_theme_detail(api_url: &str, theme_id: i64) -> Result<CommunityTheme, String> {
    let url = format!("{}/themes/{}", clean_base(api_url), theme_id);
    let resp = authorized(api_url, |tok| {
        ureq::get(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<CommunityTheme>().map_err(|e| e.to_string())
}

pub fn publish_theme(
    api_url: &str,
    name: &str,
    description: &str,
    theme: serde_json::Value,
) -> Result<CommunityTheme, String> {
    let url = format!("{}/themes", clean_base(api_url));
    let body = serde_json::json!({
        "name": name,
        "description": description,
        "theme": theme,
    });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<CommunityTheme>().map_err(|e| e.to_string())
}

pub fn delete_theme(api_url: &str, theme_id: i64) -> Result<(), String> {
    let url = format!("{}/themes/{}", clean_base(api_url), theme_id);
    authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    Ok(())
}

pub fn install_theme(api_url: &str, theme_id: i64) -> Result<ThemeInstallResp, String> {
    let url = format!("{}/themes/{}/install", clean_base(api_url), theme_id);
    let resp = ureq::post(&url)
        .timeout(Duration::from_secs(15))
        .set("User-Agent", "MilwhyLauncher/0.1")
        .call()
        .map_err(extract_error)?;
    resp.into_json::<ThemeInstallResp>()
        .map_err(|e| e.to_string())
}

pub fn rate_theme(api_url: &str, theme_id: i64, rating: u8) -> Result<ThemeRateResp, String> {
    let url = format!("{}/themes/{}/rate", clean_base(api_url), theme_id);
    let body = serde_json::json!({ "rating": rating });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<ThemeRateResp>().map_err(|e| e.to_string())
}

pub fn add_theme_comment(
    api_url: &str,
    theme_id: i64,
    text: &str,
) -> Result<Vec<ThemeComment>, String> {
    let url = format!("{}/themes/{}/comments", clean_base(api_url), theme_id);
    let body = serde_json::json!({ "body": text });
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_json(body.clone())
    })?;
    resp.into_json::<ThemeCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
}

pub fn delete_theme_comment(
    api_url: &str,
    theme_id: i64,
    comment_id: i64,
) -> Result<Vec<ThemeComment>, String> {
    let url = format!(
        "{}/themes/{}/comments/{}",
        clean_base(api_url),
        theme_id,
        comment_id
    );
    let resp = authorized(api_url, |tok| {
        ureq::delete(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .call()
    })?;
    resp.into_json::<ThemeCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
}

pub fn moderate_theme_comment(
    api_url: &str,
    theme_id: i64,
    comment_id: i64,
    action: &str,
) -> Result<Vec<ThemeComment>, String> {
    let url = format!(
        "{}/themes/{}/comments/{}/moderate",
        clean_base(api_url),
        theme_id,
        comment_id
    );
    let resp = authorized(api_url, |tok| {
        ureq::post(&url)
            .timeout(Duration::from_secs(15))
            .set("User-Agent", "MilwhyLauncher/0.1")
            .set("Authorization", &format!("Bearer {}", tok))
            .send_form(&[("action", action)])
    })?;
    resp.into_json::<ThemeCommentsResp>()
        .map(|r| r.comments)
        .map_err(|e| e.to_string())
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
