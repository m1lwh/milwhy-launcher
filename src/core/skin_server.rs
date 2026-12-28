//! Local Yggdrasil API for authlib-injector: gives Minecraft the skin and cape of
//! the Milwhy account. Textures are cached on disk, so they also show up when the
//! Milwhy backend is asleep or offline.
use crate::core::milwhy_api::MILWHY_API_URL;
use crate::core::storage::data_dir;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::{EncodePublicKey, LineEnding};
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

/// Answer of `GET /users/{uuid}/textures`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct UserTextures {
    uuid: String,
    username: String,
    #[serde(default)]
    skin_url: Option<String>,
    #[serde(default)]
    skin_model: Option<String>,
    #[serde(default)]
    cape_url: Option<String>,
}

fn textures_dir() -> PathBuf {
    data_dir().join("milwhy_textures")
}

/// Account ids become file names, so only plain hex uuids are accepted.
fn clean_uuid(uuid: &str) -> Option<String> {
    let id = uuid.replace('-', "").to_lowercase();
    (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

fn cached(dir: &Path, id: &str) -> Option<UserTextures> {
    serde_json::from_slice(&fs::read(dir.join(format!("{id}.json"))).ok()?).ok()
}

pub fn is_cached(uuid: &str) -> bool {
    clean_uuid(uuid).is_some_and(|id| cached(&textures_dir(), &id).is_some())
}

/// Downloads the current skin and cape of a Milwhy account into the cache.
pub fn sync_textures(uuid: &str, timeout: Duration) -> Result<(), String> {
    let id = clean_uuid(uuid).ok_or("Некорректный UUID аккаунта Milwhy")?;
    let dir = textures_dir();
    let get = |url: &str| {
        ureq::get(url)
            .timeout(timeout)
            .set("User-Agent", "MilwhyLauncher/0.1")
            .call()
            .map_err(|e| e.to_string())
    };
    let fresh: UserTextures = get(&format!("{MILWHY_API_URL}/users/{id}/textures"))?
        .into_json()
        .map_err(|e| e.to_string())?;
    // Texture URLs carry a version, so an equal answer means equal files.
    if cached(&dir, &id).as_ref() == Some(&fresh) {
        return Ok(());
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (kind, url) in [("skin", &fresh.skin_url), ("cape", &fresh.cape_url)] {
        let file = dir.join(format!("{id}.{kind}.png"));
        let Some(url) = url else {
            let _ = fs::remove_file(&file);
            continue;
        };
        let mut png = Vec::new();
        get(url)?
            .into_reader()
            .take(1024 * 1024)
            .read_to_end(&mut png)
            .map_err(|e| e.to_string())?;
        image::load_from_memory(&png).map_err(|e| format!("{kind}: {e}"))?;
        fs::write(&file, png).map_err(|e| e.to_string())?;
    }
    // Written last: a failed download above is retried on the next sync.
    let meta = serde_json::to_vec(&fresh).map_err(|e| e.to_string())?;
    fs::write(dir.join(format!("{id}.json")), meta).map_err(|e| e.to_string())
}

struct SkinServer {
    base_url: String,
    dir: PathBuf,
    key: SigningKey<Sha1>,
    public_key_pem: String,
}

/// Starts the server once per launcher run and returns its API root.
#[allow(dead_code)]
pub fn start() -> Result<String, String> {
    static URL: OnceLock<Result<String, String>> = OnceLock::new();
    URL.get_or_init(|| start_in(textures_dir())).clone()
}

fn start_in(dir: PathBuf) -> Result<String, String> {
    let key = RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048).map_err(|e| e.to_string())?;
    let public_key_pem = key
        .to_public_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|e| e.to_string())?;
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let base_url = format!("http://127.0.0.1:{port}");
    let server = Arc::new(SkinServer {
        base_url: base_url.clone(),
        dir,
        key: SigningKey::new(key),
        public_key_pem,
    });
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let server = server.clone();
            thread::spawn(move || {
                let _ = server.handle(stream);
            });
        }
    });
    Ok(base_url)
}

