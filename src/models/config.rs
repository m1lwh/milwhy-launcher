use crate::models::account::{Account, AccountType};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Ru,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeKind {
    EmeraldVoid,
    #[default]
    ObsidianDark,
    CyberViolet,
    SunsetAmber,
    IceSapphire,
    LightFrost,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 6] = [
        ThemeKind::ObsidianDark,
        ThemeKind::EmeraldVoid,
        ThemeKind::CyberViolet,
        ThemeKind::SunsetAmber,
        ThemeKind::IceSapphire,
        ThemeKind::LightFrost,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (ThemeKind::EmeraldVoid, Language::Ru) => "Изумрудная",
            (ThemeKind::EmeraldVoid, Language::En) => "Emerald",
            (ThemeKind::ObsidianDark, Language::Ru) => "OLED Чёрная",
            (ThemeKind::ObsidianDark, Language::En) => "OLED Black",
            (ThemeKind::CyberViolet, Language::Ru) => "Фиолетовая",
            (ThemeKind::CyberViolet, Language::En) => "Violet",
            (ThemeKind::SunsetAmber, Language::Ru) => "Весенняя",
            (ThemeKind::SunsetAmber, Language::En) => "Spring",
            (ThemeKind::IceSapphire, Language::Ru) => "Голубая",
            (ThemeKind::IceSapphire, Language::En) => "Blue",
            (ThemeKind::LightFrost, Language::Ru) => "Белая",
            (ThemeKind::LightFrost, Language::En) => "White",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OnLaunchAction {
    #[default]
    Keep,
    Minimize,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SeparateDirMode {
    None,
    #[default]
    Version,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GpuMode {
    #[default]
    Auto,
    Integrated,
    Discrete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JvmPreset {
    Off,
    #[default]
    DefaultG1,
    Aikar,
    GenerationalZgc,
    Custom,
}

pub const MAX_THEME_COLORS: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomTheme {
    pub enabled: bool,
    pub accent: [u8; 3],
    pub use_gradient: bool,
    pub colors: Vec<[u8; 3]>,
    pub animate: bool,
    pub speed: f32,
    pub use_custom_bg: bool,
    pub bg: [u8; 3],
    pub corner_radius: u8,
}

impl Default for CustomTheme {
    fn default() -> Self {
        Self {
            enabled: false,
            accent: [18, 236, 132],
            use_gradient: true,
            colors: vec![
                [18, 236, 132],
                [122, 66, 245],
                [64, 196, 255],
                [255, 96, 178],
            ],
            animate: true,
            speed: 1.0,
            use_custom_bg: false,
            bg: [7, 9, 14],
            corner_radius: 12,
        }
    }
}

impl CustomTheme {
    pub fn active_colors(&self) -> Vec<[u8; 3]> {
        let mut out: Vec<[u8; 3]> = self
            .colors
            .iter()
            .copied()
            .take(MAX_THEME_COLORS)
            .collect();
        if out.is_empty() {
            out.push(self.accent);
        }
        out
    }

    pub fn safe_speed(&self) -> f32 {
        if self.speed.is_finite() {
            self.speed.clamp(0.15, 3.0)
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionFilters {
    pub release: bool,
    pub snapshot: bool,
    pub modified: bool,
    pub old_beta: bool,
    pub old_alpha: bool,
    pub only_installed: bool,
}

impl Default for VersionFilters {
    fn default() -> Self {
        Self {
            release: true,
            snapshot: false,
            modified: true,
            old_beta: false,
            old_alpha: false,
            only_installed: false,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherConfig {
    pub language: Language,
    pub theme: ThemeKind,
    pub game_dir: String,
    pub separate_dir: SeparateDirMode,
    pub selected_version: Option<String>,
    pub java_mode: String,
    pub memory_mb: u32,
    pub auto_memory: bool,
    pub max_xms: bool,
    pub jvm_preset: JvmPreset,
    pub custom_jvm_args: String,
    pub custom_game_args: String,
    pub window_width: u32,
    pub window_height: u32,
    pub fullscreen: bool,
    pub gpu_mode: GpuMode,
    pub use_gamemode: bool,
    pub on_launch: OnLaunchAction,
    pub open_console_on_crash: bool,
    pub use_authlib_injector: bool,
    pub ely_auth_url: String,
    pub ely_oauth_client_id: String,
    pub ely_oauth_client_secret: String,
    pub ely_oauth_port: u16,
    pub ms_client_id: String,
    pub discord_rpc_enabled: bool,
    #[serde(default = "default_true")]
    pub milwhy_share_server: bool,
    pub verify_hashes: bool,
    pub concurrent_downloads: usize,
    pub delete_patchy: bool,
    pub filters: VersionFilters,
    pub compact_sidebar: bool,
    pub animated_banner: bool,
    pub custom_theme: CustomTheme,
    pub first_run_done: bool,
    pub suppress_perf_warning: bool,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        let default_mc = directories::BaseDirs::new()
            .map(|d| d.home_dir().join(".minecraft"))
            .unwrap_or_else(|| PathBuf::from(".minecraft"));

        Self {
            language: Language::Ru,
            theme: ThemeKind::ObsidianDark,
            game_dir: default_mc.to_string_lossy().to_string(),
            separate_dir: SeparateDirMode::Version,
            selected_version: None,
            java_mode: "auto".to_string(),
            memory_mb: 2048,
            auto_memory: false,
            max_xms: false,
            jvm_preset: JvmPreset::DefaultG1,
            custom_jvm_args: String::new(),
            custom_game_args: String::new(),
            window_width: 925,
            window_height: 530,
            fullscreen: false,
            gpu_mode: GpuMode::Auto,
            use_gamemode: cfg!(target_os = "linux"),
            on_launch: OnLaunchAction::Keep,
            open_console_on_crash: true,
            use_authlib_injector: true,
            ely_auth_url: "ely.by".to_string(),
            ely_oauth_client_id: "milwhy-launcher".to_string(),
            ely_oauth_client_secret: String::new(),
            ely_oauth_port: 24815,
            ms_client_id: String::new(),
            discord_rpc_enabled: true,
            milwhy_share_server: true,
            verify_hashes: true,
            concurrent_downloads: 8,
            delete_patchy: true,
            filters: VersionFilters::default(),
            compact_sidebar: false,
            animated_banner: true,
            custom_theme: CustomTheme::default(),
            first_run_done: false,
            suppress_perf_warning: false,
        }
    }
}

impl LauncherConfig {
    pub fn game_dir_path(&self) -> PathBuf {
        PathBuf::from(&self.game_dir)
    }

    pub fn instance_dir(&self, version_id: &str) -> PathBuf {
        let root = self.game_dir_path();
        match self.separate_dir {
            SeparateDirMode::None => root,
            SeparateDirMode::Version => root.join("home").join(version_id),
        }
    }

    /// Milwhy accounts get their skin and cape through the launcher's local skin server.
    pub fn uses_milwhy_skins(&self, account: &Account) -> bool {
        account.account_type == AccountType::Milwhy
            && !account.use_ely_skin
            && self.use_authlib_injector
    }

    pub fn recommended_memory_mb(&self, total_ram_mb: u32) -> u32 {
        if total_ram_mb <= 4096 {
            2048
        } else if total_ram_mb <= 8192 {
            (total_ram_mb / 2).clamp(2048, 4096)
        } else if total_ram_mb <= 16384 {
            4096
        } else {
            6144
        }
    }

    pub fn effective_memory_mb(&self, total_ram_mb: u32) -> u32 {
        if self.auto_memory {
            self.recommended_memory_mb(total_ram_mb)
        } else {
            self.memory_mb.clamp(512, total_ram_mb.max(1024))
        }
    }
}
