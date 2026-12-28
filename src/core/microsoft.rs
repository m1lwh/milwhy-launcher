use crate::core::ely::open_browser_url;
use crate::models::account::{Account, AccountType};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

const MS_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MS_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_AUTH_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Clone)]
pub struct DeviceCodeInfo {
    pub user_code: String,
    pub verification_uri: String,
}

#[derive(Deserialize)]
struct DeviceCodeResp {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default = "default_interval")]
    interval: u64,
    #[serde(default = "default_expires")]
    expires_in: u64,
}

fn default_interval() -> u64 {
    5
}
fn default_expires() -> u64 {
    600
}

#[derive(Deserialize)]
struct MsTokenResp {
    access_token: String,
}

#[derive(Deserialize)]
struct MsTokenErr {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

#[derive(Serialize)]
struct XblReq<'a> {
    #[serde(rename = "Properties")]
    properties: XblProps<'a>,
    #[serde(rename = "RelyingParty")]
    relying_party: &'a str,
    #[serde(rename = "TokenType")]
    token_type: &'a str,
}

#[derive(Serialize)]
struct XblProps<'a> {
    #[serde(rename = "AuthMethod")]
    auth_method: &'a str,
    #[serde(rename = "SiteName")]
    site_name: &'a str,
    #[serde(rename = "RpsTicket")]
    rps_ticket: String,
}

#[derive(Serialize)]
struct XstsReq<'a> {
    #[serde(rename = "Properties")]
    properties: XstsProps<'a>,
    #[serde(rename = "RelyingParty")]
    relying_party: &'a str,
    #[serde(rename = "TokenType")]
    token_type: &'a str,
}

#[derive(Serialize)]
struct XstsProps<'a> {
    #[serde(rename = "SandboxId")]
    sandbox_id: &'a str,
    #[serde(rename = "UserTokens")]
    user_tokens: Vec<&'a str>,
}

#[derive(Deserialize)]
struct XboxAuthResp {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxClaims,
}

#[derive(Deserialize)]
struct XboxClaims {
    xui: Vec<XboxXui>,
}

#[derive(Deserialize)]
struct XboxXui {
    uhs: String,
}

#[derive(Serialize)]
struct McLoginReq {
    #[serde(rename = "identityToken")]
    identity_token: String,
}

#[derive(Deserialize)]
struct McLoginResp {
    access_token: String,
}

#[derive(Deserialize)]
struct McProfileResp {
    id: String,
    name: String,
}