impl SkinServer {
    fn handle(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut reader = BufReader::new(stream.try_clone()?).take(256 * 1024);
        let mut request = String::new();
        reader.read_line(&mut request)?;
        let mut body_len = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':') {
                if k.eq_ignore_ascii_case("content-length") {
                    body_len = v.trim().parse().unwrap_or(0);
                }
            }
        }
        // Closing with unread data would reset the connection before the answer arrives.
        std::io::copy(&mut reader.take(body_len), &mut std::io::sink())?;

        let path = request.split_whitespace().nth(1).unwrap_or("/");
        let (status, mime, body) = self.respond(path.split('?').next().unwrap_or("/"));
        let mut stream = stream;
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        stream.write_all(&body)
    }

    fn respond(&self, path: &str) -> (&'static str, &'static str, Vec<u8>) {
        const JSON: &str = "application/json; charset=utf-8";
        if path == "/" {
            let meta = json!({
                "meta": {"serverName": "Milwhy", "implementationName": "milwhy-launcher"},
                "skinDomains": ["127.0.0.1"],
                "signaturePublickey": self.public_key_pem,
            });
            return ("200 OK", JSON, meta.to_string().into_bytes());
        }
        if let Some(uuid) = path.strip_prefix("/sessionserver/session/minecraft/profile/") {
            return match self.profile(uuid) {
                Some(p) => ("200 OK", JSON, p.to_string().into_bytes()),
                None => ("204 No Content", JSON, Vec::new()),
            };
        }
        // `/textures/{uuid}/{kind}/{sha1}`: the game caches textures by the last segment.
        if let Some(rest) = path.strip_prefix("/textures/") {
            let mut parts = rest.split('/');
            if let (Some(id), Some(kind @ ("skin" | "cape"))) =
                (parts.next().and_then(clean_uuid), parts.next())
            {
                if let Ok(png) = fs::read(self.dir.join(format!("{id}.{kind}.png"))) {
                    return ("200 OK", "image/png", png);
                }
            }
        }
        match path {
            "/api/profiles/minecraft" => ("200 OK", JSON, b"[]".to_vec()),
            "/sessionserver/session/minecraft/join" => ("204 No Content", JSON, Vec::new()),
            _ => ("404 Not Found", JSON, b"{}".to_vec()),
        }
    }

    fn profile(&self, uuid: &str) -> Option<serde_json::Value> {
        let id = clean_uuid(uuid)?;
        let user = cached(&self.dir, &id)?;
        let texture = |kind: &str| {
            let png = fs::read(self.dir.join(format!("{id}.{kind}.png"))).ok()?;
            let hash = hex::encode(Sha1::digest(&png));
            Some(json!({"url": format!("{}/textures/{id}/{kind}/{hash}", self.base_url)}))
        };
        let mut textures = serde_json::Map::new();
        if let Some(mut skin) = texture("skin") {
            if user.skin_model.as_deref() == Some("slim") {
                skin["metadata"] = json!({"model": "slim"});
            }
            textures.insert("SKIN".into(), skin);
        }
        if let Some(cape) = texture("cape") {
            textures.insert("CAPE".into(), cape);
        }
        let value = BASE64.encode(
            json!({
                "timestamp": chrono::Utc::now().timestamp_millis(),
                "profileId": id,
                "profileName": user.username,
                "textures": textures,
            })
            .to_string(),
        );
        let signature = BASE64.encode(self.key.sign(value.as_bytes()).to_bytes());
        Some(json!({
            "id": id,
            "name": user.username,
            "properties": [{"name": "textures", "value": value, "signature": signature}],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs8::DecodePublicKey;
    use rsa::signature::Verifier;

    const ID: &str = "135ecd473cbd5be89eee91574bab80ef";

    fn serve(name: &str, cape: bool) -> (String, PathBuf) {
        let dir = std::env::temp_dir().join(format!("milwhy_{name}_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let user = json!({"uuid": ID, "username": "tester", "skin_model": "slim"});
        fs::write(dir.join(format!("{ID}.json")), user.to_string()).unwrap();
        fs::write(dir.join(format!("{ID}.skin.png")), b"skin-bytes").unwrap();
        if cape {
            fs::write(dir.join(format!("{ID}.cape.png")), b"cape-bytes").unwrap();
        }
        (start_in(dir.clone()).unwrap(), dir)
    }

    #[test]
    fn profile_carries_signed_skin_and_cape() {
        let (url, dir) = serve("signed", true);
        let get = |u: &str| ureq::get(u).call().unwrap();
        let meta: serde_json::Value = get(&url).into_json().unwrap();
        let dashed = "135ecd47-3cbd-5be8-9eee-91574bab80ef";
        let profile: serde_json::Value = get(&format!(
            "{url}/sessionserver/session/minecraft/profile/{dashed}?unsigned=false"
        ))
        .into_json()
        .unwrap();

        let prop = &profile["properties"][0];
        let value = prop["value"].as_str().unwrap();
        let key = rsa::pkcs1v15::VerifyingKey::<Sha1>::new(
            rsa::RsaPublicKey::from_public_key_pem(meta["signaturePublickey"].as_str().unwrap())
                .unwrap(),
        );
        let sig = BASE64.decode(prop["signature"].as_str().unwrap()).unwrap();
        key.verify(value.as_bytes(), &sig.as_slice().try_into().unwrap()).unwrap();

        let t: serde_json::Value =
            serde_json::from_slice(&BASE64.decode(value).unwrap()).unwrap();
        assert_eq!(t["textures"]["SKIN"]["metadata"]["model"], "slim");
        let cape = get(t["textures"]["CAPE"]["url"].as_str().unwrap()).into_string().unwrap();
        assert_eq!(cape, "cape-bytes");

        // Unknown players and paths outside the cache get nothing.
        let other = format!("{url}/sessionserver/session/minecraft/profile/{}", "0".repeat(32));
        assert_eq!(get(&other).status(), 204);
        assert!(ureq::get(&format!("{url}/textures/..%2f..%2fx/skin/1")).call().is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn no_cape_means_no_cape_texture() {
        let (url, dir) = serve("nocape", false);
        let p: serde_json::Value =
            ureq::get(&format!("{url}/sessionserver/session/minecraft/profile/{ID}"))
                .call()
                .unwrap()
                .into_json()
                .unwrap();
        let raw = BASE64.decode(p["properties"][0]["value"].as_str().unwrap()).unwrap();
        let t: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert!(t["textures"].get("CAPE").is_none());
        let _ = fs::remove_dir_all(dir);
    }
}
