use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Offline,
    ElyBy,
    Microsoft,
    Milwhy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub account_type: AccountType,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub client_token: Option<String>,
    #[serde(default)]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub use_ely_skin: bool,
    #[serde(default)]
    pub custom_avatar_path: Option<String>,
}

impl Account {
    pub fn new_offline(username: String, use_ely_skin: bool) -> Self {
        let uuid = offline_uuid(&username);
        Self {
            id: format!("offline:{}", username.to_lowercase()),
            username: username.clone(),
            uuid,
            account_type: AccountType::Offline,
            access_token: None,
            client_token: None,
            skin_url: if use_ely_skin {
                Some(format!("http://skinsystem.ely.by/skins/{}.png", username))
            } else {
                None
            },
            avatar_url: None,
            added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            email: None,
            use_ely_skin,
            custom_avatar_path: None,
        }
    }

    pub fn new_ely(
        username: String,
        uuid: String,
        access_token: String,
        client_token: String,
        email: Option<String>,
    ) -> Self {
        Self {
            id: format!("ely:{}", uuid),
            skin_url: Some(format!("http://skinsystem.ely.by/skins/{}.png", username)),
            avatar_url: None,
            username,
            uuid,
            account_type: AccountType::ElyBy,
            access_token: Some(access_token),
            client_token: Some(client_token),
            added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            email,
            use_ely_skin: true,
            custom_avatar_path: None,
        }
    }

    pub fn new_milwhy(
        username: String,
        uuid: String,
        skin_url: Option<String>,
        avatar_url: Option<String>,
    ) -> Self {
        Self {
            id: format!("milwhy:{}", uuid),
            username,
            uuid,
            account_type: AccountType::Milwhy,
            access_token: None,
            client_token: None,
            skin_url,
            avatar_url,
            added_at: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            email: None,
            use_ely_skin: false,
            custom_avatar_path: None,
        }
    }

    pub fn display_token(&self) -> String {
        self.access_token
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "0".to_string())
    }

    pub fn mojang_user_type(&self) -> &'static str {
        match self.account_type {
            AccountType::Offline => "legacy",
            AccountType::ElyBy => "mojang",
            AccountType::Microsoft => "msa",
            AccountType::Milwhy => "legacy",
        }
    }
}

pub fn offline_uuid(username: &str) -> String {
    let mut bytes = [0u8; 16];
    let digest = md5_offline_bytes(format!("OfflinePlayer:{}", username).as_bytes());
    bytes.copy_from_slice(&digest);
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes).simple().to_string()
}

fn md5_offline_bytes(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let bit_len = (msg.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0): (u32, u32, u32, u32) =
        (0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476);

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes(chunk[i * 4..i * 4 + 4].try_into().unwrap());
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AccountsStore {
    pub accounts: Vec<Account>,
    pub selected_id: Option<String>,
}

impl AccountsStore {
    pub fn selected(&self) -> Option<&Account> {
        if let Some(id) = &self.selected_id {
            if let Some(a) = self.accounts.iter().find(|a| &a.id == id) {
                return Some(a);
            }
        }
        self.accounts.first()
    }
}