pub fn authenticate_microsoft_browser(
    client_id: &str,
    on_code: impl FnOnce(DeviceCodeInfo),
) -> Result<Account, String> {
    let cid = client_id.trim();
    if cid.is_empty() {
        return Err("Укажите Microsoft Azure Client ID".to_string());
    }

    let dc_form = format!(
        "client_id={}&scope=XboxLive.signin%20offline_access",
        url_enc(cid)
    );
    let dc_resp = ureq::post(MS_DEVICE_CODE_URL)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("User-Agent", "MilwhyLauncher/0.1")
        .send_string(&dc_form)
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                format!(
                    "Microsoft OAuth2 ({}): {}",
                    code,
                    r.into_string().unwrap_or_default()
                )
            }
            other => format!("Ошибка сети Microsoft: {}", other),
        })?;
    let dc: DeviceCodeResp = dc_resp
        .into_json()
        .map_err(|e| format!("Ошибка JSON device code: {}", e))?;

    on_code(DeviceCodeInfo {
        user_code: dc.user_code.clone(),
        verification_uri: dc.verification_uri.clone(),
    });
    open_browser_url(&dc.verification_uri);

    let interval = Duration::from_secs(dc.interval.max(3));
    let deadline = Instant::now() + Duration::from_secs(dc.expires_in.min(600));
    let ms_access_token = loop {
        std::thread::sleep(interval);
        if Instant::now() >= deadline {
            return Err("Время ожидания входа в Microsoft истекло".to_string());
        }
        let poll_form = format!(
            "grant_type=urn:ietf:params:oauth:grant-type:device_code&client_id={}&device_code={}",
            url_enc(cid),
            url_enc(&dc.device_code)
        );
        match ureq::post(MS_TOKEN_URL)
            .set("Content-Type", "application/x-www-form-urlencoded")
            .set("User-Agent", "MilwhyLauncher/0.1")
            .send_string(&poll_form)
        {
            Ok(resp) => {
                let tok: MsTokenResp = resp
                    .into_json()
                    .map_err(|e| format!("Ошибка JSON токена Microsoft: {}", e))?;
                break tok.access_token;
            }
            Err(ureq::Error::Status(_, resp)) => {
                let body = resp.into_string().unwrap_or_default();
                if let Ok(err) = serde_json::from_str::<MsTokenErr>(&body) {
                    if err.error == "authorization_pending" || err.error == "slow_down" {
                        continue;
                    }
                    return Err(format!(
                        "Microsoft: {} - {}",
                        err.error, err.error_description
                    ));
                }
                return Err(format!("Microsoft ошибка: {}", body));
            }
            Err(e) => return Err(format!("Ошибка сети Microsoft: {}", e)),
        }
    };

    let xbl_payload = XblReq {
        properties: XblProps {
            auth_method: "RPS",
            site_name: "user.auth.xboxlive.com",
            rps_ticket: format!("d={}", ms_access_token),
        },
        relying_party: "http://auth.xboxlive.com",
        token_type: "JWT",
    };
    let xbl: XboxAuthResp = ureq::post(XBL_AUTH_URL)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_json(&xbl_payload)
        .map_err(|e| format!("Ошибка Xbox Live: {}", e))?
        .into_json()
        .map_err(|e| format!("Ошибка JSON Xbox Live: {}", e))?;
    let uhs = xbl
        .display_claims
        .xui
        .first()
        .map(|x| x.uhs.clone())
        .ok_or_else(|| "Пустой UHS в ответе Xbox Live".to_string())?;

    let xsts_payload = XstsReq {
        properties: XstsProps {
            sandbox_id: "RETAIL",
            user_tokens: vec![&xbl.token],
        },
        relying_party: "rp://api.minecraftservices.com/",
        token_type: "JWT",
    };
    let xsts: XboxAuthResp = ureq::post(XSTS_AUTH_URL)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_json(&xsts_payload)
        .map_err(|e| format!("Ошибка XSTS: {}", e))?
        .into_json()
        .map_err(|e| format!("Ошибка JSON XSTS: {}", e))?;

    let mc_login = McLoginReq {
        identity_token: format!("XBL3.0 x={};{}", uhs, xsts.token),
    };
    let mc_tok: McLoginResp = ureq::post(MC_AUTH_URL)
        .set("Content-Type", "application/json")
        .send_json(&mc_login)
        .map_err(|e| format!("Ошибка Minecraft Services: {}", e))?
        .into_json()
        .map_err(|e| format!("Ошибка JSON Minecraft Services: {}", e))?;

    let profile: McProfileResp = ureq::get(MC_PROFILE_URL)
        .set("Authorization", &format!("Bearer {}", mc_tok.access_token))
        .call()
        .map_err(|e| format!("Профиль Minecraft не найден (нет лицензии?): {}", e))?
        .into_json()
        .map_err(|e| format!("Ошибка JSON профиля Minecraft: {}", e))?;

    Ok(Account {
        id: format!("ms:{}", profile.id),
        username: profile.name,
        uuid: profile.id,
        account_type: AccountType::Microsoft,
        access_token: Some(mc_tok.access_token),
        client_token: None,
        skin_url: None,
        avatar_url: None,
        added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        email: None,
        use_ely_skin: false,
        custom_avatar_path: None,
    })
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
