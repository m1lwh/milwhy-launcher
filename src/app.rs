use crate::core::backups::{self, BackupInfo};
use crate::core::builds::{self, BuildImportResult, SharePayload};
use crate::core::curseforge;
use crate::core::discord_rpc::{
    unix_now_secs, DiscordRpcHandle, PresenceSnapshot, DISCORD_APP_ID, DISCORD_INVITE_URL, SITE_URL,
};
use crate::core::downloader::{ensure_version_files, DownloadProgress};
use crate::core::ely::{
    authenticate_ely, authenticate_ely_browser, ensure_authlib_injector, fetch_skin_head_rgba,
    fetch_skin_head_rgba_with_fallback, refresh_ely_token,
};
use crate::core::java::{
    detect_java_installs, download_and_install_java, gamemode_available, pick_best_java,
    pick_java_file, JavaInstall,
};
use crate::core::launcher::{build_launch_command, spawn_game, ProcessEvent};
use crate::core::loaders::{
    create_profile_alias, fetch_fabric_games, fetch_forge_catalog, fetch_neoforge_catalog,
    fetch_optifine_catalog, fetch_quilt_games, fetch_quilt_loaders_for_game,
    find_forge_version_for_mc, find_neoforge_version_for_mc, install_forge_via_installer,
    install_neoforge_via_installer, install_optifine_via_bmcl, install_quilt_profile,
    LoaderCatalogEntry,
};
use crate::core::microsoft::{authenticate_microsoft_browser, DeviceCodeInfo};
use crate::core::migration::{self, MigrationImportSummary, MigrationInstance};
use crate::core::milwhy_api::{
    self, AchievementsResponse, ApiUser, FriendsResponse, IncomingBuild, QuickConnectTarget,
    ServerInvitesResponse, SyncState,
};
use crate::core::mod_health::{
    self, ApplyUpdatesResult, AuditReport, BuildVersionMigrateReport, CrashAnalysis,
    UpdateCheckReport,
};
use crate::core::modrinth::{
    fetch_project_icon_rgba, install_latest_compatible, search_projects, ModrinthProject,
};
use crate::core::mods::{
    load_installed_projects, scan_crash_reports, scan_mods, CrashReportItem, InstalledProjects,
    ModItem,
};
use crate::core::mojang::{
    create_vanilla_custom_profile, fetch_fabric_loaders_for_game, fetch_manifest,
    install_fabric_profile_named, load_local_manifest_cache, merge_versions, resolve_version_json,
    scan_installed_versions,
};
use crate::core::perf_check::{analyze_launch_config, PerfReport};
use crate::core::perf_monitor::{
    self, AiChatMessage, AiChatThread, MonitorAccess, MonitorReport, MonitorSample,
};
use crate::core::servers::{self, ServerStatus};
use crate::core::skin_server;
use crate::core::storage::{
    import_build_icon, import_custom_avatar, launcher_rss_mb, load_accounts, load_avatar_rgba,
    load_config, load_profiles, open_path_in_os, pick_archive_file, pick_image_file,
    pick_texture_file, save_accounts, save_config, save_profiles, total_system_ram_mb,
};
use crate::i18n::tr;
use crate::mascot::MascotController;
use crate::models::account::{Account, AccountType, AccountsStore};
use crate::models::config::{JvmPreset, LauncherConfig, OnLaunchAction};
use crate::models::profile::{
    infer_mc_from_id, loader_to_slug, BuildFolder, BuildHistoryEntry, ProfileOverrides,
    ProfilesStore,
};
use crate::models::version::{ModLoader, VersionManifest, VersionSummary};
use crate::snow::SnowController;
use crate::theme::{
    action_button, apply_visuals, blend, bold_font, draw_badge, draw_corner_pixels, ease_out,
    recolor_for_theme, styled_input, Palette,
};
use crate::ui;
use crate::ui::icons::{self, Icon};
use crate::ui::skin_preview::{self, PreviewFrame, PreviewRemote, SkinPreview, TextureKind};
use egui::{ColorImage, Pos2, TextureHandle, TextureOptions, Vec2};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Builds,
    Versions,
    Friends,
    Feed,
    Accounts,
    Mods,
    Console,
    Settings,
    AiChat,
    Dev,
}

impl Page {
    pub fn slug(self) -> &'static str {
        match self {
            Page::Home => "home",
            Page::Builds => "builds",
            Page::Versions => "versions",
            Page::Friends => "friends",
            Page::Feed => "feed",
            Page::Accounts => "accounts",
            Page::Mods => "mods",
            Page::Console => "console",
            Page::Settings => "settings",
            Page::AiChat => "ai_chat",
            Page::Dev => "dev",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "builds" => Page::Builds,
            "versions" => Page::Versions,
            "friends" => Page::Friends,
            "feed" => Page::Feed,
            "accounts" => Page::Accounts,
            "console" => Page::Console,
            "settings" => Page::Settings,
            "ai_chat" => Page::AiChat,
            _ => Page::Home,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionTab {
    Vanilla,
    Fabric,
    Forge,
    NeoForge,
    Quilt,
    OptiFine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModsTab {
    Installed,
    Modrinth,
    CurseForge,
    Files,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedTab {
    Builds,
    Activity,
    Messages,
    Themes,
    Profiles,
}

#[derive(Debug, Clone, Default)]
pub struct ThemePublishDraft {
    pub open: bool,
    pub name: String,
    pub description: String,
    pub busy: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ShowcasePublishDraft {
    pub open: bool,
    pub source_build_id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub avatar_path: Option<PathBuf>,
    pub banner_path: Option<PathBuf>,
    pub gallery_paths: Vec<PathBuf>,
    pub missing_mods: Vec<String>,
    pub error: Option<String>,
    pub busy: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ShowcaseEditDraft {
    pub open: bool,
    pub code: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub busy: bool,
}

#[derive(Debug, Clone)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created_at: Instant,
}

#[derive(Debug, Clone)]
pub struct FolderDraft {
    pub id: String,
    pub name: String,
    pub icon_path: Option<String>,
    pub builds: Vec<String>,
    pub pick_busy: bool,
}

pub enum BgEvent {
    ManifestLoaded(Result<VersionManifest, String>),
    LoaderCatalogLoaded(ModLoader, Result<Vec<LoaderCatalogEntry>, String>),
    ElyLogin(Result<Account, String>),
    ElyRefresh(Result<Account, String>),
    MsDeviceCode(DeviceCodeInfo),
    MsLoginDone(Result<Account, String>),
    MilwhyAuthDone(Result<(Account, String, String, ApiUser), String>),
    MilwhySessionRestored(Result<(Account, String, String, ApiUser), milwhy_api::RefreshError>),
    MilwhyLoggedOut,
    MilwhyPreviewLoaded(PreviewRemote),
    MilwhyTexturePicked(TextureKind, String, Result<Vec<u8>, String>),
    MilwhyTextureUploaded(TextureKind, Result<ApiUser, String>),
    MilwhyFriendsLoaded(Result<FriendsResponse, String>),
    MilwhyFriendActionDone(Result<String, String>),
    JavaDownloaded(u32, Result<std::path::PathBuf, String>),
    JavaPathPicked(Option<std::path::PathBuf>),
    SkinLoaded(String, usize, usize, Vec<u8>),
    RemoteAvatarLoaded(String, usize, usize, Vec<u8>),
    RemoteCoverLoaded(String, usize, usize, Vec<u8>),
    AvatarImported(
        String,
        String,
        Result<(String, usize, usize, Vec<u8>), String>,
    ),
    BuildIconImported(String, Result<(String, usize, usize, Vec<u8>), String>),
    FolderIconPicked(String, Result<(String, usize, usize, Vec<u8>), String>),
    LoaderVersionsLoaded(ModLoader, String, Result<Vec<String>, String>),
    ProfileCreated(Result<(String, String, ModLoader), String>),
    ModrinthResults(ModsTab, Result<Vec<ModrinthProject>, String>),
    ModrinthIcon(String, usize, usize, Vec<u8>),
    ModrinthInstalled(Result<String, String>),
    Progress(DownloadProgress),
    LaunchReady(Result<(crate::core::launcher::LaunchCommand, String), String>),
    InstallDone(Result<String, String>),
    Log(String),
    OpProgress(String),
    BackupDone(Result<String, String>),
    BuildImportDone(Result<BuildImportResult, String>),
    BuildExportDone(Result<PathBuf, String>),
    ShareDone(Result<String, String>),
    BuildShareSent(Result<String, String>),
    ShareApplied(Result<String, String>),
    IncomingBuildsLoaded(Result<Vec<IncomingBuild>, String>),
    BuildShareAcceptDone(Result<String, String>),
    BuildShareDeclineDone(Result<String, String>),
    HistoryLoaded(Result<Vec<BuildHistoryEntry>, String>),
    SnapshotDone(Result<String, String>),
    RollbackDone(Result<String, String>),
    MigrationScanned(Result<Vec<MigrationInstance>, String>),
    MigrationDone(Result<MigrationImportSummary, String>),
    ModAuditDone(Result<AuditReport, String>),
    ModUpdatesChecked(Result<UpdateCheckReport, String>),
    ModUpdatesApplied(Result<ApplyUpdatesResult, String>),
    BuildVersionMigrated(Result<BuildVersionMigrateReport, String>),
    MonitorAiDone(Result<milwhy_api::MonitorAiResponse, String>),
    AiChatReplied(String, Result<milwhy_api::AiChatReply, String>),
    ModDepsDone(Result<(usize, Vec<String>), String>),
    CrashAnalyzed(CrashAnalysis),
    SafeModeDone(Result<String, String>),
    ServerStatuses(Vec<ServerStatus>),
    InvitesLoaded(Result<ServerInvitesResponse, String>),
    InviteActionDone(Result<String, String>),
    AchievementsLoaded(Result<AchievementsResponse, String>),
    FeedProfileLoaded(
        String,
        Result<(milwhy_api::PublicProfile, Option<AchievementsResponse>), String>,
    ),
    ShowcaseListLoaded(Result<Vec<milwhy_api::ShowcaseBuild>, String>),
    ShowcaseQuotaLoaded(Result<milwhy_api::ShowcaseQuota, String>),
    ShowcaseDetailLoaded(Result<milwhy_api::ShowcaseBuild, String>),
    ShowcasePublished(Result<milwhy_api::ShowcaseBuild, (Vec<String>, String)>),
    ShowcaseUpdated(Result<milwhy_api::ShowcaseBuild, String>),
    ShowcaseDeleted(String, Result<(), String>),
    ShowcaseLikeToggled(String, Result<milwhy_api::LikeToggleResp, String>),
    ShowcaseCommentsUpdated(String, Result<Vec<milwhy_api::ShowcaseComment>, String>),
    ShowcaseFollowToggled(String, Result<milwhy_api::FollowToggleResp, String>),
    ShowcaseImageLoaded(String, usize, usize, Vec<u8>),
    CoopRoomsLoaded(Result<milwhy_api::CoopRoomsResponse, String>),
    CoopRoomCreated(Result<milwhy_api::CoopCreateResp, String>),
    CoopRoomUpdated(Result<milwhy_api::CoopRoom, String>),
    CoopRoomClosed(String, Result<milwhy_api::CoopQuota, String>),
    CoopJoinResolved(Result<milwhy_api::CoopJoinTarget, String>),
    E4mcInstalled(Result<String, String>),
    ActivityFeedLoaded(Result<milwhy_api::ActivityFeedResp, String>),
    DmConvsLoaded(Result<milwhy_api::DmConversationsResp, String>),
    DmThreadLoaded(String, Result<milwhy_api::DmThreadResp, String>),
    DmDeleted(String, Result<(), String>),
    LobbiesLoaded(Result<Vec<milwhy_api::GameLobby>, String>),
    LobbyUpdated(Result<milwhy_api::GameLobby, String>),
    LobbyRemoved(i64, Result<(), String>),
    ThemesLoaded(Result<Vec<milwhy_api::CommunityTheme>, String>),
    ThemeQuotaLoaded(Result<milwhy_api::ThemeQuota, String>),
    ThemeDetailLoaded(Result<milwhy_api::CommunityTheme, String>),
    ThemePublished(Result<milwhy_api::CommunityTheme, String>),
    ThemeDeleted(i64, Result<(), String>),
    ThemeInstalled(Result<milwhy_api::ThemeInstallResp, String>),
    ThemeRated(i64, Result<milwhy_api::ThemeRateResp, String>),
    ThemeCommentsUpdated(i64, Result<Vec<milwhy_api::ThemeComment>, String>),
    PlaytimeSynced(Result<AchievementsResponse, String>),
    SyncPulled(Result<SyncState, String>),
    SyncPushed(Result<SyncState, String>),
}

pub struct MilwhyApp {
    pub page: Page,
    pub cfg: LauncherConfig,
    pub accounts: AccountsStore,
    pub profiles: ProfilesStore,
    pub manifest: Option<VersionManifest>,
    pub versions: Vec<VersionSummary>,
    pub java_installs: Vec<JavaInstall>,
    pub gamemode_ok: bool,
    pub total_ram_mb: u32,
    pub launcher_rss_mb: f32,
    last_rss_poll: Instant,
    rss_after_cleanup: Option<f32>,
    last_cleanup: Instant,

    pub version_tab: VersionTab,
    pub loader_only_stable: bool,
    pub fabric_catalog: Vec<LoaderCatalogEntry>,
    pub quilt_catalog: Vec<LoaderCatalogEntry>,
    pub forge_catalog: Vec<LoaderCatalogEntry>,
    pub neoforge_catalog: Vec<LoaderCatalogEntry>,
    pub optifine_catalog: Vec<LoaderCatalogEntry>,
    pub catalog_loading: Option<ModLoader>,
    pub catalog_error: Option<String>,
    pub installing_loader_busy: bool,

    pub version_search: String,
    pub version_picker_search: String,
    pub offline_nick_input: String,
    pub offline_use_ely_skin: bool,
    pub ely_login_input: String,
    pub ely_password_input: String,
    pub ely_totp_input: String,
    pub ely_busy: bool,
    pub ely_show_password_form: bool,
    pub ely_show_oauth_setup: bool,
    pub ms_busy: bool,
    pub ms_device_code: Option<DeviceCodeInfo>,
    pub ms_show_setup: bool,
    pub milwhy_username_input: String,
    pub milwhy_password_input: String,
    pub milwhy_register_mode: bool,
    pub milwhy_busy: bool,
    pub milwhy_access_token: Option<String>,
    pub milwhy_user: Option<ApiUser>,
    pub preview: SkinPreview,
    pub milwhy_friends: FriendsResponse,
    pub milwhy_friend_input: String,
    pub milwhy_friends_busy: bool,
    pub milwhy_session_restoring: bool,
    milwhy_restore_failed_at: Option<Instant>,
    pub milwhy_friends_last_poll: Option<Instant>,
    pub milwhy_presence_last_push: Option<Instant>,
    pub active_server: Option<(String, u16)>,
    pub pending_quick_connect: Option<QuickConnectTarget>,
    pub ipc_port: u16,
    pub ipc_token: String,
    pub java_dl_busy: Option<u32>,
    pub custom_java_input: String,
    pub confirm_delete_build: Option<String>,
    pub perf_warning: Option<PerfReport>,
    pub perf_dont_show_again: bool,

    pub fabric_modal_open: bool,
    pub fabric_modal_loader: ModLoader,
    pub fabric_game_version: String,
    pub fabric_loaders: Vec<String>,
    pub fabric_selected_loader: String,
    pub fabric_custom_name: String,
    pub fabric_busy: bool,
    pub fabric_error: Option<String>,

    pub create_modal_open: bool,
    pub create_name: String,
    pub create_mc_version: String,
    pub create_loader: ModLoader,
    pub create_show_all_vanilla: bool,
    pub create_memory_override: bool,
    pub create_memory_mb: u32,
    pub create_busy: bool,

    pub edit_modal_open: bool,
    pub edit_draft: Option<ProfileOverrides>,
    pub edit_use_mem: bool,
    pub edit_mem_mb: u32,
    pub edit_use_res: bool,
    pub edit_width: u32,
    pub edit_height: u32,
    pub edit_java_path: String,
    pub edit_jvm_args: String,
    pub edit_game_args: String,
    pub edit_game_dir: String,
    pub edit_mc_version: String,
    pub migrate_busy: bool,
    pub migrate_report: Option<BuildVersionMigrateReport>,
    pub skin_panel_open: bool,
    pub monitor_pending_launch: bool,
    pub monitor_session_active: bool,
    pub monitor_session_started_at: Option<Instant>,
    pub monitor_last_sample: Option<Instant>,
    pub monitor_prev_ticks: Option<(u64, u64)>,
    pub monitor_samples: Vec<MonitorSample>,
    pub monitor_last_fps: Option<f32>,
    pub monitor_lag_warnings: usize,
    pub monitor_logs: Vec<String>,
    pub monitor_report: Option<MonitorReport>,
    pub ai_chats: Vec<AiChatThread>,
    pub ai_active_chat_id: Option<String>,
    pub ai_chat_input: String,
    pub ai_chat_busy: bool,

    pub mods_tab: ModsTab,
    pub mods_list: Vec<ModItem>,
    pub installed_projects: InstalledProjects,
    pub crash_reports: Vec<CrashReportItem>,
    pub mod_search: String,
    pub last_scanned_instance: String,
    pub mr_source: ModsTab,
    pub mr_query: String,
    pub mr_project_type: String,
    pub mr_filter_by_profile: bool,
    pub mr_results: Vec<ModrinthProject>,
    pub mr_busy: bool,
    pub mr_error: Option<String>,
    pub mr_installing_id: Option<String>,
    pub mr_icons: HashMap<String, TextureHandle>,
    mr_requested_icons: HashMap<String, bool>,

    pub viewer_subdir: String,
    pub viewer_preview_name: String,
    pub viewer_preview_text: String,
    pub viewer_preview_tex: Option<TextureHandle>,
    pub screenshot_thumbs: HashMap<String, TextureHandle>,

    pub logs: VecDeque<String>,
    pub log_search: String,
    pub log_only_errors: bool,
    pub log_auto_scroll: bool,
    pub last_command_line: String,
    pub running_child: Option<Child>,
    pub running_version: Option<String>,
    pub game_started_once: bool,
    pub session_start: Option<Instant>,
    pub discord_rpc: DiscordRpcHandle,
    discord_launcher_start_ts: u64,
    discord_game_start_ts: u64,
    last_discord_poll: Instant,
    pub task_busy: bool,
    pub task_label: String,
    pub download_progress: Option<DownloadProgress>,
    pub cancel_flag: Arc<AtomicBool>,

    pub syncing_manifest: bool,
    pub online_status: Option<bool>,

    pub skin_textures: HashMap<String, TextureHandle>,
    pub custom_avatar_textures: HashMap<String, TextureHandle>,
    pub build_icon_textures: HashMap<String, TextureHandle>,
    pub folder_icon_textures: HashMap<String, TextureHandle>,
    pub folder_modal: Option<FolderDraft>,
    pub theme_panel_open: bool,
    pub mascot: MascotController,
    pub snow: SnowController,
    requested_skins: HashMap<String, bool>,

    logo_raw: (usize, usize, Vec<u8>),
    creeper_raw: (usize, usize, Vec<u8>),
    pub logo_tex: Option<TextureHandle>,
    pub creeper_tex: Option<TextureHandle>,
    pub kitten_tex: Option<TextureHandle>,

    pub tx: Sender<BgEvent>,
    rx: Receiver<BgEvent>,

    pub toast: Option<Toast>,
    pub last_theme_sig: String,
    pub last_sync_sig: String,

    pub backups_list: Vec<BackupInfo>,
    pub backup_busy: bool,
    pub backup_worlds: Vec<String>,
    pub backup_target_for: String,
    pub build_import_busy: bool,
    pub share_modal_open: bool,
    pub share_code_input: String,
    pub share_busy: bool,
    pub share_result: Option<String>,
    pub incoming_builds: Vec<IncomingBuild>,
    pub incoming_builds_busy: bool,
    pub incoming_builds_last_refresh: Option<Instant>,
    pub history_modal_open: bool,
    pub history_list: Vec<BuildHistoryEntry>,
    pub history_busy: bool,
    pub migration_modal_open: bool,
    pub migration_list: Vec<MigrationInstance>,
    pub migration_busy: bool,
    pub migration_report: Option<MigrationImportSummary>,
    pub mod_audit: Option<AuditReport>,
    pub mod_update_check: Option<UpdateCheckReport>,
    pub mods_tool_busy: bool,
    pub mod_crash: Option<CrashAnalysis>,
    pub safe_mode_active: bool,
    pub server_statuses: Vec<ServerStatus>,
    pub server_ping_busy: bool,
    pub fav_name: String,
    pub fav_host: String,
    pub fav_port: String,
    pub fav_mc: String,
    pub invite_friend_id: Option<i64>,
    pub server_invites: ServerInvitesResponse,
    pub invites_busy: bool,
    pub achievements: Option<AchievementsResponse>,
    pub achievements_busy: bool,
    pub feed_target: String,
    pub feed_search_input: String,
    pub feed_profile: Option<milwhy_api::PublicProfile>,
    pub feed_achievements: Option<AchievementsResponse>,
    pub feed_busy: bool,
    pub feed_error: Option<String>,
    pub cover_textures: HashMap<String, TextureHandle>,
    requested_remote_media: HashMap<String, bool>,
    pub feed_tab: FeedTab,
    pub showcase_sort: String,
    pub showcase_search: String,
    pub showcase_list: Vec<milwhy_api::ShowcaseBuild>,
    pub showcase_busy: bool,
    pub showcase_error: Option<String>,
    pub showcase_quota: Option<milwhy_api::ShowcaseQuota>,
    pub showcase_detail: Option<milwhy_api::ShowcaseBuild>,
    pub showcase_detail_busy: bool,
    pub showcase_comment_input: String,
    pub showcase_comment_busy: bool,
    pub showcase_comment_error: Option<String>,
    pub showcase_publish: ShowcasePublishDraft,
    pub showcase_edit: ShowcaseEditDraft,
    pub showcase_textures: HashMap<String, TextureHandle>,
    pub showcase_install_code: String,
    pub showcase_confirm_delete: Option<String>,
    pub coop_quota: Option<milwhy_api::CoopQuota>,
    pub coop_my_rooms: Vec<milwhy_api::CoopRoom>,
    pub coop_friend_rooms: Vec<milwhy_api::CoopRoom>,
    pub coop_busy: bool,
    pub coop_install_busy: bool,
    pub coop_build_id: String,
    pub coop_friends_only: bool,
    pub coop_join_code: String,
    pub coop_addr_inputs: HashMap<String, String>,
    pub coop_last_poll: Option<Instant>,
    pub notif_friends_seeded: bool,
    pub notif_invites_seeded: bool,
    pub notif_coop_seeded: bool,
    pub seen_friends_in_game: std::collections::HashSet<String>,
    pub seen_invite_ids: std::collections::HashSet<i64>,
    pub seen_coop_codes: std::collections::HashSet<String>,
    pub activity_items: Vec<milwhy_api::ActivityItem>,
    pub activity_friends_count: usize,
    pub activity_filter: String,
    pub activity_busy: bool,
    pub activity_error: Option<String>,
    pub activity_loaded_once: bool,
    pub dm_conversations: Vec<milwhy_api::DmConversation>,
    pub dm_unread_total: usize,
    pub dm_active_peer: String,
    pub dm_messages: Vec<milwhy_api::DmMessage>,
    pub dm_input: String,
    pub dm_busy: bool,
    pub dm_send_busy: bool,
    pub dm_last_poll: Option<Instant>,
    pub lobbies: Vec<milwhy_api::GameLobby>,
    pub lobbies_busy: bool,
    pub lobbies_last_poll: Option<Instant>,
    pub lobby_new_name: String,
    pub lobby_invite_inputs: HashMap<i64, String>,
    pub lobby_srv_name_inputs: HashMap<i64, String>,
    pub lobby_srv_host_inputs: HashMap<i64, String>,
    pub themes_list: Vec<milwhy_api::CommunityTheme>,
    pub themes_sort: String,
    pub themes_search: String,
    pub themes_busy: bool,
    pub themes_error: Option<String>,
    pub themes_quota: Option<milwhy_api::ThemeQuota>,
    pub theme_detail: Option<milwhy_api::CommunityTheme>,
    pub theme_comment_input: String,
    pub theme_comment_busy: bool,
    pub theme_comment_error: Option<String>,
    pub theme_publish: ThemePublishDraft,
    pub tray: Option<crate::core::tray::TrayHandle>,
    pub sync_busy: bool,
    pub sync_status: Option<String>,
    pub opt_status: Option<String>,
    pub perf_test_report: Option<PerfReport>,
    pub recovery_offer: bool,
}

fn theme_signature(cfg: &LauncherConfig) -> String {
    let ct = &cfg.custom_theme;
    let cols: Vec<String> = ct
        .colors
        .iter()
        .take(crate::models::config::MAX_THEME_COLORS)
        .map(|c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
        .collect();
    format!(
        "{:?}|{}|{:02x}{:02x}{:02x}|{}|{}|{}|{:.3}|{}|{:02x}{:02x}{:02x}|{}",
        cfg.theme,
        ct.enabled as u8,
        ct.accent[0],
        ct.accent[1],
        ct.accent[2],
        ct.use_gradient as u8,
        cols.join(","),
        ct.animate as u8,
        ct.safe_speed(),
        ct.use_custom_bg as u8,
        ct.bg[0],
        ct.bg[1],
        ct.bg[2],
        ct.corner_radius
    )
}

fn decode_embedded_png(bytes: &[u8]) -> (usize, usize, Vec<u8>) {
    if let Ok(img) = image::load_from_memory(bytes) {
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        (w as usize, h as usize, rgba.into_raw())
    } else {
        (1, 1, vec![0, 0, 0, 0])
    }
}

impl MilwhyApp {
    /// The hidden DEV section is available only for the launcher owner's
    /// Milwhy account (`m1lwh`), never for Ely.by / offline / other accounts.
    pub fn is_dev_owner(&self) -> bool {
        if self.milwhy_access_token.is_none() {
            return false;
        }
        self.milwhy_user
            .as_ref()
            .map(|u| u.is_owner)
            .unwrap_or(false)
    }

    pub fn monitor_access_state(&self) -> MonitorAccess {
        if self.milwhy_access_token.is_some() {
            if let Some(ref u) = self.milwhy_user {
                if u.is_owner {
                    return MonitorAccess::Owner;
                }
                if u.has_plus {
                    return MonitorAccess::Plus;
                }
                if !u.monitor_trial_used {
                    return MonitorAccess::TrialAvailable;
                }
            }
        }
        MonitorAccess::Locked
    }

    pub fn has_ai_chat_access(&self) -> bool {
        matches!(
            self.monitor_access_state(),
            MonitorAccess::Owner | MonitorAccess::Plus
        )
    }

    pub fn delete_ai_chat(&mut self, id: &str) {
        self.ai_chats.retain(|c| c.id != id);
        if self.ai_active_chat_id.as_deref() == Some(id) {
            self.ai_active_chat_id = self.ai_chats.first().map(|c| c.id.clone());
        }
        perf_monitor::save_ai_chats(&self.ai_chats);
    }

    pub fn send_ai_chat(&mut self, message: String) {
        if self.ai_chat_busy || !self.has_ai_chat_access() {
            return;
        }
        let msg = message.trim().to_string();
        if msg.is_empty() {
            return;
        }
        self.ai_chat_input.clear();
        let chat_id = if let Some(id) = self.ai_active_chat_id.clone() {
            id
        } else {
            let short_title: String = msg.chars().take(36).collect();
            let id = format!("chat_{}", unix_now_secs());
            let th = AiChatThread {
                id: id.clone(),
                title: if short_title.is_empty() {
                    "Новый чат".to_string()
                } else {
                    short_title
                },
                kind: "chat".to_string(),
                build_id: self.cfg.selected_version.clone().unwrap_or_default(),
                mc_version: self.active_mc_version(),
                created_at: unix_now_secs(),
                messages: Vec::new(),
                actions: Vec::new(),
            };
            self.ai_chats.insert(0, th);
            self.ai_active_chat_id = Some(id.clone());
            id
        };

        let (history, context) = if let Some(th) = self.ai_chats.iter_mut().find(|c| c.id == chat_id)
        {
            let ctx_text = if th.kind == "monitor" {
                th.messages
                    .first()
                    .map(|m| m.text.clone())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            let hist: Vec<(String, String)> = th
                .messages
                .iter()
                .rev()
                .take(12)
                .rev()
                .map(|m| (m.role.clone(), m.text.clone()))
                .collect();
            th.messages.push(AiChatMessage {
                role: "user".to_string(),
                text: msg.clone(),
            });
            (hist, ctx_text)
        } else {
            (Vec::new(), String::new())
        };

        perf_monitor::save_ai_chats(&self.ai_chats);
        self.ai_chat_busy = true;
        let tx = self.tx.clone();
        let cid = chat_id.clone();
        thread::spawn(move || {
            let res = milwhy_api::send_ai_chat_message(
                milwhy_api::MILWHY_API_URL,
                &msg,
                &context,
                &history,
            );
            let _ = tx.send(BgEvent::AiChatReplied(cid, res));
        });
    }

    pub fn start_launch_with_monitor(&mut self) {
        let access = self.monitor_access_state();
        if !access.can_use() {
            if self.milwhy_access_token.is_none() {
                self.toast(
                    "Войдите в аккаунт Milwhy для использования мониторинга",
                    ToastKind::Info,
                );
                self.page = Page::Accounts;
            } else {
                crate::core::ely::open_browser_url("https://milwhy.lol/");
            }
            return;
        }
            if self.running_child.is_some() {
                self.toast("Игра уже запущена", ToastKind::Info);
                return;
            }
            self.monitor_pending_launch = true;
            self.start_install_or_launch(true);
    }

    fn finish_monitor_session(&mut self, build_id: String) {
        self.monitor_session_active = false;
        let duration_secs = self
            .monitor_session_started_at
            .take()
            .map(|t| t.elapsed().as_secs())
            .unwrap_or(0);
        let samples = std::mem::take(&mut self.monitor_samples);
        let logs = std::mem::take(&mut self.monitor_logs);
        let lag_warnings = self.monitor_lag_warnings;
        self.monitor_lag_warnings = 0;
        self.monitor_last_fps = None;
        self.monitor_prev_ticks = None;
        self.monitor_last_sample = None;

        let mc_version = self
            .profile_for(&build_id)
            .map(|o| o.infer_mc_version())
            .unwrap_or_else(|| infer_mc_from_id(&build_id));

        let current_java = self
            .profile_for(&build_id)
            .and_then(|o| o.custom_java_path.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.cfg.java_mode.clone());
        let current_ram_mb = self
            .profile_for(&build_id)
            .and_then(|o| o.custom_memory_mb)
            .unwrap_or(self.cfg.memory_mb);
        let current_jvm_preset = match self.cfg.jvm_preset {
            JvmPreset::Off => "off",
            JvmPreset::DefaultG1 => "default",
            JvmPreset::Aikar => "aikar",
            JvmPreset::GenerationalZgc => "zgc",
            JvmPreset::Custom => "custom",
        }
        .to_string();
        let inst_dir = self
            .profile_for(&build_id)
            .and_then(|o| o.custom_game_dir.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map(|s| std::path::PathBuf::from(s.trim()))
            .unwrap_or_else(|| self.cfg.instance_dir(&build_id));
        let installed_mods: Vec<String> = scan_mods(&inst_dir)
            .into_iter()
            .filter(|m| m.enabled)
            .map(|m| m.filename)
            .take(120)
            .collect();

        let report = perf_monitor::build_report_skeleton(
            build_id.clone(),
            mc_version.clone(),
            duration_secs,
            samples,
            lag_warnings,
        );
        let avg_cpu = report.avg_cpu;
        let peak_cpu = report.peak_cpu;
        let avg_ram = report.avg_ram_mb;
        let peak_ram = report.peak_ram_mb;
        let avg_fps = report.avg_fps;
        let min_fps = report.min_fps;
        self.monitor_report = Some(report);

        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = perf_monitor::analyze_logs_via_backend(
                &build_id,
                &mc_version,
                duration_secs,
                avg_cpu,
                peak_cpu,
                avg_ram,
                peak_ram,
                avg_fps,
                min_fps,
                lag_warnings,
                &logs,
                &current_java,
                current_ram_mb,
                &current_jvm_preset,
                &installed_mods,
            );
            let _ = tx.send(BgEvent::MonitorAiDone(res));
        });
    }

    pub fn apply_monitor_action(&mut self, action: &milwhy_api::MonitorAction, build_id: &str) {
        let target_build = if !build_id.trim().is_empty() {
            build_id.to_string()
        } else {
            self.cfg.selected_version.clone().unwrap_or_default()
        };
        let inst_dir = if !target_build.is_empty() {
            self.profile_for(&target_build)
                .and_then(|o| o.custom_game_dir.as_deref())
                .filter(|s| !s.trim().is_empty())
                .map(|s| std::path::PathBuf::from(s.trim()))
                .unwrap_or_else(|| self.cfg.instance_dir(&target_build))
        } else {
            self.active_instance_dir()
        };

        match action.kind.as_str() {
            "disable_mod" => {
                let file_name = action.target.trim();
                if file_name.is_empty() {
                    self.toast("Не указан файл мода", ToastKind::Error);
                    return;
                }
                match mod_health::disable_culprit_mod(&inst_dir, file_name) {
                    Ok(()) => {
                        self.refresh_mods_cache();
                        self.toast(format!("Мод отключён: {}", file_name), ToastKind::Success);
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                }
            }
            "set_java" => {
                let t = action.target.trim();
                if t == "auto" {
                    if !target_build.is_empty() {
                        if let Some(ov) = self.profiles.profiles.get_mut(&target_build) {
                            ov.custom_java_path = None;
                            self.save_profiles();
                        }
                    }
                    self.cfg.java_mode = "auto".to_string();
                    self.save_cfg();
                    self.toast("Выбран автоподбор Java", ToastKind::Success);
                } else if let Ok(major) = t.parse::<u32>() {
                    if let Some(found) = self
                        .java_installs
                        .iter()
                        .find(|j| j.major == major)
                        .cloned()
                    {
                        let p_str = found.path.to_string_lossy().to_string();
                        if !target_build.is_empty() {
                            let entry = self
                                .profiles
                                .profiles
                                .entry(target_build.clone())
                                .or_insert_with(|| {
                                    ProfileOverrides::new(
                                        target_build.clone(),
                                        infer_mc_from_id(&target_build),
                                        ModLoader::detect(&target_build),
                                    )
                                });
                            entry.custom_java_path = Some(p_str.clone());
                            self.save_profiles();
                        }
                        self.cfg.java_mode = p_str;
                        self.save_cfg();
                        self.toast(format!("Включена Java {}", major), ToastKind::Success);
                    } else {
                        self.start_java_download(major);
                        self.toast(
                            format!("Java {} не найдена - началась загрузка", major),
                            ToastKind::Info,
                        );
                    }
                } else {
                    self.toast("Неподдерживаемая версия Java", ToastKind::Error);
                }
            }
            "set_memory" => {
                if let Ok(mb) = action.target.trim().parse::<u32>() {
                    let clamped = mb.clamp(1024, self.total_ram_mb.max(4096).min(16384));
                    if !target_build.is_empty() {
                        let entry = self
                            .profiles
                            .profiles
                            .entry(target_build.clone())
                            .or_insert_with(|| {
                                ProfileOverrides::new(
                                    target_build.clone(),
                                    infer_mc_from_id(&target_build),
                                    ModLoader::detect(&target_build),
                                )
                            });
                        entry.custom_memory_mb = Some(clamped);
                        self.save_profiles();
                    }
                    self.cfg.memory_mb = clamped;
                    self.save_cfg();
                    self.toast(format!("Память обновлена: {} MB", clamped), ToastKind::Success);
                }
            }
            "set_jvm_preset" => {
                self.cfg.jvm_preset = match action.target.trim() {
                    "aikar" => JvmPreset::Aikar,
                    "zgc" => JvmPreset::GenerationalZgc,
                    "off" => JvmPreset::Off,
                    _ => JvmPreset::DefaultG1,
                };
                self.save_cfg();
                self.toast("Пресет JVM обновлён", ToastKind::Success);
            }
            "fix_conflicts" => {
                if !target_build.is_empty() {
                    self.open_build(&target_build, ModsTab::Installed);
                }
                self.start_mod_audit();
                self.start_install_missing_deps();
                self.monitor_report = None;
                self.toast("Проверка конфликтов и установка зависимостей запущены", ToastKind::Info);
            }
            "audit_mods" => {
                if !target_build.is_empty() {
                    self.open_build(&target_build, ModsTab::Installed);
                }
                self.start_mod_audit();
                self.monitor_report = None;
            }
            "safe_mode" => {
                if !target_build.is_empty() {
                    self.cfg.selected_version = Some(target_build);
                    self.save_cfg();
                }
                self.monitor_report = None;
                self.start_safe_mode(true);
            }
            "analyze_crash" => {
                if !target_build.is_empty() {
                    self.open_build(&target_build, ModsTab::Installed);
                }
                self.start_analyze_crash();
                self.monitor_report = None;
            }
            "enable_gamemode" => {
                let on = action.target.trim() == "true";
                self.cfg.use_gamemode = on;
                self.save_cfg();
                self.toast(
                    if on {
                        "Linux GameMode включён"
                    } else {
                        "Linux GameMode выключен"
                    },
                    ToastKind::Success,
                );
            }
            "change_build_version" => {
                if !target_build.is_empty() {
                    self.open_build(&target_build, ModsTab::Settings);
                }
                self.monitor_report = None;
            }
            "open_mods_folder" => {
                let mods_dir = inst_dir.join("mods");
                let _ = std::fs::create_dir_all(&mods_dir);
                open_path_in_os(&mods_dir);
            }
            _ => {
                self.toast("Неизвестное действие от ИИ", ToastKind::Info);
            }
        }
    }

    pub fn rebuild_theme_textures(&mut self, ctx: &egui::Context, p: &Palette) {
        let logo_px = recolor_for_theme(
            self.logo_raw.0,
            self.logo_raw.1,
            &self.logo_raw.2,
            self.cfg.theme,
            p,
            true,
            self.cfg.custom_theme.enabled,
        );
        let logo_img =
            ColorImage::from_rgba_unmultiplied([self.logo_raw.0, self.logo_raw.1], &logo_px);
        self.logo_tex = Some(ctx.load_texture("milwhy_logo_m", logo_img, TextureOptions::LINEAR));

        let creep_px = recolor_for_theme(
            self.creeper_raw.0,
            self.creeper_raw.1,
            &self.creeper_raw.2,
            self.cfg.theme,
            p,
            false,
            self.cfg.custom_theme.enabled,
        );
        let creep_img =
            ColorImage::from_rgba_unmultiplied([self.creeper_raw.0, self.creeper_raw.1], &creep_px);
        self.creeper_tex =
            Some(ctx.load_texture("milwhy_creeper", creep_img, TextureOptions::LINEAR));
    }

    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = load_config();
        let accounts = load_accounts();
        let profiles = load_profiles();
        let manifest = load_local_manifest_cache();
        let java_installs = detect_java_installs();
        let gamemode_ok = gamemode_available();
        let total_ram_mb = total_system_ram_mb();
        let launcher_rss = launcher_rss_mb();

        let (tx, rx) = mpsc::channel();
        let last_theme_sig = theme_signature(&cfg);
        let palette = Palette::from_config(&cfg, 0.0);
        apply_visuals(&cc.egui_ctx, &palette);

        let installed = scan_installed_versions(&cfg.game_dir_path());
        let versions = merge_versions(installed, manifest.as_ref());

        let logo_raw = decode_embedded_png(include_bytes!("../assets/images/logo_m.png"));
        let creeper_raw = decode_embedded_png(include_bytes!("../assets/images/creeper.png"));

        let custom_java_input = if cfg.java_mode == "auto" {
            String::new()
        } else {
            cfg.java_mode.clone()
        };
        let mut app = Self {
            page: Page::Home,
            last_theme_sig,
            last_sync_sig: String::new(),
            cfg,
            accounts,
            profiles,
            manifest,
            versions,
            java_installs,
            gamemode_ok,
            total_ram_mb,
            launcher_rss_mb: launcher_rss,
            last_rss_poll: Instant::now(),
            rss_after_cleanup: Some(0.0),
            last_cleanup: Instant::now(),
            version_tab: VersionTab::Vanilla,
            loader_only_stable: true,
            fabric_catalog: Vec::new(),
            quilt_catalog: Vec::new(),
            forge_catalog: Vec::new(),
            neoforge_catalog: Vec::new(),
            optifine_catalog: Vec::new(),
            catalog_loading: None,
            catalog_error: None,
            installing_loader_busy: false,
            version_search: String::new(),
            version_picker_search: String::new(),
            offline_nick_input: String::new(),
            offline_use_ely_skin: false,
            ely_login_input: String::new(),
            ely_password_input: String::new(),
            ely_totp_input: String::new(),
            ely_busy: false,
            ely_show_password_form: false,
            ely_show_oauth_setup: false,
            ms_busy: false,
            ms_device_code: None,
            ms_show_setup: false,
            milwhy_username_input: String::new(),
            milwhy_password_input: String::new(),
            milwhy_register_mode: false,
            milwhy_busy: false,
            milwhy_access_token: None,
            milwhy_user: None,
            preview: SkinPreview::new(),
            milwhy_friends: FriendsResponse::default(),
            milwhy_friend_input: String::new(),
            milwhy_friends_busy: false,
            milwhy_session_restoring: false,
            milwhy_restore_failed_at: None,
            milwhy_friends_last_poll: None,
            milwhy_presence_last_push: None,
            active_server: None,
            pending_quick_connect: None,
            ipc_port: 24819,
            ipc_token: uuid::Uuid::new_v4().simple().to_string(),
            java_dl_busy: None,
            custom_java_input,
            confirm_delete_build: None,
            perf_warning: None,
            perf_dont_show_again: false,
            fabric_modal_open: false,
            fabric_modal_loader: ModLoader::Fabric,
            fabric_game_version: String::new(),
            fabric_loaders: Vec::new(),
            fabric_selected_loader: String::new(),
            fabric_custom_name: String::new(),
            fabric_busy: false,
            fabric_error: None,
            create_modal_open: false,
            create_name: String::new(),
            create_mc_version: String::new(),
            create_loader: ModLoader::Fabric,
            create_show_all_vanilla: false,
            create_memory_override: false,
            create_memory_mb: 2048,
            create_busy: false,
            edit_modal_open: false,
            edit_draft: None,
            edit_use_mem: false,
            edit_mem_mb: 2048,
            edit_use_res: false,
            edit_width: 925,
            edit_height: 530,
            edit_java_path: String::new(),
            edit_jvm_args: String::new(),
            edit_game_args: String::new(),
            edit_game_dir: String::new(),
            edit_mc_version: String::new(),
            migrate_busy: false,
            migrate_report: None,
            skin_panel_open: false,
            monitor_pending_launch: false,
            monitor_session_active: false,
            monitor_session_started_at: None,
            monitor_last_sample: None,
            monitor_prev_ticks: None,
            monitor_samples: Vec::new(),
            monitor_last_fps: None,
            monitor_lag_warnings: 0,
            monitor_logs: Vec::new(),
            monitor_report: None,
            ai_chats: perf_monitor::load_ai_chats(),
            ai_active_chat_id: None,
            ai_chat_input: String::new(),
            ai_chat_busy: false,
            mods_tab: ModsTab::Installed,
            mods_list: Vec::new(),
            installed_projects: HashMap::new(),
            crash_reports: Vec::new(),
            mod_search: String::new(),
            last_scanned_instance: String::new(),
            mr_source: ModsTab::Modrinth,
            mr_query: String::new(),
            mr_project_type: "mod".to_string(),
            mr_filter_by_profile: true,
            mr_results: Vec::new(),
            mr_busy: false,
            mr_error: None,
            mr_installing_id: None,
            mr_icons: HashMap::new(),
            mr_requested_icons: HashMap::new(),
            viewer_subdir: "logs".to_string(),
            viewer_preview_name: String::new(),
            viewer_preview_text: String::new(),
            viewer_preview_tex: None,
            screenshot_thumbs: HashMap::new(),
            logs: VecDeque::with_capacity(4000),
            log_search: String::new(),
            log_only_errors: false,
            log_auto_scroll: true,
            last_command_line: String::new(),
            running_child: None,
            running_version: None,
            game_started_once: false,
            session_start: None,
            discord_rpc: DiscordRpcHandle::spawn(),
            discord_launcher_start_ts: unix_now_secs(),
            discord_game_start_ts: 0,
            last_discord_poll: Instant::now() - Duration::from_secs(10),
            task_busy: false,
            task_label: String::new(),
            download_progress: None,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            syncing_manifest: false,
            online_status: None,
            skin_textures: HashMap::new(),
            custom_avatar_textures: HashMap::new(),
            build_icon_textures: HashMap::new(),
            folder_icon_textures: HashMap::new(),
            folder_modal: None,
            theme_panel_open: false,
            mascot: MascotController::new(),
            snow: SnowController::new(),
            requested_skins: HashMap::new(),
            logo_raw,
            creeper_raw,
            logo_tex: None,
            creeper_tex: None,
            kitten_tex: None,
            tx,
            rx,
            toast: None,
            backups_list: Vec::new(),
            backup_busy: false,
            backup_worlds: Vec::new(),
            backup_target_for: String::new(),
            build_import_busy: false,
            share_modal_open: false,
            share_code_input: String::new(),
            share_busy: false,
            share_result: None,
            incoming_builds: Vec::new(),
            incoming_builds_busy: false,
            incoming_builds_last_refresh: None,
            history_modal_open: false,
            history_list: Vec::new(),
            history_busy: false,
            migration_modal_open: false,
            migration_list: Vec::new(),
            migration_busy: false,
            migration_report: None,
            mod_audit: None,
            mod_update_check: None,
            mods_tool_busy: false,
            mod_crash: None,
            safe_mode_active: false,
            server_statuses: Vec::new(),
            server_ping_busy: false,
            fav_name: String::new(),
            fav_host: String::new(),
            fav_port: "25565".to_string(),
            fav_mc: String::new(),
            invite_friend_id: None,
            server_invites: ServerInvitesResponse::default(),
            invites_busy: false,
            achievements: None,
            achievements_busy: false,
            feed_target: String::new(),
            feed_search_input: String::new(),
            feed_profile: None,
            feed_achievements: None,
            feed_busy: false,
            feed_error: None,
            cover_textures: HashMap::new(),
            requested_remote_media: HashMap::new(),
            feed_tab: FeedTab::Builds,
            showcase_sort: "popular".to_string(),
            showcase_search: String::new(),
            showcase_list: Vec::new(),
            showcase_busy: false,
            showcase_error: None,
            showcase_quota: None,
            showcase_detail: None,
            showcase_detail_busy: false,
            showcase_comment_input: String::new(),
            showcase_comment_busy: false,
            showcase_comment_error: None,
            showcase_publish: ShowcasePublishDraft::default(),
            showcase_edit: ShowcaseEditDraft::default(),
            showcase_textures: HashMap::new(),
            showcase_install_code: String::new(),
            showcase_confirm_delete: None,
            coop_quota: None,
            coop_my_rooms: Vec::new(),
            coop_friend_rooms: Vec::new(),
            coop_busy: false,
            coop_install_busy: false,
            coop_build_id: String::new(),
            coop_friends_only: true,
            coop_join_code: String::new(),
            coop_addr_inputs: HashMap::new(),
            coop_last_poll: None,
            notif_friends_seeded: false,
            notif_invites_seeded: false,
            notif_coop_seeded: false,
            seen_friends_in_game: std::collections::HashSet::new(),
            seen_invite_ids: std::collections::HashSet::new(),
            seen_coop_codes: std::collections::HashSet::new(),
            activity_items: Vec::new(),
            activity_friends_count: 0,
            activity_filter: "all".to_string(),
            activity_busy: false,
            activity_error: None,
            activity_loaded_once: false,
            dm_conversations: Vec::new(),
            dm_unread_total: 0,
            dm_active_peer: String::new(),
            dm_messages: Vec::new(),
            dm_input: String::new(),
            dm_busy: false,
            dm_send_busy: false,
            dm_last_poll: None,
            lobbies: Vec::new(),
            lobbies_busy: false,
            lobbies_last_poll: None,
            lobby_new_name: String::new(),
            lobby_invite_inputs: HashMap::new(),
            lobby_srv_name_inputs: HashMap::new(),
            lobby_srv_host_inputs: HashMap::new(),
            themes_list: Vec::new(),
            themes_sort: "rating".to_string(),
            themes_search: String::new(),
            themes_busy: false,
            themes_error: None,
            themes_quota: None,
            theme_detail: None,
            theme_comment_input: String::new(),
            theme_comment_busy: false,
            theme_comment_error: None,
            theme_publish: ThemePublishDraft::default(),
            tray: None,
            sync_busy: false,
            sync_status: None,
            opt_status: None,
            perf_test_report: None,
            recovery_offer: false,
        };

        if app.cfg.selected_version.is_none() {
            if let Some(first_inst) = app.versions.iter().find(|v| v.installed) {
                app.cfg.selected_version = Some(first_inst.id.clone());
            } else if let Some(first) = app.versions.first() {
                app.cfg.selected_version = Some(first.id.clone());
            }
        }

        // Apply configured startup page (default: Home)
        let desired = Page::from_slug(&app.cfg.startup_page);
        let is_hidden = app
            .cfg
            .hidden_pages
            .iter()
            .any(|s| s.eq_ignore_ascii_case(desired.slug()));
        if !is_hidden && desired != Page::Dev && desired != Page::AiChat {
            app.page = desired;
        } else {
            app.page = Page::Home;
        }

        if app.cfg.tray_enabled {
            let init_tray = crate::core::tray::TrayState {
                quick_launch_label: app.cfg.selected_version.clone().unwrap_or_default(),
                download_status: "нет".to_string(),
                notifications_enabled: app.any_notif_enabled(),
                unread_dm_count: 0,
                can_launch: app.cfg.selected_version.is_some(),
            };
            app.tray = Some(crate::core::tray::TrayHandle::spawn(init_tray));
        }

        app.push_log(format!(
            "[MILWHY] v{} | Java: {} | Локально: {}",
            env!("CARGO_PKG_VERSION"),
            app.java_installs.len(),
            app.versions.iter().filter(|v| v.installed).count()
        ));

        app.rebuild_theme_textures(&cc.egui_ctx, &palette);
        app.load_custom_avatars(&cc.egui_ctx);
        app.load_build_icons(&cc.egui_ctx);
        app.load_folder_icons(&cc.egui_ctx);
        app.refresh_mods_cache();
        app.trigger_manifest_sync();
        app.request_selected_skins();
        app.restore_milwhy_session();
        app
    }

    pub fn toast(&mut self, msg: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            message: msg.into(),
            kind,
            created_at: Instant::now(),
        });
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        if self.logs.len() >= 3500 {
            self.logs.pop_front();
        }
        self.logs.push_back(line.into());
    }

    pub fn sync_discord_rpc(&mut self) {
        if !self.cfg.discord_rpc_enabled {
            self.discord_rpc.clear();
            return;
        }
        let nick = self
            .accounts
            .selected()
            .map(|a| a.username.clone())
            .unwrap_or_default();
        let state = if nick.is_empty() {
            "Milwhy Launcher".to_string()
        } else {
            format!("Ник: {}", nick)
        };
        let (details, start_ts, large_text, small_text) =
            if let Some(ref ver) = self.running_version {
                (
                    format!("Играет в {}", ver),
                    if self.discord_game_start_ts > 0 {
                        self.discord_game_start_ts
                    } else {
                        self.discord_launcher_start_ts
                    },
                    format!("Milwhy Launcher ({})", ver),
                    if nick.is_empty() {
                        "В игре".to_string()
                    } else {
                        nick.clone()
                    },
                )
            } else if let Some(ref ver) = self.cfg.selected_version {
                (
                    format!("В лаунчере: {}", ver),
                    self.discord_launcher_start_ts,
                    "Milwhy Launcher".to_string(),
                    "Rust · OpenGL".to_string(),
                )
            } else {
                (
                    "В лаунчере".to_string(),
                    self.discord_launcher_start_ts,
                    "Milwhy Launcher".to_string(),
                    "Rust · OpenGL".to_string(),
                )
            };

        self.discord_rpc.update(PresenceSnapshot {
            enabled: self.cfg.discord_rpc_enabled,
            app_id: DISCORD_APP_ID.to_string(),
            details,
            state,
            start_timestamp: start_ts,
            large_text,
            small_text,
            site_url: SITE_URL.to_string(),
            discord_url: DISCORD_INVITE_URL.to_string(),
        });
    }

    pub fn save_cfg(&self) {
        save_config(&self.cfg);
    }

    pub fn save_accs(&self) {
        save_accounts(&self.accounts);
    }

    pub fn save_profiles(&self) {
        save_profiles(&self.profiles);
    }

    pub fn profile_for(&self, version_id: &str) -> Option<&ProfileOverrides> {
        self.profiles.profiles.get(version_id)
    }

    pub fn active_mc_version(&self) -> String {
        if let Some(id) = self.cfg.selected_version.as_deref() {
            if let Some(ov) = self.profiles.profiles.get(id) {
                return ov.infer_mc_version();
            }
            return infer_mc_from_id(id);
        }
        self.manifest
            .as_ref()
            .map(|m| m.latest.release.clone())
            .unwrap_or_default()
    }

    pub fn active_loader_slug(&self) -> String {
        if let Some(id) = self.cfg.selected_version.as_deref() {
            if let Some(ov) = self.profiles.profiles.get(id) {
                return loader_to_slug(ov.loader()).to_string();
            }
            return loader_to_slug(ModLoader::detect(id)).to_string();
        }
        "fabric".to_string()
    }

    pub fn refresh_local_versions(&mut self) {
        let installed = scan_installed_versions(&self.cfg.game_dir_path());
        self.versions = merge_versions(installed, self.manifest.as_ref());
    }

    pub fn refresh_mods_cache(&mut self) {
        let dir = self.active_instance_dir();
        let dir_str = dir.to_string_lossy().to_string();
        if dir_str != self.last_scanned_instance {
            self.screenshot_thumbs.clear();
            self.viewer_preview_name.clear();
            self.viewer_preview_text.clear();
            self.viewer_preview_tex = None;
        }
        self.last_scanned_instance = dir_str;
        self.mods_list = scan_mods(&dir);
        self.installed_projects = load_installed_projects(&dir);
        self.crash_reports = scan_crash_reports(&dir);
        self.safe_mode_active = mod_health::safe_mode_active(&dir);
        self.refresh_backups_list();
    }

    pub fn active_instance_dir(&self) -> std::path::PathBuf {
        if let Some(ver) = &self.cfg.selected_version {
            if let Some(ov) = self.profiles.profiles.get(ver) {
                if let Some(custom) = &ov.custom_game_dir {
                    if !custom.trim().is_empty() {
                        return std::path::PathBuf::from(custom.trim());
                    }
                }
            }
            self.cfg.instance_dir(ver)
        } else {
            self.cfg.game_dir_path()
        }
    }

    pub fn ensure_loader_catalog(&mut self, loader: ModLoader) {
        let already = match loader {
            ModLoader::Fabric => !self.fabric_catalog.is_empty(),
            ModLoader::Quilt => !self.quilt_catalog.is_empty(),
            ModLoader::Forge => !self.forge_catalog.is_empty(),
            ModLoader::NeoForge => !self.neoforge_catalog.is_empty(),
            ModLoader::OptiFine => !self.optifine_catalog.is_empty(),
            _ => true,
        };
        if already || self.catalog_loading == Some(loader) {
            return;
        }
        self.force_refresh_loader_catalog(loader);
    }

    pub fn force_refresh_loader_catalog(&mut self, loader: ModLoader) {
        self.catalog_loading = Some(loader);
        self.catalog_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = match loader {
                ModLoader::Fabric => fetch_fabric_games(),
                ModLoader::Quilt => fetch_quilt_games(),
                ModLoader::Forge => fetch_forge_catalog(),
                ModLoader::NeoForge => fetch_neoforge_catalog(),
                ModLoader::OptiFine => fetch_optifine_catalog(),
                _ => Ok(Vec::new()),
            };
            let _ = tx.send(BgEvent::LoaderCatalogLoaded(loader, res));
        });
    }

    pub fn start_forge_install(&mut self, mc_version: String, forge_version: String) {
        if self.installing_loader_busy {
            return;
        }
        self.installing_loader_busy = true;
        let game_dir = self.cfg.game_dir_path();
        let java_bin = pick_best_java(&self.java_installs, &self.cfg.java_mode, 21)
            .unwrap_or_else(|| std::path::PathBuf::from("java"));
        let tx = self.tx.clone();
        self.toast(
            format!("Установка Forge {}...", mc_version),
            ToastKind::Info,
        );
        thread::spawn(move || {
            let res =
                install_forge_via_installer(&game_dir, &java_bin, &mc_version, &forge_version)
                    .map(|id| (id, mc_version, ModLoader::Forge));
            let _ = tx.send(BgEvent::ProfileCreated(res));
        });
    }

    pub fn start_neoforge_install(&mut self, mc_version: String, nf_version: String) {
        if self.installing_loader_busy {
            return;
        }
        self.installing_loader_busy = true;
        let game_dir = self.cfg.game_dir_path();
        let java_bin = pick_best_java(&self.java_installs, &self.cfg.java_mode, 21)
            .unwrap_or_else(|| std::path::PathBuf::from("java"));
        let tx = self.tx.clone();
        self.toast(
            format!("Установка NeoForge {}...", nf_version),
            ToastKind::Info,
        );
        thread::spawn(move || {
            let res = install_neoforge_via_installer(&game_dir, &java_bin, &nf_version)
                .map(|id| (id, mc_version, ModLoader::NeoForge));
            let _ = tx.send(BgEvent::ProfileCreated(res));
        });
    }

    pub fn open_create_profile_modal(&mut self) {
        self.create_modal_open = true;
        self.create_name.clear();
        self.create_mc_version = self
            .manifest
            .as_ref()
            .map(|m| m.latest.release.clone())
            .unwrap_or_else(|| "1.21.4".to_string());
        self.create_loader = ModLoader::Vanilla;
        self.create_show_all_vanilla = false;
        self.create_memory_override = false;
        self.create_memory_mb = self.cfg.memory_mb;
        self.ensure_loader_catalog(ModLoader::Fabric);
        self.ensure_loader_catalog(ModLoader::Forge);
        self.ensure_loader_catalog(ModLoader::NeoForge);
        self.ensure_loader_catalog(ModLoader::Quilt);
        self.ensure_loader_catalog(ModLoader::OptiFine);
    }

    pub fn submit_create_profile(&mut self) {
        let name = self.create_name.trim().to_string();
        if name.is_empty() {
            self.toast("Введите название сборки", ToastKind::Error);
            return;
        }
        let mc = self.create_mc_version.trim().to_string();
        if mc.is_empty() {
            self.toast("Выберите версию Minecraft", ToastKind::Error);
            return;
        }
        let loader = self.create_loader;
        let mem_ov = if self.create_memory_override {
            Some(self.create_memory_mb)
        } else {
            None
        };
        let game_dir = self.cfg.game_dir_path();
        let manifest = self.manifest.clone();
        let java_bin = pick_best_java(
            &self.java_installs,
            &self.cfg.java_mode,
            if mc.starts_with("1.12") || mc.starts_with("1.8") || mc.starts_with("1.7") {
                8
            } else {
                21
            },
        )
        .unwrap_or_else(|| std::path::PathBuf::from("java"));
        let of_entry = self
            .optifine_catalog
            .iter()
            .find(|e| e.mc_version == mc)
            .cloned();
        let tx = self.tx.clone();
        self.create_busy = true;

        let mut ov = ProfileOverrides::new(name.clone(), mc.clone(), loader);
        ov.custom_memory_mb = mem_ov;
        self.profiles.profiles.insert(name.clone(), ov);
        self.save_profiles();

        thread::spawn(move || {
            let res = match loader {
                ModLoader::Vanilla => {
                    create_vanilla_custom_profile(&game_dir, &mc, &name, manifest.as_ref())
                        .map(|id| (id, mc, ModLoader::Vanilla))
                }
                ModLoader::Fabric => fetch_fabric_loaders_for_game(&mc).and_then(|list| {
                    let lv = list
                        .first()
                        .ok_or_else(|| format!("Fabric не поддерживает {}", mc))?;
                    install_fabric_profile_named(&game_dir, &mc, lv, Some(&name))
                        .map(|id| (id, mc, ModLoader::Fabric))
                }),
                ModLoader::Quilt => fetch_quilt_loaders_for_game(&mc).and_then(|list| {
                    let lv = list
                        .first()
                        .ok_or_else(|| format!("Quilt не поддерживает {}", mc))?;
                    install_quilt_profile(&game_dir, &mc, lv, Some(&name))
                        .map(|id| (id, mc, ModLoader::Quilt))
                }),
                ModLoader::Forge => find_forge_version_for_mc(&mc).and_then(|fv| {
                    let installed_id = install_forge_via_installer(&game_dir, &java_bin, &mc, &fv)?;
                    let alias = create_profile_alias(&game_dir, &installed_id, &name)
                        .unwrap_or(installed_id);
                    Ok((alias, mc, ModLoader::Forge))
                }),
                ModLoader::NeoForge => find_neoforge_version_for_mc(&mc).and_then(|nf| {
                    let installed_id = install_neoforge_via_installer(&game_dir, &java_bin, &nf)?;
                    let alias = create_profile_alias(&game_dir, &installed_id, &name)
                        .unwrap_or(installed_id);
                    Ok((alias, mc, ModLoader::NeoForge))
                }),
                ModLoader::OptiFine => {
                    let Some(e) = of_entry else {
                        let _ = tx.send(BgEvent::ProfileCreated(Err(format!(
                            "OptiFine не найден для {}",
                            mc
                        ))));
                        return;
                    };
                    let mut parts = e.loader_version.split_whitespace();
                    let of_type = parts.next().unwrap_or("HD_U");
                    let patch = parts.next().unwrap_or("");
                    install_optifine_via_bmcl(&game_dir, &java_bin, &mc, of_type, patch)
                        .map(|id| (id, mc, ModLoader::OptiFine))
                }
            };
            let _ = tx.send(BgEvent::ProfileCreated(res));
        });
    }

    pub fn save_edit_profile(&mut self) {
        if let Some(mut ov) = self.edit_draft.take() {
            ov.custom_memory_mb = if self.edit_use_mem {
                Some(self.edit_mem_mb)
            } else {
                None
            };
            ov.custom_width = if self.edit_use_res {
                Some(self.edit_width)
            } else {
                None
            };
            ov.custom_height = if self.edit_use_res {
                Some(self.edit_height)
            } else {
                None
            };
            ov.custom_java_path = if self.edit_java_path.trim().is_empty() {
                None
            } else {
                Some(self.edit_java_path.trim().to_string())
            };
            ov.custom_jvm_args = if self.edit_jvm_args.trim().is_empty() {
                None
            } else {
                Some(self.edit_jvm_args.trim().to_string())
            };
            ov.custom_game_args = if self.edit_game_args.trim().is_empty() {
                None
            } else {
                Some(self.edit_game_args.trim().to_string())
            };
            ov.custom_game_dir = if self.edit_game_dir.trim().is_empty() {
                None
            } else {
                Some(self.edit_game_dir.trim().to_string())
            };
            let id = ov.id.clone();
            self.profiles.profiles.insert(id.clone(), ov);
            self.save_profiles();
            self.refresh_mods_cache();
            self.toast(format!("Параметры {} сохранены", id), ToastKind::Success);
        }
        self.edit_modal_open = false;
    }

    pub fn open_build(&mut self, version_id: &str, tab: ModsTab) {
        self.cfg.selected_version = Some(version_id.to_string());
        self.save_cfg();
        self.refresh_mods_cache();
        let ov = self
            .profiles
            .profiles
            .get(version_id)
            .cloned()
            .unwrap_or_else(|| {
                ProfileOverrides::new(
                    version_id.to_string(),
                    infer_mc_from_id(version_id),
                    ModLoader::detect(version_id),
                )
            });
        self.edit_use_mem = ov.custom_memory_mb.is_some();
        self.edit_mem_mb = ov.custom_memory_mb.unwrap_or(self.cfg.memory_mb);
        self.edit_use_res = ov.custom_width.is_some() || ov.custom_height.is_some();
        self.edit_width = ov.custom_width.unwrap_or(self.cfg.window_width);
        self.edit_height = ov.custom_height.unwrap_or(self.cfg.window_height);
        self.edit_java_path = ov.custom_java_path.clone().unwrap_or_default();
        self.edit_jvm_args = ov.custom_jvm_args.clone().unwrap_or_default();
        self.edit_game_args = ov.custom_game_args.clone().unwrap_or_default();
        self.edit_game_dir = ov.custom_game_dir.clone().unwrap_or_default();
        self.edit_mc_version = ov.infer_mc_version();
        self.edit_draft = Some(ov);
        let effective_loader = self
            .profiles
            .profiles
            .get(version_id)
            .map(|o| o.loader())
            .unwrap_or_else(|| ModLoader::detect(version_id));
        let eff_tab = if effective_loader == ModLoader::Vanilla
            && matches!(
                tab,
                ModsTab::Installed | ModsTab::Modrinth | ModsTab::CurseForge
            ) {
            ModsTab::Files
        } else {
            tab
        };
        self.mods_tab = eff_tab;
        self.page = Page::Mods;
        if matches!(eff_tab, ModsTab::Modrinth | ModsTab::CurseForge) {
            self.open_mod_site(eff_tab);
        }
    }

    pub fn open_mod_site(&mut self, site: ModsTab) {
        self.mods_tab = site;
        if self.mr_source != site {
            self.mr_source = site;
            self.mr_results.clear();
            self.mr_error = None;
        }
        if self.mr_results.is_empty() {
            self.run_modrinth_search();
        }
    }

    pub fn open_modrinth_for_profile(&mut self, version_id: &str) {
        self.open_build(version_id, ModsTab::Modrinth);
        self.mr_filter_by_profile = true;
        self.run_modrinth_search();
    }

    pub fn run_modrinth_search(&mut self) {
        if self.mr_busy {
            return;
        }
        self.mr_busy = true;
        self.mr_error = None;
        let source = self.mr_source;
        let query = self.mr_query.clone();
        let ptype = self.mr_project_type.clone();
        let (loader, mc_ver) = if self.mr_filter_by_profile {
            (
                Some(self.active_loader_slug()),
                Some(self.active_mc_version()),
            )
        } else {
            (None, None)
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let (loader, mc_ver) = (loader.as_deref(), mc_ver.as_deref());
            let res = if source == ModsTab::CurseForge {
                curseforge::search_projects(&query, &ptype, loader, mc_ver, 24)
            } else {
                search_projects(&query, &ptype, loader, mc_ver, 24).map(|r| r.hits)
            };
            let _ = tx.send(BgEvent::ModrinthResults(source, res));
        });
    }

    pub fn install_modrinth_project(&mut self, project: &ModrinthProject) {
        if self.mr_installing_id.is_some() {
            return;
        }
        self.mr_installing_id = Some(project.project_id.clone());
        let source = self.mr_source;
        let pid = project.project_id.clone();
        let title = project.title.clone();
        let ptype = self.mr_project_type.clone();
        let (loader, mc_ver) = if self.mr_filter_by_profile {
            (
                Some(self.active_loader_slug()),
                Some(self.active_mc_version()),
            )
        } else {
            (None, None)
        };
        let inst_dir = self.active_instance_dir();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let install = if source == ModsTab::CurseForge {
                curseforge::install_latest_compatible
            } else {
                install_latest_compatible
            };
            let res = install(
                &pid,
                &ptype,
                loader.as_deref(),
                mc_ver.as_deref(),
                &inst_dir,
            )
            .map(|fname| format!("{} -> {}", title, fname));
            let _ = tx.send(BgEvent::ModrinthInstalled(res));
        });
    }

    fn request_mr_icon(&mut self, project_id: &str, url: &str) {
        if self.mr_requested_icons.contains_key(project_id) {
            return;
        }
        self.mr_requested_icons.insert(project_id.to_string(), true);
        let pid = project_id.to_string();
        let u = url.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok((w, h, rgba)) = fetch_project_icon_rgba(&pid, &u) {
                let _ = tx.send(BgEvent::ModrinthIcon(pid, w, h, rgba));
            }
        });
    }

    pub fn selected_version_summary(&self) -> Option<&VersionSummary> {
        let id = self.cfg.selected_version.as_deref()?;
        self.versions.iter().find(|v| v.id == id)
    }

    pub fn trigger_manifest_sync(&mut self) {
        if self.syncing_manifest {
            return;
        }
        self.syncing_manifest = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = fetch_manifest();
            let _ = tx.send(BgEvent::ManifestLoaded(res));
        });
    }

    pub fn request_skin(&mut self, username: &str) {
        if username.is_empty() || self.requested_skins.contains_key(username) {
            return;
        }
        self.requested_skins.insert(username.to_string(), true);
        let name = username.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok((w, h, rgba)) = fetch_skin_head_rgba(&name) {
                let _ = tx.send(BgEvent::SkinLoaded(name, w, h, rgba));
            }
        });
    }

    pub fn request_skin_with_url(&mut self, username: &str, preferred_url: Option<String>) {
        if self.requested_skins.contains_key(username) {
            return;
        }
        self.requested_skins.insert(username.to_string(), true);
        let name = username.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Ok((w, h, rgba)) =
                fetch_skin_head_rgba_with_fallback(&name, preferred_url.as_deref())
            {
                let _ = tx.send(BgEvent::SkinLoaded(name, w, h, rgba));
            }
        });
    }

    pub fn load_custom_avatars(&mut self, ctx: &egui::Context) {
        let items: Vec<(String, String)> = self
            .accounts
            .accounts
            .iter()
            .filter_map(|a| {
                a.custom_avatar_path
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|p| (a.username.clone(), p.to_string()))
            })
            .collect();
        for (name, path_str) in items {
            if let Some((w, h, rgba)) = load_avatar_rgba(std::path::Path::new(&path_str)) {
                let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                let key = format!("avatar:{}", name.to_lowercase());
                let tex = ctx.load_texture(key.clone(), ci, TextureOptions::LINEAR);
                self.custom_avatar_textures.insert(key, tex);
            }
        }
    }

    pub fn request_milwhy_preview(&mut self) {
        let Some(user) = self.milwhy_user.clone() else {
            return;
        };
        if self.preview.loading && self.preview.loading_uuid.as_deref() == Some(user.uuid.as_str())
        {
            return;
        }
        self.preview.loading = true;
        self.preview.loading_uuid = Some(user.uuid.clone());
        self.preview.needs_reload = false;
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut error: Option<String> = None;
            let skin = match user.skin_url.as_deref().filter(|s| !s.is_empty()) {
                Some(url) => match milwhy_api::fetch_profile_image(&api_url, url) {
                    Ok(bytes) => match skin_preview::decode_skin_image(&bytes) {
                        Ok(data) => Some(data),
                        Err(e) => {
                            if error.is_none() {
                                error = Some(format!("Скин: {}", e));
                            }
                            None
                        }
                    },
                    Err(e) => {
                        if error.is_none() {
                            error = Some(format!("Скин: {}", e));
                        }
                        None
                    }
                },
                None => None,
            };
            let mut cape: Option<Vec<PreviewFrame>> = None;
            let mut cape_is_gif = false;
            if let Some(url) = user.cape_animation_url.as_deref().filter(|s| !s.is_empty()) {
                match milwhy_api::fetch_profile_image(&api_url, url) {
                    Ok(bytes) => match skin_preview::decode_gif_frames(&bytes) {
                        Ok(frames) if !frames.is_empty() => {
                            cape_is_gif = frames.len() > 1;
                            cape = Some(frames);
                        }
                        Ok(_) => {}
                        Err(e) => {
                            if error.is_none() {
                                error = Some(format!("GIF-плащ: {}", e));
                            }
                        }
                    },
                    Err(e) => {
                        if error.is_none() {
                            error = Some(format!("GIF-плащ: {}", e));
                        }
                    }
                }
            }
            if cape.is_none() {
                if let Some(url) = user.cape_url.as_deref().filter(|s| !s.is_empty()) {
                    match milwhy_api::fetch_profile_image(&api_url, url) {
                        Ok(bytes) => match skin_preview::decode_cape_png(&bytes) {
                            Ok(frame) => {
                                cape = Some(vec![frame]);
                                cape_is_gif = false;
                            }
                            Err(e) => {
                                if error.is_none() {
                                    error = Some(format!("Плащ: {}", e));
                                }
                            }
                        },
                        Err(e) => {
                            if error.is_none() {
                                error = Some(format!("Плащ: {}", e));
                            }
                        }
                    }
                }
            }
            let _ = tx.send(BgEvent::MilwhyPreviewLoaded(PreviewRemote {
                uuid: user.uuid,
                model: user
                    .skin_model
                    .clone()
                    .unwrap_or_else(|| "classic".to_string()),
                skin,
                cape,
                cape_is_gif,
                error,
            }));
        });
    }

    pub fn start_milwhy_texture_pick(&mut self, kind: TextureKind) {
        if self.milwhy_user.is_none() {
            self.toast("Войдите в Milwhy-аккаунт", ToastKind::Error);
            return;
        }
        if self.preview.picking || self.preview.busy_kind.is_some() {
            return;
        }
        self.preview.picking = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let Some(path) = pick_texture_file(kind.pick_kind()) else {
                let _ = tx.send(BgEvent::MilwhyTexturePicked(
                    kind,
                    String::new(),
                    Err("Файл не выбран".to_string()),
                ));
                return;
            };
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("texture")
                .to_string();
            let res = std::fs::read(&path).map_err(|e| format!("Не удалось прочитать файл: {}", e));
            let _ = tx.send(BgEvent::MilwhyTexturePicked(kind, name, res));
        });
    }

    fn start_milwhy_texture_upload(
        &mut self,
        kind: TextureKind,
        filename: String,
        bytes: Vec<u8>,
        model: String,
    ) {
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                milwhy_api::upload_texture(&api_url, kind.api_kind(), &model, &filename, &bytes);
            let _ = tx.send(BgEvent::MilwhyTextureUploaded(kind, res));
        });
    }

    pub fn set_milwhy_skin_model(&mut self, slim: bool) {
        if self.preview.slim == slim {
            return;
        }
        if self.preview.busy_kind.is_some() || self.preview.picking {
            return;
        }
        if self.milwhy_user.is_none() {
            self.toast("Войдите в Milwhy-аккаунт", ToastKind::Error);
            return;
        }
        let Some(skin) = self.preview.skin_data.clone() else {
            self.toast("Сначала загрузите скин", ToastKind::Error);
            return;
        };
        self.preview.slim = slim;
        self.preview.needs_reload = false;
        if let Some(user) = &self.milwhy_user {
            self.preview.synced_uuid = Some(user.uuid.clone());
        }
        self.preview.status = None;
        self.preview.busy_kind = Some(TextureKind::Skin);
        let model = if slim { "slim" } else { "classic" }.to_string();
        self.start_milwhy_texture_upload(
            TextureKind::Skin,
            "skin.png".to_string(),
            skin.bytes,
            model,
        );
    }

    fn apply_texture_picked(
        &mut self,
        ctx: &egui::Context,
        kind: TextureKind,
        name: String,
        bytes: Vec<u8>,
    ) {
        let Some(user) = self.milwhy_user.clone() else {
            self.toast("Войдите в Milwhy-аккаунт", ToastKind::Error);
            return;
        };
        match kind {
            TextureKind::Skin => match skin_preview::decode_skin_image(&bytes) {
                Ok(data) => self.preview.set_skin(ctx, data, Some(name.clone())),
                Err(e) => {
                    self.preview.status = Some((e.clone(), true));
                    self.push_log(format!("[ERR] Скин: {}", e));
                    self.toast(e, ToastKind::Error);
                    return;
                }
            },
            TextureKind::Cape => match skin_preview::decode_cape_png(&bytes) {
                Ok(frame) => {
                    self.preview
                        .set_cape(ctx, vec![frame], false, Some(name.clone()));
                    self.preview.gif_label = None;
                }
                Err(e) => {
                    self.preview.status = Some((e.clone(), true));
                    self.push_log(format!("[ERR] Плащ: {}", e));
                    self.toast(e, ToastKind::Error);
                    return;
                }
            },
            TextureKind::CapeGif => match skin_preview::validate_gif_upload(&bytes) {
                Ok(frames) => {
                    let count = frames.len();
                    self.preview.set_cape(ctx, frames, true, Some(name.clone()));
                    self.preview.gif_label = Some(format!("{} ({} кадров)", name, count));
                }
                Err(e) => {
                    self.preview.status = Some((e.clone(), true));
                    self.push_log(format!("[ERR] GIF-плащ: {}", e));
                    self.toast(e, ToastKind::Error);
                    return;
                }
            },
        }
        self.preview.synced_uuid = Some(user.uuid.clone());
        self.preview.needs_reload = false;
        self.preview.status = None;
        self.preview.busy_kind = Some(kind);
        let model = if self.preview.slim { "slim" } else { "classic" }.to_string();
        self.start_milwhy_texture_upload(kind, name, bytes, model);
    }

    fn request_milwhy_avatar(&self, account: &Account) {
        if account.account_type != crate::models::account::AccountType::Milwhy
            || account
                .custom_avatar_path
                .as_deref()
                .is_some_and(|p| !p.is_empty())
        {
            return;
        }
        let Some(url) = account
            .avatar_url
            .as_deref()
            .filter(|url| url.starts_with("https://"))
        else {
            return;
        };
        let username = account.username.clone();
        let url = url.to_string();
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = milwhy_api::fetch_profile_image(&api_url, &url)
                .ok()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| image.to_rgba8())
                .and_then(|image| {
                    let (width, height) = image.dimensions();
                    (width > 0 && height > 0 && width <= 2048 && height <= 2048)
                        .then(|| (width as usize, height as usize, image.into_raw()))
                });
            if let Some((width, height, rgba)) = result {
                let _ = tx.send(BgEvent::RemoteAvatarLoaded(username, width, height, rgba));
            }
        });
    }

    pub fn request_skin_force(&mut self, username: &str) {
        self.requested_skins.remove(username);
        self.request_skin(username);
    }

    pub fn start_pick_custom_avatar(&mut self, account_id: String, username: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let Some(src) = pick_image_file() else {
                return;
            };
            let res = import_custom_avatar(&account_id, &src);
            let _ = tx.send(BgEvent::AvatarImported(account_id, username, res));
        });
    }

    pub fn load_build_icons(&mut self, ctx: &egui::Context) {
        let items: Vec<(String, String)> = self
            .profiles
            .profiles
            .iter()
            .filter_map(|(id, ov)| {
                ov.custom_icon_path
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|p| (id.clone(), p.to_string()))
            })
            .collect();
        for (build_id, path_str) in items {
            if let Some((w, h, rgba)) = load_avatar_rgba(std::path::Path::new(&path_str)) {
                let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                let key = format!("build_icon:{}", build_id);
                let tex = ctx.load_texture(key, ci, TextureOptions::LINEAR);
                self.build_icon_textures.insert(build_id, tex);
            }
        }
    }

    pub fn start_pick_build_icon(&mut self, build_id: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let Some(src) = pick_image_file() else {
                return;
            };
            let res = import_build_icon(&build_id, &src);
            let _ = tx.send(BgEvent::BuildIconImported(build_id, res));
        });
    }

    pub fn clear_build_icon(&mut self, build_id: &str) {
        if let Some(ov) = self.profiles.profiles.get_mut(build_id) {
            ov.custom_icon_path = None;
            crate::core::storage::save_profiles(&self.profiles);
        }
        self.build_icon_textures.remove(build_id);
        self.toast("Иконка сборки сброшена на блок травы", ToastKind::Info);
    }

    pub fn load_folder_icons(&mut self, ctx: &egui::Context) {
        let items: Vec<(String, String)> = self
            .profiles
            .folders
            .iter()
            .filter_map(|f| {
                f.icon_path
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|p| (f.id.clone(), p.to_string()))
            })
            .collect();
        for (folder_id, path_str) in items {
            if let Some((w, h, rgba)) = load_avatar_rgba(std::path::Path::new(&path_str)) {
                let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                let key = format!("folder_{}", folder_id);
                let tex = ctx.load_texture(key, ci, TextureOptions::LINEAR);
                self.folder_icon_textures.insert(folder_id, tex);
            }
        }
    }

    pub fn open_folder_modal(&mut self, builds: Vec<String>) {
        let id = format!("f_{}", uuid::Uuid::new_v4().simple());
        self.folder_modal = Some(FolderDraft {
            id,
            name: String::new(),
            icon_path: None,
            builds,
            pick_busy: false,
        });
    }

    pub fn pick_folder_icon(&mut self) {
        let Some(draft) = self.folder_modal.as_mut() else {
            return;
        };
        if draft.pick_busy {
            return;
        }
        draft.pick_busy = true;
        let draft_id = draft.id.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = match pick_image_file() {
                Some(src) => import_build_icon(&format!("foldericon_{}", draft_id), &src),
                None => Err(String::new()),
            };
            let _ = tx.send(BgEvent::FolderIconPicked(draft_id, res));
        });
    }

    pub fn submit_folder_modal(&mut self) {
        let Some(mut draft) = self.folder_modal.take() else {
            return;
        };
        let name = draft.name.trim().to_string();
        if name.is_empty() {
            self.folder_modal = Some(draft);
            self.toast("Введите название папки", ToastKind::Error);
            return;
        }
        if draft.builds.len() < 2 {
            self.folder_modal = Some(draft);
            self.toast("В папке должно быть минимум 2 сборки", ToastKind::Error);
            return;
        }
        for b in &draft.builds {
            self.profiles.remove_build_from_folders(b);
        }
        draft.builds.dedup();
        self.profiles.folders.push(BuildFolder {
            id: draft.id.clone(),
            name: name.clone(),
            icon_path: draft.icon_path,
            builds: draft.builds,
        });
        self.save_profiles();
        self.toast(format!("Папка «{}» создана", name), ToastKind::Success);
    }

    pub fn add_build_to_folder(&mut self, folder_id: &str, build_id: &str) {
        if !self.profiles.folders.iter().any(|f| f.id == folder_id) {
            return;
        }
        self.profiles.remove_build_from_folders(build_id);
        if let Some(folder) = self.profiles.folder_mut(folder_id) {
            folder.builds.push(build_id.to_string());
        }
        self.save_profiles();
        self.toast("Сборка перемещена в папку", ToastKind::Success);
    }

    pub fn drop_build_on_build(&mut self, src: &str, target: &str) {
        if src == target {
            return;
        }
        if let Some(folder) = self.profiles.folder_of(target).cloned() {
            self.add_build_to_folder(&folder.id, src);
            return;
        }
        self.open_folder_modal(vec![src.to_string(), target.to_string()]);
    }

    pub fn remove_build_from_folder(&mut self, folder_id: &str, build_id: &str) {
        if let Some(folder) = self.profiles.folder_mut(folder_id) {
            folder.builds.retain(|b| b != build_id);
        }
        self.save_profiles();
        self.toast("Сборка убрана из папки", ToastKind::Info);
    }

    pub fn delete_folder(&mut self, folder_id: &str) {
        self.profiles.folders.retain(|f| f.id != folder_id);
        self.folder_icon_textures.remove(folder_id);
        self.save_profiles();
        self.toast("Папка удалена, сборки возвращены в список", ToastKind::Info);
    }

    pub fn request_selected_skins(&mut self) {
        let names: Vec<String> = self
            .accounts
            .accounts
            .iter()
            .filter(|a| a.account_type == AccountType::ElyBy || a.use_ely_skin)
            .map(|a| a.username.clone())
            .collect();
        for n in names {
            self.request_skin(&n);
        }
    }

    pub fn start_microsoft_browser_login(&mut self) {
        if self.ms_busy {
            return;
        }
        if self.cfg.ms_client_id.trim().is_empty() {
            self.ms_show_setup = true;
            self.toast("Укажите Microsoft Client ID", ToastKind::Info);
            return;
        }
        self.ms_busy = true;
        self.ms_device_code = None;
        let cid = self.cfg.ms_client_id.clone();
        let tx = self.tx.clone();
        let tx_code = tx.clone();
        self.toast("Открываю браузер для входа в Microsoft...", ToastKind::Info);
        thread::spawn(move || {
            let res = authenticate_microsoft_browser(&cid, move |dc| {
                let _ = tx_code.send(BgEvent::MsDeviceCode(dc));
            });
            let _ = tx.send(BgEvent::MsLoginDone(res));
        });
    }

    pub fn start_java_download(&mut self, major: u32) {
        if self.java_dl_busy.is_some() {
            return;
        }
        self.java_dl_busy = Some(major);
        let tx = self.tx.clone();
        self.toast(format!("Скачивание Java {}...", major), ToastKind::Info);
        thread::spawn(move || {
            let res = download_and_install_java(major);
            let _ = tx.send(BgEvent::JavaDownloaded(major, res));
        });
    }

    pub fn start_pick_custom_java(&mut self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let picked = pick_java_file();
            let _ = tx.send(BgEvent::JavaPathPicked(picked));
        });
    }

    pub fn start_ely_browser_login(&mut self) {
        if self.ely_busy {
            return;
        }
        let cid = if self.cfg.ely_oauth_client_id.trim().is_empty() {
            "milwhy-launcher".to_string()
        } else {
            self.cfg.ely_oauth_client_id.trim().to_string()
        };
        let csec = self.cfg.ely_oauth_client_secret.clone();
        let port = self.cfg.ely_oauth_port;
        self.ely_busy = true;
        let tx = self.tx.clone();
        self.toast("Открываю браузер для входа в Ely.by...", ToastKind::Info);
        thread::spawn(move || {
            let res = authenticate_ely_browser(&cid, &csec, port);
            let _ = tx.send(BgEvent::ElyLogin(res));
        });
    }

    pub fn start_ely_login(&mut self, login: String, password: String, totp: String) {
        if self.ely_busy {
            return;
        }
        self.ely_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let totp_opt = if totp.trim().is_empty() {
                None
            } else {
                Some(totp.as_str())
            };
            let res = authenticate_ely(&login, &password, totp_opt);
            let _ = tx.send(BgEvent::ElyLogin(res));
        });
    }

    pub fn start_ely_refresh(&mut self, account: Account) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = refresh_ely_token(&account);
            let _ = tx.send(BgEvent::ElyRefresh(res));
        });
    }

    pub fn restore_milwhy_session(&mut self) {
        if self.milwhy_session_restoring {
            return;
        }
        let has_milwhy_acc = self
            .accounts
            .accounts
            .iter()
            .any(|a| a.account_type == AccountType::Milwhy);
        let has_saved_rt = milwhy_api::load_refresh_token().is_some();
        if !has_milwhy_acc && !has_saved_rt {
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        if api_url.trim().is_empty() {
            return;
        }
        if !has_saved_rt {
            return;
        }
        self.milwhy_session_restoring = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::restore_session(&api_url).map(|auth| {
                let acc = milwhy_api::user_to_account(&auth.user);
                (acc, auth.access_token, auth.refresh_token, auth.user)
            });
            let _ = tx.send(BgEvent::MilwhySessionRestored(res));
        });
    }

    pub fn start_milwhy_auth(&mut self, username: String, password: String, is_register: bool) {
        if self.milwhy_busy {
            return;
        }
        let u = username.trim().to_string();
        if u.is_empty() || password.is_empty() {
            self.toast("Введите логин и пароль", ToastKind::Error);
            return;
        }
        self.milwhy_busy = true;
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = if is_register {
                milwhy_api::register(&api_url, &u, &password)
            } else {
                milwhy_api::login(&api_url, &u, &password)
            }
            .map(|auth| {
                let acc = milwhy_api::user_to_account(&auth.user);
                (acc, auth.access_token, auth.refresh_token, auth.user)
            });
            let _ = tx.send(BgEvent::MilwhyAuthDone(res));
        });
    }

    fn drop_expired_milwhy_session(&mut self, error: &str) {
        if error == milwhy_api::SESSION_EXPIRED {
            self.milwhy_access_token = None;
            self.milwhy_user = None;
            self.milwhy_friends = FriendsResponse::default();
            self.incoming_builds.clear();
        }
    }

    fn sync_milwhy_textures(&self, uuid: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Err(e) = skin_server::sync_textures(&uuid, Duration::from_secs(60)) {
                let _ = tx.send(BgEvent::Log(format!(
                    "[MILWHY] Скин и плащ не обновлены: {}",
                    e
                )));
            }
        });
    }

    pub fn start_milwhy_logout(&mut self) {
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            milwhy_api::end_session(&api_url);
            let _ = tx.send(BgEvent::MilwhyLoggedOut);
        });
    }

    pub fn push_milwhy_presence(&mut self) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let in_game = self.running_child.is_some();
        let status = if in_game { "in_game" } else { "online" }.to_string();
        let mc_ver = self
            .running_version
            .clone()
            .or_else(|| self.cfg.selected_version.clone());
        let (is_pub, host_opt, port_opt, sname_opt) = if in_game && self.cfg.milwhy_share_server {
            if let Some((h, p)) = self.active_server.clone() {
                (true, Some(h.clone()), Some(p), Some(h))
            } else {
                (false, None, None, None)
            }
        } else {
            (false, None, None, None)
        };
        self.milwhy_presence_last_push = Some(Instant::now());
        thread::spawn(move || {
            let _ = milwhy_api::update_presence(
                &api_url,
                &status,
                is_pub,
                mc_ver.as_deref(),
                host_opt.as_deref(),
                port_opt,
                sname_opt.as_deref(),
            );
        });
    }

    pub fn refresh_milwhy_friends(&mut self) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        if self.milwhy_friends_busy {
            return;
        }
        self.milwhy_friends_busy = true;
        self.milwhy_friends_last_poll = Some(Instant::now());
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_friends(&api_url);
            let _ = tx.send(BgEvent::MilwhyFriendsLoaded(res));
        });
    }

    pub fn start_milwhy_friend_request(&mut self, username: String) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let u = username.trim().to_string();
        if u.is_empty() {
            self.toast("Введите ник друга", ToastKind::Error);
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::send_friend_request(&api_url, &u);
            let _ = tx.send(BgEvent::MilwhyFriendActionDone(res));
        });
    }

    pub fn start_milwhy_friend_accept(&mut self, req_id: i64) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::accept_friend_request(&api_url, req_id)
                .map(|_| "Заявка принята".to_string());
            let _ = tx.send(BgEvent::MilwhyFriendActionDone(res));
        });
    }

    pub fn start_milwhy_friend_reject(&mut self, req_id: i64) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::reject_friend_request(&api_url, req_id)
                .map(|_| "Заявка отклонена".to_string());
            let _ = tx.send(BgEvent::MilwhyFriendActionDone(res));
        });
    }

    pub fn start_milwhy_friend_delete(&mut self, friend_id: i64) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let api_url = crate::core::milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                milwhy_api::delete_friend(&api_url, friend_id).map(|_| "Друг удалён".to_string());
            let _ = tx.send(BgEvent::MilwhyFriendActionDone(res));
        });
    }

    pub fn connect_to_friend(&mut self, host: String, port: u16, mc_version: String) {
        self.active_server = Some((host.clone(), port));
        if self.running_child.is_some() {
            match milwhy_api::send_loopback_connect(self.ipc_port, &self.ipc_token, &host, port) {
                Ok(()) => {
                    self.toast(
                        format!("Отправлен переход на {}:{}", host, port),
                        ToastKind::Success,
                    );
                }
                Err(e) => {
                    self.toast(format!("Игра уже запущена ({})", e), ToastKind::Info);
                }
            }
            return;
        }
        let target_ver = if mc_version.trim().is_empty() {
            self.cfg
                .selected_version
                .clone()
                .unwrap_or_else(|| "1.21.4".to_string())
        } else {
            mc_version.trim().to_string()
        };
        self.cfg.selected_version = Some(target_ver.clone());
        self.save_cfg();
        self.pending_quick_connect = Some(QuickConnectTarget {
            host: host.clone(),
            port,
            mc_version: target_ver.clone(),
        });
        self.toast(
            format!("Подготовка {} -> {}:{}", target_ver, host, port),
            ToastKind::Info,
        );
        self.start_install_or_launch_inner(true);
    }

    pub fn open_loader_modal(&mut self, loader: ModLoader, game_version: String) {
        self.fabric_modal_open = true;
        self.fabric_modal_loader = loader;
        self.fabric_game_version = game_version.clone();
        self.fabric_custom_name = format!(
            "{} {}",
            match loader {
                ModLoader::Quilt => "Quilt",
                _ => "Fabric",
            },
            game_version
        );
        self.fabric_loaders.clear();
        self.fabric_selected_loader.clear();
        self.fabric_busy = true;
        self.fabric_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = match loader {
                ModLoader::Quilt => fetch_quilt_loaders_for_game(&game_version),
                _ => fetch_fabric_loaders_for_game(&game_version),
            };
            let _ = tx.send(BgEvent::LoaderVersionsLoaded(loader, game_version, res));
        });
    }

    pub fn run_fabric_install(&mut self) {
        if self.fabric_game_version.is_empty() || self.fabric_selected_loader.is_empty() {
            return;
        }
        self.fabric_busy = true;
        self.fabric_error = None;
        let game_dir = self.cfg.game_dir_path();
        let gv = self.fabric_game_version.clone();
        let lv = self.fabric_selected_loader.clone();
        let loader = self.fabric_modal_loader;
        let custom_name = self.fabric_custom_name.trim().to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let name_opt = if custom_name.is_empty() {
                None
            } else {
                Some(custom_name.as_str())
            };
            let res = match loader {
                ModLoader::Quilt => install_quilt_profile(&game_dir, &gv, &lv, name_opt)
                    .map(|id| (id, gv, ModLoader::Quilt)),
                _ => install_fabric_profile_named(&game_dir, &gv, &lv, name_opt)
                    .map(|id| (id, gv, ModLoader::Fabric)),
            };
            let _ = tx.send(BgEvent::ProfileCreated(res));
        });
    }

    pub fn start_install_or_launch(&mut self, launch_after: bool) {
        if launch_after && !self.cfg.suppress_perf_warning {
            if let Some(version_id) = self.cfg.selected_version.clone() {
                let report = analyze_launch_config(
                    &self.cfg,
                    &version_id,
                    &self.java_installs,
                    self.gamemode_ok,
                    self.total_ram_mb,
                );
                if report.has_issues() {
                    self.perf_dont_show_again = false;
                    self.perf_warning = Some(report);
                    return;
                }
            }
        }
        self.start_install_or_launch_inner(launch_after);
    }

    fn start_install_or_launch_inner(&mut self, launch_after: bool) {
        if self.task_busy || self.running_child.is_some() {
            return;
        }
        let Some(version_id) = self.cfg.selected_version.clone() else {
            self.toast("Сначала выберите версию игры!", ToastKind::Error);
            return;
        };
        let account = if launch_after {
            let Some(acc) = self.accounts.selected().cloned() else {
                self.page = Page::Accounts;
                self.toast("Добавьте или выберите аккаунт для игры!", ToastKind::Error);
                return;
            };
            Some(acc)
        } else {
            None
        };

        self.task_busy = true;
        self.task_label = if launch_after {
            format!("Подготовка {}...", version_id)
        } else {
            format!("Загрузка {}...", version_id)
        };
        self.cancel_flag = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel_flag);
        self.download_progress = Some(DownloadProgress {
            current_file: version_id.clone(),
            done: 0,
            total: 1,
            speed_bps: 0,
        });

        let cfg = self.cfg.clone();
        let profile_override = self.profiles.profiles.get(&version_id).cloned();
        let manifest = self.manifest.clone();
        let java_installs = self.java_installs.clone();
        let total_ram = self.total_ram_mb;
        let quick_connect = if launch_after {
            self.pending_quick_connect.take()
        } else {
            None
        };
        let ipc_port = self.ipc_port;
        let ipc_token = self.ipc_token.clone();
        let tx = self.tx.clone();
        let tx_prog = tx.clone();

        thread::spawn(move || {
            let game_dir = cfg.game_dir_path();
            let (child_json, parent_json) =
                match resolve_version_json(&game_dir, &version_id, manifest.as_ref()) {
                    Ok(pair) => pair,
                    Err(e) => {
                        let _ = tx.send(if launch_after {
                            BgEvent::LaunchReady(Err(e))
                        } else {
                            BgEvent::InstallDone(Err(e))
                        });
                        return;
                    }
                };

            if let Err(e) = ensure_version_files(
                &game_dir,
                &child_json,
                parent_json.as_ref(),
                cfg.verify_hashes,
                cfg.concurrent_downloads,
                &cancel,
                move |prog| {
                    let _ = tx_prog.send(BgEvent::Progress(prog));
                },
            ) {
                let _ = tx.send(if launch_after {
                    BgEvent::LaunchReady(Err(e))
                } else {
                    BgEvent::InstallDone(Err(e))
                });
                return;
            }

            if !launch_after {
                let _ = tx.send(BgEvent::InstallDone(Ok(version_id)));
                return;
            }

            let acc = account.unwrap();
            if cfg.uses_milwhy_skins(&acc) {
                let wait = if skin_server::is_cached(&acc.uuid) {
                    8
                } else {
                    60
                };
                let ready = skin_server::sync_textures(&acc.uuid, Duration::from_secs(wait))
                    .and(ensure_authlib_injector().map(|_| ()));
                if let Err(e) = ready {
                    let _ = tx.send(BgEvent::Log(format!(
                        "[MILWHY] Скин и плащ не обновлены: {}",
                        e
                    )));
                }
            }
            let cmd = build_launch_command(
                &cfg,
                &acc,
                &child_json,
                parent_json.as_ref(),
                &java_installs,
                total_ram,
                profile_override.as_ref(),
                quick_connect.as_ref(),
                Some((ipc_port, &ipc_token)),
            );
            let _ = tx.send(BgEvent::LaunchReady(cmd.map(|c| (c, version_id))));
        });
    }

    pub fn active_loader(&self) -> ModLoader {
        let id = self.cfg.selected_version.clone().unwrap_or_default();
        if let Some(ov) = self.profiles.profiles.get(&id) {
            return ov.loader();
        }
        ModLoader::detect(&id)
    }

    pub fn active_loader_version(&self) -> String {
        let Some(id) = self.cfg.selected_version.clone() else {
            return String::new();
        };
        let game_dir = self.cfg.game_dir_path();
        builds::detect_loader_version(&game_dir, &id, self.active_loader())
    }

    pub fn refresh_backups_list(&mut self) {
        let Some(id) = self.cfg.selected_version.clone() else {
            self.backups_list.clear();
            self.backup_worlds.clear();
            return;
        };
        self.backup_worlds = backups::list_worlds(&self.active_instance_dir());
        self.backups_list = backups::list_backups(&id);
        self.backup_target_for = id;
    }

    pub fn start_create_backup(&mut self, reason: &str) {
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        if self.backup_busy {
            return;
        }
        let dir = self.active_instance_dir();
        if !backups::instance_has_backup_content(&dir) {
            self.toast(
                "В сборке пока нет миров или конфигов для бэкапа",
                ToastKind::Info,
            );
            return;
        }
        self.backup_busy = true;
        let keep = self.cfg.backup_keep;
        let tx = self.tx.clone();
        let reason = reason.to_string();
        thread::spawn(move || {
            let res = backups::create_backup(&dir, &id, &reason, keep).map(|info| {
                format!(
                    "Бэкап создан: миров {}, {}",
                    info.worlds,
                    crate::core::storage::format_bytes(info.size_bytes)
                )
            });
            let _ = tx.send(BgEvent::BackupDone(res));
        });
    }

    pub fn start_restore_backup(&mut self, info: BackupInfo) {
        if self.backup_busy {
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        if info.build_id != id {
            self.toast("Этот бэкап относится к другой сборке", ToastKind::Error);
            return;
        }
        self.backup_busy = true;
        let dir = self.active_instance_dir();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let backup_dir = PathBuf::from(&info.path);
            let res = backups::restore_backup(&backup_dir, &dir)
                .map(|s| format!("Восстановлено: миров {}, файлов {}", s.worlds, s.files));
            let _ = tx.send(BgEvent::BackupDone(res));
        });
    }

    pub fn start_export_world(&mut self, world: String) {
        if self.backup_busy {
            return;
        }
        self.backup_busy = true;
        let dir = self.active_instance_dir();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = backups::export_world_archive(&dir, &world)
                .map(|p| format!("Мир экспортирован: {}", p.display()));
            let _ = tx.send(BgEvent::BackupDone(res));
        });
    }

    pub fn start_import_build_archive(&mut self) {
        if self.build_import_busy || self.task_busy {
            return;
        }
        let Some(path) = pick_archive_file() else {
            return;
        };
        self.build_import_busy = true;
        self.task_busy = true;
        self.task_label = "Импорт сборки...".to_string();
        let cfg = self.cfg.clone();
        let manifest = self.manifest.clone();
        let java = self
            .java_installs
            .first()
            .map(|j| j.path.clone())
            .unwrap_or_else(|| PathBuf::from("java"));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = (|| -> Result<BuildImportResult, String> {
                let meta = builds::inspect_pack(&path)?;
                let fallback = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Импорт сборки");
                let friendly = builds::sanitize_build_name(if meta.name.trim().is_empty() {
                    fallback
                } else {
                    &meta.name
                });
                let progress_tx = tx.clone();
                let _ = progress_tx.send(BgEvent::OpProgress(
                    "Создание профиля сборки...".to_string(),
                ));
                let id = builds::create_loader_profile(
                    &cfg.game_dir_path(),
                    &friendly,
                    &meta.mc_version,
                    meta.loader,
                    &meta.loader_version,
                    &java,
                    manifest.as_ref(),
                )?;
                let target = cfg.instance_dir(&id);
                let progress = |done: usize, total: usize, label: String| {
                    let _ = progress_tx.send(BgEvent::OpProgress(format!(
                        "Импорт {}/{}: {}",
                        done, total, label
                    )));
                };
                let applied = builds::apply_pack(&path, &meta, &target, &progress)?;
                Ok(BuildImportResult {
                    id,
                    name: friendly,
                    mc_version: meta.mc_version,
                    loader: meta.loader,
                    files: applied.files_downloaded,
                    overrides: applied.overrides_extracted,
                    skipped: applied.skipped,
                    warnings: applied.warnings,
                })
            })();
            let _ = tx.send(BgEvent::BuildImportDone(res));
        });
    }

    pub fn start_export_build(&mut self) {
        if self.task_busy || self.build_import_busy {
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        self.task_busy = true;
        self.task_label = "Экспорт сборки...".to_string();
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let loader_version = self.active_loader_version();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = builds::export_build_archive(&dir, &id, &mc, loader, &loader_version);
            let _ = tx.send(BgEvent::BuildExportDone(res));
        });
    }

    pub fn open_share_modal(&mut self) {
        self.share_modal_open = true;
        self.share_result = None;
        self.share_code_input.clear();
        self.refresh_milwhy_friends();
        self.refresh_incoming_builds();
    }

    fn apply_shared_info(
        cfg: &LauncherConfig,
        manifest: Option<&VersionManifest>,
        java: &Path,
        info: milwhy_api::SharedBuildInfo,
        tx: &Sender<BgEvent>,
    ) -> Result<String, String> {
        let payload: SharePayload = serde_json::from_value(info.build)
            .map_err(|_| "Сервер вернул сборку неизвестного формата".to_string())?;
        let loader = builds::loader_from_id(if info.loader.trim().is_empty() {
            &payload.loader
        } else {
            &info.loader
        });
        let mc = if info.mc_version.trim().is_empty() {
            payload.mc_version.clone()
        } else {
            info.mc_version.clone()
        };
        let name = builds::sanitize_build_name(if info.name.trim().is_empty() {
            &payload.name
        } else {
            &info.name
        });
        let id = builds::create_loader_profile(
            &cfg.game_dir_path(),
            &name,
            &mc,
            loader,
            &payload.loader_version,
            java,
            manifest,
        )?;
        let target = cfg.instance_dir(&id);
        let progress_tx = tx.clone();
        let progress = |done: usize, total: usize, label: String| {
            let _ = progress_tx.send(BgEvent::OpProgress(format!(
                "Сборка {}/{}: {}",
                done, total, label
            )));
        };
        let summary = builds::apply_share_payload(&target, &payload, loader, &mc, &progress)?;
        Ok(format!(
            "Сборка «{}» установлена: модов {}, конфигов {}",
            name, summary.projects_installed, summary.configs_written
        ))
    }

    pub fn refresh_incoming_builds(&mut self) {
        if self.milwhy_access_token.is_none() || self.incoming_builds_busy {
            return;
        }
        self.incoming_builds_busy = true;
        self.incoming_builds_last_refresh = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::fetch_incoming_builds(&api);
            let _ = tx.send(BgEvent::IncomingBuildsLoaded(res));
        });
    }

    pub fn start_send_current_build_to_friend(&mut self, friend_id: i64) {
        if self.share_busy {
            return;
        }
        if self.milwhy_access_token.is_none() {
            self.share_result = Some("Войдите в аккаунт Milwhy во вкладке «Друзья»".to_string());
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            self.share_result = Some("Выберите сборку для отправки".to_string());
            return;
        };
        self.share_busy = true;
        self.share_result = None;
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let loader_version = self.active_loader_version();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let payload = builds::build_share_payload(&dir, &id, &mc, loader, &loader_version);
            let value = serde_json::to_value(&payload).unwrap_or_default();
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::send_build_to_friend(
                &api,
                friend_id,
                &payload.name,
                &payload.mc_version,
                &loader_to_slug(loader),
                value,
            );
            let _ = tx.send(BgEvent::BuildShareSent(res));
        });
    }

    pub fn start_accept_incoming_build(&mut self, share_id: i64) {
        if self.incoming_builds_busy {
            return;
        }
        if self.milwhy_access_token.is_none() {
            self.toast("Войдите в аккаунт Milwhy", ToastKind::Error);
            return;
        }
        self.incoming_builds_busy = true;
        let cfg = self.cfg.clone();
        let manifest = self.manifest.clone();
        let java = self
            .java_installs
            .first()
            .map(|j| j.path.clone())
            .unwrap_or_else(|| PathBuf::from("java"));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = (|| -> Result<String, String> {
                let info = milwhy_api::accept_incoming_build(&api, share_id)?;
                Self::apply_shared_info(&cfg, manifest.as_ref(), &java, info, &tx)
            })();
            let _ = tx.send(BgEvent::BuildShareAcceptDone(res));
        });
    }

    pub fn start_decline_incoming_build(&mut self, share_id: i64) {
        if self.incoming_builds_busy {
            return;
        }
        if self.milwhy_access_token.is_none() {
            self.toast("Войдите в аккаунт Milwhy", ToastKind::Error);
            return;
        }
        self.incoming_builds_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::decline_incoming_build(&api, share_id)
                .map(|_| "Предложение сборки отклонено".to_string());
            let _ = tx.send(BgEvent::BuildShareDeclineDone(res));
        });
    }

    pub fn start_share_current_build(&mut self, code_only: bool) {
        if self.share_busy {
            return;
        }
        if self.milwhy_access_token.is_none() {
            self.share_result = Some("Войдите в аккаунт Milwhy во вкладке «Друзья»".to_string());
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        if !code_only {
            self.share_busy = true;
            self.share_result = None;
            let dir = self.active_instance_dir();
            let mc = self.active_mc_version();
            let loader = self.active_loader();
            let loader_version = self.active_loader_version();
            let tx = self.tx.clone();
            thread::spawn(move || {
                let payload = builds::build_share_payload(&dir, &id, &mc, loader, &loader_version);
                let value = serde_json::to_value(&payload).unwrap_or_default();
                let api = crate::core::milwhy_api::MILWHY_API_URL;
                let res = milwhy_api::share_build(
                    &api,
                    &payload.name,
                    &payload.mc_version,
                    &loader_to_slug(loader),
                    value,
                )
                .map(|c| format!("Код сборки: {} | ссылка: {}", c.code, c.url));
                let _ = tx.send(BgEvent::ShareDone(res));
            });
        } else {
            let code = self.share_code_input.trim().to_uppercase();
            if code.is_empty() {
                self.share_result = Some("Введите код сборки".to_string());
                return;
            }
            self.share_busy = true;
            self.share_result = None;
            let cfg = self.cfg.clone();
            let manifest = self.manifest.clone();
            let java = self
                .java_installs
                .first()
                .map(|j| j.path.clone())
                .unwrap_or_else(|| PathBuf::from("java"));
            let tx = self.tx.clone();
            thread::spawn(move || {
                let res = (|| -> Result<String, String> {
                    let api = crate::core::milwhy_api::MILWHY_API_URL;
                    let info = milwhy_api::fetch_shared_build(&api, &code)?;
                    Self::apply_shared_info(&cfg, manifest.as_ref(), &java, info, &tx)
                })();
                let _ = tx.send(BgEvent::ShareApplied(res));
            });
        }
    }

    pub fn open_history_modal(&mut self) {
        self.history_modal_open = true;
        self.start_load_history();
    }

    pub fn start_load_history(&mut self) {
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        self.history_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let root = builds::history_root().join(backups::safe_component(&id));
            let mut items = Vec::new();
            if let Ok(entries) = std::fs::read_dir(&root) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("zip") {
                        continue;
                    }
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let created = entry
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    items.push(BuildHistoryEntry {
                        id: stem.clone(),
                        created_at: created,
                        label: format!("Снимок {}", stem),
                        archive_path: path.to_string_lossy().to_string(),
                        summary: "Моды, конфиги, ресурспаки, шейдеры".to_string(),
                    });
                }
            }
            items.sort_by(|a, b| b.id.cmp(&a.id));
            let _ = tx.send(BgEvent::HistoryLoaded(Ok(items)));
        });
    }

    pub fn start_create_snapshot(&mut self) {
        if self.history_busy {
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        let dir = self.active_instance_dir();
        self.history_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = builds::create_snapshot(&dir, &id)
                .map(|(_, path)| format!("Снимок сборки создан: {}", path));
            let _ = tx.send(BgEvent::SnapshotDone(res));
        });
    }

    pub fn start_rollback_snapshot(&mut self, entry: BuildHistoryEntry) {
        if self.history_busy {
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        let dir = self.active_instance_dir();
        let keep = self.cfg.backup_keep;
        let backup_before = self.cfg.backup_before_updates;
        self.history_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = (|| -> Result<String, String> {
                if backup_before && backups::instance_has_backup_content(&dir) {
                    backups::create_backup(&dir, &id, "Перед откатом сборки", keep)?;
                }
                let n = builds::restore_snapshot(Path::new(&entry.archive_path), &dir)?;
                Ok(format!("Сборка откатана к {} (файлов: {})", entry.label, n))
            })();
            let _ = tx.send(BgEvent::RollbackDone(res));
        });
    }

    pub fn open_migration_modal(&mut self) {
        self.migration_modal_open = true;
        self.migration_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = Ok(migration::scan_instances());
            let _ = tx.send(BgEvent::MigrationScanned(res));
        });
    }

    pub fn start_import_migration(&mut self, inst: MigrationInstance) {
        if self.migration_busy || self.task_busy {
            return;
        }
        self.migration_busy = true;
        self.task_busy = true;
        self.task_label = format!("Миграция {}...", inst.name);
        let cfg = self.cfg.clone();
        let manifest = self.manifest.clone();
        let java = self
            .java_installs
            .first()
            .map(|j| j.path.clone())
            .unwrap_or_else(|| PathBuf::from("java"));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress = |done: usize, total: usize, label: String| {
                let _ = progress_tx.send(BgEvent::OpProgress(format!(
                    "Миграция {}/{}: {}",
                    done, total, label
                )));
            };
            let separate = matches!(
                cfg.separate_dir,
                crate::models::config::SeparateDirMode::Version
            );
            let res = migration::import_instance(
                &inst,
                &cfg.game_dir_path(),
                &inst.name,
                &java,
                manifest.as_ref(),
                separate,
                &progress,
            );
            let _ = tx.send(BgEvent::MigrationDone(res));
        });
    }

    pub fn start_mod_audit(&mut self) {
        if self.mods_tool_busy {
            return;
        }
        self.mods_tool_busy = true;
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = Ok(mod_health::audit_instance(&dir, &mc, loader));
            let _ = tx.send(BgEvent::ModAuditDone(res));
        });
    }

    pub fn start_install_missing_deps(&mut self) {
        let Some(report) = self.mod_audit.clone() else {
            return;
        };
        if self.mods_tool_busy {
            return;
        }
        self.mods_tool_busy = true;
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = mod_health::install_missing_dependencies(&dir, &mc, loader, &report);
            let _ = tx.send(BgEvent::ModDepsDone(res));
        });
    }

    pub fn start_check_mod_updates(&mut self) {
        if self.mods_tool_busy {
            return;
        }
        self.mods_tool_busy = true;
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress = |done: usize, total: usize, label: String| {
                let _ = progress_tx.send(BgEvent::OpProgress(format!(
                    "Проверка обновлений {}/{}: {}",
                    done, total, label
                )));
            };
            let res = Ok(mod_health::check_mod_updates(&dir, &mc, loader, &progress));
            let _ = tx.send(BgEvent::ModUpdatesChecked(res));
        });
    }

    pub fn start_update_all_mods(&mut self) {
        if self.mods_tool_busy {
            return;
        }
        let Some(id) = self.cfg.selected_version.clone() else {
            return;
        };
        self.mods_tool_busy = true;
        self.task_busy = true;
        self.task_label = "Обновление модов...".to_string();
        let dir = self.active_instance_dir();
        let mc = self.active_mc_version();
        let loader = self.active_loader();
        let keep = self.cfg.backup_keep;
        let backup_before = self.cfg.backup_before_updates;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress = |done: usize, total: usize, label: String| {
                let _ = progress_tx.send(BgEvent::OpProgress(format!(
                    "Обновление {}/{}: {}",
                    done, total, label
                )));
            };
            let res = (|| -> Result<ApplyUpdatesResult, String> {
                let report = mod_health::check_mod_updates(&dir, &mc, loader, &progress);
                if report.updates.is_empty() {
                    return Ok(ApplyUpdatesResult {
                        updated: 0,
                        failed: 0,
                        messages: vec!["Обновлений нет".to_string()],
                    });
                }
                if backup_before && backups::instance_has_backup_content(&dir) {
                    let _ = backups::create_backup(&dir, &id, "Перед обновлением модов", keep);
                }
                Ok(mod_health::apply_mod_updates(
                    &dir,
                    &report.updates,
                    &progress,
                ))
            })();
            let _ = tx.send(BgEvent::ModUpdatesApplied(res));
        });
    }

    pub fn start_migrate_build_version(
        &mut self,
        build_id: String,
        target_mc: String,
        update_mods: bool,
    ) {
        if self.migrate_busy || self.mods_tool_busy {
            return;
        }
        let target_mc = target_mc.trim().to_string();
        if target_mc.is_empty() {
            self.toast("Выберите версию Minecraft", ToastKind::Error);
            return;
        }
        let from_mc = self
            .profile_for(&build_id)
            .map(|o| o.infer_mc_version())
            .unwrap_or_else(|| infer_mc_from_id(&build_id));
        let loader = self
            .profile_for(&build_id)
            .map(|o| o.loader())
            .unwrap_or_else(|| ModLoader::detect(&build_id));
        let game_dir = self.cfg.game_dir_path();
        let instance_dir = self
            .profile_for(&build_id)
            .and_then(|ov| ov.custom_game_dir.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map(|s| std::path::PathBuf::from(s.trim()))
            .unwrap_or_else(|| self.cfg.instance_dir(&build_id));
        let manifest = self.manifest.clone();
        let java_bin = self
            .java_installs
            .first()
            .map(|j| j.path.clone())
            .unwrap_or_else(|| std::path::PathBuf::from("java"));
        let keep_snap = self.cfg.backup_keep.max(3) as usize;

        self.migrate_busy = true;
        self.mods_tool_busy = true;
        self.task_busy = true;
        self.task_label = if update_mods {
            format!("Обновление сборки и модов под {}...", target_mc)
        } else {
            format!("Смена версии сборки на {}...", target_mc)
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress = |done: usize, total: usize, label: String| {
                let _ = progress_tx.send(BgEvent::OpProgress(format!(
                    "Обновление модов {}/{}: {}",
                    done, total, label
                )));
            };
            let res = (|| -> Result<BuildVersionMigrateReport, String> {
                let mut snapshot_created = false;
                if update_mods && instance_dir.join("mods").is_dir() {
                    if builds::create_snapshot(&instance_dir, &build_id).is_ok() {
                        builds::prune_snapshots_in(
                            &builds::history_root(),
                            &build_id,
                            keep_snap,
                        );
                        snapshot_created = true;
                    }
                }
                let _ = tx.send(BgEvent::OpProgress(format!(
                    "Обновление профиля загрузчика под {}...",
                    target_mc
                )));
                builds::create_loader_profile(
                    &game_dir,
                    &build_id,
                    &target_mc,
                    loader,
                    "",
                    &java_bin,
                    manifest.as_ref(),
                )?;
                let report = if update_mods && loader != ModLoader::Vanilla {
                    mod_health::migrate_mods_to_version(
                        &instance_dir,
                        &build_id,
                        &from_mc,
                        &target_mc,
                        loader,
                        snapshot_created,
                        &progress,
                    )
                } else {
                    BuildVersionMigrateReport {
                        build_id: build_id.clone(),
                        from_mc,
                        to_mc: target_mc,
                        loader: builds::loader_id(loader).to_string(),
                        updated: Vec::new(),
                        missing: Vec::new(),
                        untracked: Vec::new(),
                        snapshot_created,
                    }
                };
                Ok(report)
            })();
            let _ = tx.send(BgEvent::BuildVersionMigrated(res));
        });
    }

    pub fn start_analyze_crash(&mut self) {
        let dir = self.active_instance_dir();
        let analysis = mod_health::analyze_crash(&dir);
        self.mod_crash = Some(analysis);
    }

    pub fn start_safe_mode(&mut self, launch: bool) {
        let dir = self.active_instance_dir();
        match mod_health::disable_all_mods(&dir) {
            Ok(n) => {
                self.safe_mode_active = true;
                self.toast(
                    format!("Безопасный режим: отключено модов {}", n),
                    ToastKind::Info,
                );
                self.refresh_mods_cache();
                if launch {
                    self.start_install_or_launch_inner(true);
                }
            }
            Err(e) => self.toast(e, ToastKind::Error),
        }
    }

    pub fn restore_safe_mode(&mut self) {
        let dir = self.active_instance_dir();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                mod_health::restore_safe_mode_mods(&dir).map(|n| format!("Моды возвращены: {}", n));
            let _ = tx.send(BgEvent::SafeModeDone(res));
        });
    }

    pub fn start_ping_favorites(&mut self) {
        if self.server_ping_busy {
            return;
        }
        self.server_ping_busy = true;
        let favs = self.cfg.favorite_servers.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = servers::ping_favorites(&favs);
            let _ = tx.send(BgEvent::ServerStatuses(res));
        });
    }

    pub fn refresh_server_invites(&mut self) {
        if self.milwhy_access_token.is_none() || self.invites_busy {
            return;
        }
        self.invites_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::fetch_server_invites(&api);
            let _ = tx.send(BgEvent::InvitesLoaded(res));
        });
    }

    pub fn start_send_server_invite(
        &mut self,
        friend_id: i64,
        host: String,
        port: u16,
        name: String,
        mc: String,
    ) {
        if self.milwhy_access_token.is_none() {
            self.toast("Войдите в аккаунт Milwhy", ToastKind::Error);
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::send_server_invite(&api, friend_id, &host, port, &name, &mc);
            let _ = tx.send(BgEvent::InviteActionDone(res));
        });
    }

    pub fn start_delete_server_invite(&mut self, invite_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::delete_server_invite(&api, invite_id)
                .map(|_| "Приглашение удалено".to_string());
            let _ = tx.send(BgEvent::InviteActionDone(res));
        });
    }

    pub fn request_remote_avatar_url(&mut self, username: &str, url: Option<&str>) {
        let Some(url) = url.filter(|u| u.starts_with("https://")) else {
            return;
        };
        let cache_key = format!("av:{}", url);
        if self.requested_remote_media.contains_key(&cache_key) {
            return;
        }
        self.requested_remote_media.insert(cache_key, true);
        let name = username.to_string();
        let url = url.to_string();
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = milwhy_api::fetch_profile_image(&api_url, &url)
                .ok()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| image.to_rgba8())
                .and_then(|image| {
                    let (width, height) = image.dimensions();
                    (width > 0 && height > 0 && width <= 2048 && height <= 2048)
                        .then(|| (width as usize, height as usize, image.into_raw()))
                });
            if let Some((width, height, rgba)) = result {
                let _ = tx.send(BgEvent::RemoteAvatarLoaded(name, width, height, rgba));
            }
        });
    }

    pub fn request_remote_cover_url(&mut self, username: &str, url: Option<&str>) {
        let Some(url) = url.filter(|u| u.starts_with("https://")) else {
            return;
        };
        let cache_key = format!("cov:{}", url);
        if self.requested_remote_media.contains_key(&cache_key) {
            return;
        }
        self.requested_remote_media.insert(cache_key, true);
        let name = username.to_string();
        let url = url.to_string();
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = milwhy_api::fetch_profile_image(&api_url, &url)
                .ok()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| image.to_rgba8())
                .and_then(|image| {
                    let (width, height) = image.dimensions();
                    (width > 0 && height > 0 && width <= 4096 && height <= 4096)
                        .then(|| (width as usize, height as usize, image.into_raw()))
                });
            if let Some((width, height, rgba)) = result {
                let _ = tx.send(BgEvent::RemoteCoverLoaded(name, width, height, rgba));
            }
        });
    }

    pub fn open_feed_profile(&mut self, username: String) {
        let clean = username.trim().to_string();
        if clean.is_empty() {
            return;
        }
        self.page = Page::Feed;
        self.feed_tab = FeedTab::Profiles;
        self.feed_target = clean;
        self.feed_error = None;
        self.load_feed_profile();
    }

    pub fn request_showcase_image(&mut self, url: Option<&str>) {
        let Some(url) = url.filter(|u| u.starts_with("https://")) else {
            return;
        };
        if self.showcase_textures.contains_key(url)
            || self.requested_remote_media.contains_key(&format!("sc:{}", url))
        {
            return;
        }
        self.requested_remote_media
            .insert(format!("sc:{}", url), true);
        let key = url.to_string();
        let api_url = milwhy_api::MILWHY_API_URL.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = milwhy_api::fetch_profile_image(&api_url, &key)
                .ok()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|image| image.to_rgba8())
                .and_then(|image| {
                    let (w, h) = image.dimensions();
                    (w > 0 && h > 0 && w <= 2048 && h <= 2048)
                        .then(|| (w as usize, h as usize, image.into_raw()))
                });
            if let Some((w, h, rgba)) = result {
                let _ = tx.send(BgEvent::ShowcaseImageLoaded(key, w, h, rgba));
            }
        });
    }

    pub fn refresh_showcase(&mut self) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        self.showcase_busy = true;
        self.showcase_error = None;
        let sort = self.showcase_sort.clone();
        let q = self.showcase_search.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = milwhy_api::MILWHY_API_URL;
            let list_res = milwhy_api::fetch_showcase_builds(api, &sort, &q, "");
            let quota_res = milwhy_api::fetch_showcase_quota(api);
            let _ = tx.send(BgEvent::ShowcaseListLoaded(list_res));
            let _ = tx.send(BgEvent::ShowcaseQuotaLoaded(quota_res));
        });
    }

    pub fn open_showcase_detail(&mut self, code: String) {
        let clean = code.trim().to_uppercase();
        if clean.is_empty() {
            return;
        }
        self.page = Page::Feed;
        self.feed_tab = FeedTab::Builds;
        self.showcase_detail_busy = true;
        self.showcase_comment_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_showcase_detail(milwhy_api::MILWHY_API_URL, &clean);
            let _ = tx.send(BgEvent::ShowcaseDetailLoaded(res));
        });
    }

    pub fn start_publish_showcase(&mut self) {
        if self.showcase_publish.busy {
            return;
        }
        if self.milwhy_access_token.is_none() {
            self.showcase_publish.error = Some("Войдите в аккаунт Milwhy".to_string());
            return;
        }
        let bid = self.showcase_publish.source_build_id.trim().to_string();
        if bid.is_empty() {
            self.showcase_publish.error = Some("Выберите сборку".to_string());
            return;
        }
        let name = self.showcase_publish.name.trim().to_string();
        if name.chars().count() < 2 {
            self.showcase_publish.error =
                Some("Введите название сборки (минимум 2 символа)".to_string());
            return;
        }
        let summary = self.showcase_publish.summary.trim().to_string();
        let description = self.showcase_publish.description.trim().to_string();
        let inst_dir = self
            .profile_for(&bid)
            .and_then(|o| o.custom_game_dir.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map(|s| PathBuf::from(s.trim()))
            .unwrap_or_else(|| self.cfg.instance_dir(&bid));
        let mc = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.infer_mc_version()
        } else {
            infer_mc_from_id(&bid)
        };
        let loader = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.loader()
        } else {
            ModLoader::detect(&bid)
        };
        let loader_ver = builds::detect_loader_version(&self.cfg.game_dir_path(), &bid, loader);
        let avatar_path = self.showcase_publish.avatar_path.clone();
        let banner_path = self.showcase_publish.banner_path.clone();
        let gallery_paths = self.showcase_publish.gallery_paths.clone();

        self.showcase_publish.busy = true;
        self.showcase_publish.missing_mods.clear();
        self.showcase_publish.error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = milwhy_api::MILWHY_API_URL;
            let payload = match mod_health::prepare_verified_share_payload(
                &inst_dir,
                &name,
                &mc,
                loader,
                &loader_ver,
                &|_, _, _| {},
            ) {
                Ok(p) => p,
                Err(missing) => {
                    let msg = "Этих модов нету на Modrinth и CurseForge, удалите их со сборки чтобы продолжить.".to_string();
                    let _ = tx.send(BgEvent::ShowcasePublished(Err((missing, msg))));
                    return;
                }
            };
            let val = serde_json::to_value(&payload).unwrap_or_default();
            let mut created = match milwhy_api::publish_showcase_build(
                api,
                &name,
                &summary,
                &description,
                &mc,
                &loader_to_slug(loader),
                &loader_ver,
                val,
            ) {
                Ok(b) => b,
                Err(e) => {
                    let _ = tx.send(BgEvent::ShowcasePublished(Err((Vec::new(), e))));
                    return;
                }
            };
            if let Some(p) = avatar_path {
                if let Ok(bytes) = std::fs::read(&p) {
                    let fname = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "avatar.png".to_string());
                    if let Ok(updated) =
                        milwhy_api::upload_showcase_media(api, &created.code, "avatar", &fname, &bytes)
                    {
                        created = updated;
                    }
                }
            }
            if let Some(p) = banner_path {
                if let Ok(bytes) = std::fs::read(&p) {
                    let fname = p
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "banner.png".to_string());
                    if let Ok(updated) =
                        milwhy_api::upload_showcase_media(api, &created.code, "banner", &fname, &bytes)
                    {
                        created = updated;
                    }
                }
            }
            for gp in gallery_paths.into_iter().take(6) {
                if let Ok(bytes) = std::fs::read(&gp) {
                    let fname = gp
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "screen.png".to_string());
                    if let Ok(updated) =
                        milwhy_api::upload_showcase_media(api, &created.code, "gallery", &fname, &bytes)
                    {
                        created = updated;
                    }
                }
            }
            let _ = tx.send(BgEvent::ShowcasePublished(Ok(created)));
        });
    }

    pub fn start_showcase_install(&mut self, raw_code_or_url: String) {
        let trimmed = raw_code_or_url.trim();
        let code = if let Some(idx) = trimmed.find("code=") {
            trimmed[idx + 5..]
                .split('&')
                .next()
                .unwrap_or("")
                .trim()
                .to_uppercase()
        } else {
            trimmed.to_uppercase()
        };
        if code.is_empty() {
            self.toast("Введите код или ссылку сборки", ToastKind::Error);
            return;
        }
        if self.share_busy {
            return;
        }
        self.share_busy = true;
        self.toast(format!("Установка сборки {}...", code), ToastKind::Info);
        let cfg = self.cfg.clone();
        let manifest = self.manifest.clone();
        let java = self
            .java_installs
            .first()
            .map(|j| j.path.clone())
            .unwrap_or_else(|| PathBuf::from("java"));
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = (|| -> Result<String, String> {
                let info = milwhy_api::install_showcase_build(milwhy_api::MILWHY_API_URL, &code)?;
                Self::apply_shared_info(&cfg, manifest.as_ref(), &java, info, &tx)
            })();
            let _ = tx.send(BgEvent::ShareApplied(res));
        });
    }

    pub fn start_showcase_like(&mut self, code: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::toggle_showcase_like(milwhy_api::MILWHY_API_URL, &code);
            let _ = tx.send(BgEvent::ShowcaseLikeToggled(code, res));
        });
    }

    pub fn start_showcase_follow(&mut self, username: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::toggle_follow_user(milwhy_api::MILWHY_API_URL, &username);
            let _ = tx.send(BgEvent::ShowcaseFollowToggled(username, res));
        });
    }

    pub fn start_showcase_comment(&mut self, code: String) {
        let text = self.showcase_comment_input.trim().to_string();
        if text.is_empty() || self.showcase_comment_busy {
            return;
        }
        self.showcase_comment_busy = true;
        self.showcase_comment_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::add_showcase_comment(milwhy_api::MILWHY_API_URL, &code, &text);
            let _ = tx.send(BgEvent::ShowcaseCommentsUpdated(code, res));
        });
    }

    pub fn start_showcase_delete_comment(&mut self, code: String, comment_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                milwhy_api::delete_showcase_comment(milwhy_api::MILWHY_API_URL, &code, comment_id);
            let _ = tx.send(BgEvent::ShowcaseCommentsUpdated(code, res));
        });
    }

    pub fn start_showcase_moderate_comment(&mut self, code: String, comment_id: i64, action: &str) {
        let act = action.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::moderate_showcase_comment(
                milwhy_api::MILWHY_API_URL,
                &code,
                comment_id,
                &act,
            );
            let _ = tx.send(BgEvent::ShowcaseCommentsUpdated(code, res));
        });
    }

    pub fn start_showcase_upload_media(&mut self, code: String, kind: &str) {
        let Some(path) = pick_image_file() else {
            return;
        };
        let Ok(bytes) = std::fs::read(&path) else {
            self.toast("Не удалось прочитать файл", ToastKind::Error);
            return;
        };
        let fname = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "image.png".to_string());
        let kind_s = kind.to_string();
        self.showcase_detail_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::upload_showcase_media(
                milwhy_api::MILWHY_API_URL,
                &code,
                &kind_s,
                &fname,
                &bytes,
            );
            let _ = tx.send(BgEvent::ShowcaseUpdated(res));
        });
    }

    pub fn start_showcase_delete_image(&mut self, code: String, image_id: i64) {
        self.showcase_detail_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res =
                milwhy_api::delete_showcase_image(milwhy_api::MILWHY_API_URL, &code, image_id);
            let _ = tx.send(BgEvent::ShowcaseUpdated(res));
        });
    }

    pub fn start_showcase_save_edit(&mut self) {
        if self.showcase_edit.busy {
            return;
        }
        let code = self.showcase_edit.code.clone();
        let name = self.showcase_edit.name.trim().to_string();
        let summary = self.showcase_edit.summary.trim().to_string();
        let description = self.showcase_edit.description.trim().to_string();
        self.showcase_edit.busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::update_showcase_build(
                milwhy_api::MILWHY_API_URL,
                &code,
                &name,
                &summary,
                &description,
            );
            let _ = tx.send(BgEvent::ShowcaseUpdated(res));
        });
    }

    pub fn start_showcase_delete_build(&mut self, code: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::delete_showcase_build(milwhy_api::MILWHY_API_URL, &code);
            let _ = tx.send(BgEvent::ShowcaseDeleted(code, res));
        });
    }

    pub fn refresh_activity_feed(&mut self) {
        if self.milwhy_access_token.is_none() || self.activity_busy {
            return;
        }
        self.activity_busy = true;
        self.activity_error = None;
        let kind = self.activity_filter.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_activity_feed(milwhy_api::MILWHY_API_URL, &kind);
            let _ = tx.send(BgEvent::ActivityFeedLoaded(res));
        });
    }

    pub fn any_notif_enabled(&self) -> bool {
        self.cfg.notify_friend_in_game
            || self.cfg.notify_server_invite
            || self.cfg.notify_build_updated
            || self.cfg.notify_friend_coop_started
    }

    pub fn set_all_notifs(&mut self, enabled: bool) {
        self.cfg.notify_friend_in_game = enabled;
        self.cfg.notify_server_invite = enabled;
        self.cfg.notify_build_updated = enabled;
        self.cfg.notify_friend_coop_started = enabled;
        self.save_cfg();
    }

    pub fn is_page_hidden(&self, page: Page) -> bool {
        if page == Page::Settings {
            return false;
        }
        self.cfg
            .hidden_pages
            .iter()
            .any(|s| s.eq_ignore_ascii_case(page.slug()))
    }

    pub fn toggle_page_hidden(&mut self, page: Page) {
        if page == Page::Settings {
            return;
        }
        let slug = page.slug().to_string();
        if let Some(pos) = self
            .cfg
            .hidden_pages
            .iter()
            .position(|s| s.eq_ignore_ascii_case(&slug))
        {
            self.cfg.hidden_pages.remove(pos);
        } else {
            self.cfg.hidden_pages.push(slug);
            if self.page == page {
                self.page = Page::Settings;
            }
        }
        self.save_cfg();
    }

    // --- Direct Messages ---
    pub fn refresh_dm_conversations(&mut self) {
        if self.milwhy_access_token.is_none() || self.dm_busy {
            return;
        }
        self.dm_busy = true;
        self.dm_last_poll = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_dm_conversations(milwhy_api::MILWHY_API_URL);
            let _ = tx.send(BgEvent::DmConvsLoaded(res));
        });
    }

    pub fn open_dm_peer(&mut self, username: String) {
        let clean = username.trim().to_string();
        if clean.is_empty() || self.milwhy_access_token.is_none() {
            return;
        }
        self.page = Page::Feed;
        self.feed_tab = FeedTab::Messages;
        self.dm_active_peer = clean.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_dm_thread(milwhy_api::MILWHY_API_URL, &clean);
            let _ = tx.send(BgEvent::DmThreadLoaded(clean, res));
        });
    }

    pub fn send_dm(&mut self) {
        let peer = self.dm_active_peer.trim().to_string();
        let text = self.dm_input.trim().to_string();
        if peer.is_empty() || text.is_empty() || self.dm_send_busy {
            return;
        }
        self.dm_send_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::send_dm_message(milwhy_api::MILWHY_API_URL, &peer, &text);
            let _ = tx.send(BgEvent::DmThreadLoaded(peer, res));
        });
    }

    pub fn delete_dm(&mut self, msg_id: i64) {
        let peer = self.dm_active_peer.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::delete_dm_message(milwhy_api::MILWHY_API_URL, msg_id);
            let _ = tx.send(BgEvent::DmDeleted(peer, res));
        });
    }

    // --- Game Lobbies ---
    pub fn refresh_lobbies(&mut self) {
        if self.milwhy_access_token.is_none() || self.lobbies_busy {
            return;
        }
        self.lobbies_busy = true;
        self.lobbies_last_poll = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_lobbies(milwhy_api::MILWHY_API_URL);
            let _ = tx.send(BgEvent::LobbiesLoaded(res));
        });
    }

    pub fn start_create_lobby(&mut self) {
        let name = self.lobby_new_name.trim().to_string();
        if name.chars().count() < 2 {
            self.toast("Введите название комнаты (от 2 символов)", ToastKind::Error);
            return;
        }
        let mc = self.active_mc_version();
        let loader = loader_to_slug(self.active_loader());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::create_lobby(milwhy_api::MILWHY_API_URL, &name, &mc, &loader);
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
        self.lobby_new_name.clear();
    }

    pub fn start_invite_lobby(&mut self, lobby_id: i64, username: String) {
        let clean = username.trim().to_string();
        if clean.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::invite_to_lobby(milwhy_api::MILWHY_API_URL, lobby_id, &clean);
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
    }

    pub fn start_lobby_ready(&mut self, lobby_id: i64, ready: bool) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::set_lobby_ready(milwhy_api::MILWHY_API_URL, lobby_id, ready);
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
    }

    pub fn start_add_lobby_server(&mut self, lobby_id: i64, name: String, host: String) {
        if host.trim().is_empty() {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::add_lobby_server(
                milwhy_api::MILWHY_API_URL,
                lobby_id,
                name.trim(),
                host.trim(),
            );
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
    }

    pub fn start_vote_lobby_server(&mut self, lobby_id: i64, server_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::vote_lobby_server(milwhy_api::MILWHY_API_URL, lobby_id, server_id);
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
    }

    pub fn start_lobby_status(&mut self, lobby_id: i64, status: &str) {
        let st = status.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::set_lobby_status(milwhy_api::MILWHY_API_URL, lobby_id, &st);
            let _ = tx.send(BgEvent::LobbyUpdated(res));
        });
    }

    pub fn start_leave_lobby(&mut self, lobby_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::delete_or_leave_lobby(milwhy_api::MILWHY_API_URL, lobby_id);
            let _ = tx.send(BgEvent::LobbyRemoved(lobby_id, res));
        });
    }

    // --- Community Themes ---
    pub fn refresh_themes(&mut self) {
        if self.milwhy_access_token.is_none() || self.themes_busy {
            return;
        }
        self.themes_busy = true;
        self.themes_error = None;
        let sort = self.themes_sort.clone();
        let q = self.themes_search.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = milwhy_api::MILWHY_API_URL;
            let lr = milwhy_api::fetch_themes(api, &sort, &q);
            let qr = milwhy_api::fetch_theme_quota(api);
            let _ = tx.send(BgEvent::ThemesLoaded(lr));
            let _ = tx.send(BgEvent::ThemeQuotaLoaded(qr));
        });
    }

    pub fn open_theme_detail(&mut self, theme_id: i64) {
        self.theme_comment_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_theme_detail(milwhy_api::MILWHY_API_URL, theme_id);
            let _ = tx.send(BgEvent::ThemeDetailLoaded(res));
        });
    }

    pub fn start_publish_theme(&mut self) {
        if self.theme_publish.busy {
            return;
        }
        let name = self.theme_publish.name.trim().to_string();
        if name.chars().count() < 2 {
            self.theme_publish.error = Some("Введите название темы (от 2 символов)".to_string());
            return;
        }
        let desc = self.theme_publish.description.trim().to_string();
        let mut ct = self.cfg.custom_theme.clone();
        ct.enabled = true;
        let val = serde_json::to_value(&ct).unwrap_or_default();
        self.theme_publish.busy = true;
        self.theme_publish.error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::publish_theme(milwhy_api::MILWHY_API_URL, &name, &desc, val);
            let _ = tx.send(BgEvent::ThemePublished(res));
        });
    }

    pub fn start_install_theme(&mut self, theme_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::install_theme(milwhy_api::MILWHY_API_URL, theme_id);
            let _ = tx.send(BgEvent::ThemeInstalled(res));
        });
    }

    pub fn start_rate_theme(&mut self, theme_id: i64, rating: u8) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::rate_theme(milwhy_api::MILWHY_API_URL, theme_id, rating);
            let _ = tx.send(BgEvent::ThemeRated(theme_id, res));
        });
    }

    pub fn start_delete_theme(&mut self, theme_id: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::delete_theme(milwhy_api::MILWHY_API_URL, theme_id);
            let _ = tx.send(BgEvent::ThemeDeleted(theme_id, res));
        });
    }

    pub fn start_add_theme_comment(&mut self, theme_id: i64) {
        let text = self.theme_comment_input.trim().to_string();
        if text.is_empty() || self.theme_comment_busy {
            return;
        }
        self.theme_comment_busy = true;
        self.theme_comment_error = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::add_theme_comment(milwhy_api::MILWHY_API_URL, theme_id, &text);
            let _ = tx.send(BgEvent::ThemeCommentsUpdated(theme_id, res));
        });
    }

    pub fn start_delete_theme_comment(&mut self, theme_id: i64, cid: i64) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::delete_theme_comment(milwhy_api::MILWHY_API_URL, theme_id, cid);
            let _ = tx.send(BgEvent::ThemeCommentsUpdated(theme_id, res));
        });
    }

    pub fn start_moderate_theme_comment(&mut self, theme_id: i64, cid: i64, action: &str) {
        let act = action.to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::moderate_theme_comment(
                milwhy_api::MILWHY_API_URL,
                theme_id,
                cid,
                &act,
            );
            let _ = tx.send(BgEvent::ThemeCommentsUpdated(theme_id, res));
        });
    }

    pub fn refresh_coop_rooms(&mut self) {
        if self.milwhy_access_token.is_none() || self.coop_busy {
            return;
        }
        self.coop_busy = true;
        self.coop_last_poll = Some(Instant::now());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::fetch_coop_rooms(milwhy_api::MILWHY_API_URL);
            let _ = tx.send(BgEvent::CoopRoomsLoaded(res));
        });
    }

    pub fn start_create_coop_room(&mut self) {
        if self.milwhy_access_token.is_none() {
            self.toast("Войдите в аккаунт Milwhy", ToastKind::Error);
            return;
        }
        let bid = if !self.coop_build_id.trim().is_empty() {
            self.coop_build_id.trim().to_string()
        } else {
            self.cfg.selected_version.clone().unwrap_or_default()
        };
        let mc = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.infer_mc_version()
        } else {
            infer_mc_from_id(&bid)
        };
        let loader = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.loader()
        } else {
            ModLoader::detect(&bid)
        };
        let loader_s = loader_to_slug(loader);
        let fo = self.coop_friends_only;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::create_coop_room(
                milwhy_api::MILWHY_API_URL,
                &bid,
                &mc,
                &loader_s,
                "",
                fo,
            );
            let _ = tx.send(BgEvent::CoopRoomCreated(res));
        });
    }

    pub fn start_update_coop_address(&mut self, code: String, address: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::update_coop_room_address(
                milwhy_api::MILWHY_API_URL,
                &code,
                &address,
            );
            let _ = tx.send(BgEvent::CoopRoomUpdated(res));
        });
    }

    pub fn start_close_coop_room(&mut self, code: String) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::close_coop_room(milwhy_api::MILWHY_API_URL, &code);
            let _ = tx.send(BgEvent::CoopRoomClosed(code, res));
        });
    }

    pub fn start_join_coop_room(&mut self, code: String) {
        let clean = code.trim().to_uppercase();
        if clean.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = milwhy_api::join_coop_room(milwhy_api::MILWHY_API_URL, &clean);
            let _ = tx.send(BgEvent::CoopJoinResolved(res));
        });
    }

    pub fn install_e4mc_for_build(&mut self, build_id: String) {
        if self.coop_install_busy {
            return;
        }
        let bid = build_id.trim().to_string();
        if bid.is_empty() {
            self.toast("Выберите сборку", ToastKind::Error);
            return;
        }
        let inst_dir = self
            .profile_for(&bid)
            .and_then(|o| o.custom_game_dir.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map(|s| PathBuf::from(s.trim()))
            .unwrap_or_else(|| self.cfg.instance_dir(&bid));
        let mc = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.infer_mc_version()
        } else {
            infer_mc_from_id(&bid)
        };
        let loader = if let Some(ov) = self.profiles.profiles.get(&bid) {
            ov.loader()
        } else {
            ModLoader::detect(&bid)
        };
        if loader == ModLoader::Vanilla {
            self.toast(
                "e4mc нужен Fabric, Forge, NeoForge или Quilt (на Vanilla моды не работают)",
                ToastKind::Error,
            );
            return;
        }
        let loader_s = loader_to_slug(loader);
        self.coop_install_busy = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = install_latest_compatible(
                "qANg5Jrr",
                "mod",
                Some(&loader_s),
                Some(&mc),
                &inst_dir,
            )
            .map(|_| format!("e4mc установлен в {}", bid));
            let _ = tx.send(BgEvent::E4mcInstalled(res));
        });
    }

    pub fn load_feed_profile(&mut self) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let target = if !self.feed_target.trim().is_empty() {
            self.feed_target.trim().to_string()
        } else if let Some(ref u) = self.milwhy_user {
            u.username.clone()
        } else {
            return;
        };
        self.feed_target = target.clone();
        self.feed_busy = true;
        self.feed_error = None;
        let is_self = self
            .milwhy_user
            .as_ref()
            .is_some_and(|u| u.username.eq_ignore_ascii_case(&target) || u.uuid == target);
        let playtime = if is_self { self.total_playtime_secs() } else { 0 };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = milwhy_api::MILWHY_API_URL;
            let res = (|| -> Result<(milwhy_api::PublicProfile, Option<AchievementsResponse>), String> {
                let prof = milwhy_api::fetch_public_profile(api, &target)?;
                let ach = if prof.is_private {
                    None
                } else if is_self && playtime > 0 {
                    milwhy_api::update_playtime(api, playtime)
                        .ok()
                        .or_else(|| milwhy_api::fetch_user_achievements(api, &prof.username).ok())
                } else {
                    milwhy_api::fetch_user_achievements(api, &prof.username).ok()
                };
                Ok((prof, ach))
            })();
            let _ = tx.send(BgEvent::FeedProfileLoaded(target, res));
        });
    }

    pub fn refresh_achievements(&mut self) {
        if self.milwhy_access_token.is_none() || self.achievements_busy {
            return;
        }
        self.achievements_busy = true;
        let playtime = self.total_playtime_secs();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = if playtime > 0 {
                milwhy_api::update_playtime(&api, playtime)
            } else {
                milwhy_api::fetch_achievements(&api)
            };
            let _ = tx.send(BgEvent::AchievementsLoaded(res));
        });
    }

    pub fn sync_playtime_to_cloud(&mut self) {
        if self.milwhy_access_token.is_none() {
            return;
        }
        let secs = self.total_playtime_secs();
        if secs == 0 {
            return;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            if let Ok(resp) = milwhy_api::update_playtime(&api, secs) {
                let _ = tx.send(BgEvent::PlaytimeSynced(Ok(resp)));
            }
        });
    }

    pub fn cloud_sync_payload(&self) -> Option<(serde_json::Value, serde_json::Value)> {
        let full = serde_json::to_value(&self.cfg).ok()?;
        let theme = serde_json::json!({
            "theme": full.get("theme").cloned().unwrap_or(serde_json::Value::Null),
            "custom_theme": full.get("custom_theme").cloned().unwrap_or(serde_json::Value::Null),
        });
        let keys = [
            "language",
            "auto_memory",
            "memory_mb",
            "max_xms",
            "jvm_preset",
            "custom_jvm_args",
            "custom_game_args",
            "window_width",
            "window_height",
            "fullscreen",
            "gpu_mode",
            "use_gamemode",
            "open_console_on_crash",
            "discord_rpc_enabled",
            "milwhy_share_server",
            "verify_hashes",
            "concurrent_downloads",
            "compact_sidebar",
            "animated_banner",
            "winter_snow_enabled",
            "mascot",
            "backup_before_updates",
            "cloud_sync_enabled",
            "suppress_perf_warning",
        ];
        let mut settings = serde_json::Map::new();
        for key in keys {
            if let Some(val) = full.get(key) {
                settings.insert(key.to_string(), val.clone());
            }
        }
        Some((theme, serde_json::Value::Object(settings)))
    }

    pub fn start_pull_cloud_sync(&mut self) {
        if self.milwhy_access_token.is_none() {
            self.sync_status = Some("Войдите в аккаунт Milwhy во вкладке «Друзья»".to_string());
            return;
        }
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        self.sync_status = Some("Загрузка настроек из облака...".to_string());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::fetch_sync(&api);
            let _ = tx.send(BgEvent::SyncPulled(res));
        });
    }

    pub fn start_push_cloud_sync(&mut self) {
        if self.milwhy_access_token.is_none() {
            self.sync_status = Some("Войдите в аккаунт Milwhy во вкладке «Друзья»".to_string());
            return;
        }
        if self.sync_busy {
            return;
        }
        let Some((theme, settings)) = self.cloud_sync_payload() else {
            return;
        };
        self.sync_busy = true;
        self.sync_status = Some("Сохранение настроек в облако...".to_string());
        let tx = self.tx.clone();
        thread::spawn(move || {
            let api = crate::core::milwhy_api::MILWHY_API_URL;
            let res = milwhy_api::push_sync(&api, theme, settings);
            let _ = tx.send(BgEvent::SyncPushed(res));
        });
    }

    fn apply_cloud_sync_state(&mut self, state: &SyncState) -> usize {
        use crate::models::config::{CustomTheme, GpuMode, JvmPreset, MascotConfig};
        let mut applied = 0usize;
        if let Some(v) = state.theme.get("theme") {
            if let Ok(x) = serde_json::from_value::<crate::models::config::ThemeKind>(v.clone()) {
                self.cfg.theme = x;
                applied += 1;
            }
        }
        if let Some(v) = state.theme.get("custom_theme") {
            if let Ok(x) = serde_json::from_value::<CustomTheme>(v.clone()) {
                self.cfg.custom_theme = x;
                applied += 1;
            }
        }
        let st = &state.settings;
        macro_rules! pull {
            ($key:literal, $field:ident, $ty:ty) => {
                if let Some(v) = st.get($key) {
                    if let Ok(x) = serde_json::from_value::<$ty>(v.clone()) {
                        self.cfg.$field = x;
                        applied += 1;
                    }
                }
            };
        }
        pull!("language", language, crate::models::config::Language);
        pull!("auto_memory", auto_memory, bool);
        pull!("memory_mb", memory_mb, u32);
        pull!("max_xms", max_xms, bool);
        pull!("jvm_preset", jvm_preset, JvmPreset);
        pull!("custom_jvm_args", custom_jvm_args, String);
        pull!("custom_game_args", custom_game_args, String);
        pull!("window_width", window_width, u32);
        pull!("window_height", window_height, u32);
        pull!("fullscreen", fullscreen, bool);
        pull!("gpu_mode", gpu_mode, GpuMode);
        pull!("use_gamemode", use_gamemode, bool);
        pull!("open_console_on_crash", open_console_on_crash, bool);
        pull!("discord_rpc_enabled", discord_rpc_enabled, bool);
        pull!("milwhy_share_server", milwhy_share_server, bool);
        pull!("verify_hashes", verify_hashes, bool);
        pull!("concurrent_downloads", concurrent_downloads, usize);
        pull!("compact_sidebar", compact_sidebar, bool);
        pull!("animated_banner", animated_banner, bool);
        pull!("winter_snow_enabled", winter_snow_enabled, bool);
        pull!("mascot", mascot, MascotConfig);
        pull!("backup_before_updates", backup_before_updates, bool);
        pull!("cloud_sync_enabled", cloud_sync_enabled, bool);
        pull!("suppress_perf_warning", suppress_perf_warning, bool);
        self.cfg.memory_mb = self.cfg.memory_mb.clamp(512, 65536);
        self.cfg.concurrent_downloads = self.cfg.concurrent_downloads.clamp(1, 16);
        applied
    }

    pub fn run_performance_test(&mut self) {
        let Some(version_id) = self.cfg.selected_version.clone() else {
            self.opt_status = Some("Сначала выберите сборку".to_string());
            return;
        };
        let report = analyze_launch_config(
            &self.cfg,
            &version_id,
            &self.java_installs,
            self.gamemode_ok,
            self.total_ram_mb,
        );
        if report.has_issues() {
            self.opt_status = Some(format!(
                "Найдено рекомендаций: {}. {}",
                report.reasons.len(),
                report.reasons.join("; ")
            ));
        } else {
            self.opt_status = Some("Настройки уже оптимальны для этой сборки".to_string());
        }
        self.perf_test_report = Some(report);
    }

    pub fn run_one_click_optimize(&mut self) {
        let Some(version_id) = self.cfg.selected_version.clone() else {
            self.opt_status = Some("Сначала выберите сборку".to_string());
            return;
        };
        let before = analyze_launch_config(
            &self.cfg,
            &version_id,
            &self.java_installs,
            self.gamemode_ok,
            self.total_ram_mb,
        );
        let mut changes = Vec::new();
        if let Some(gpu) = before.rec_gpu {
            self.cfg.gpu_mode = gpu;
            changes.push("видеокарта".to_string());
        }
        if let Some(gamemode) = before.rec_gamemode {
            self.cfg.use_gamemode = gamemode;
            changes.push("GameMode".to_string());
        }
        if let Some(jvm) = before.rec_jvm {
            self.cfg.jvm_preset = jvm;
            changes.push("JVM-флаги".to_string());
        }
        if let Some(max_xms) = before.rec_max_xms {
            self.cfg.max_xms = max_xms;
            changes.push("Xms = Xmx".to_string());
        }
        let target_mem = before
            .rec_memory_mb
            .unwrap_or_else(|| self.cfg.recommended_memory_mb(self.total_ram_mb));
        if self.cfg.auto_memory || self.cfg.memory_mb != target_mem {
            self.cfg.auto_memory = false;
            self.cfg.memory_mb = target_mem;
            changes.push(format!("ОЗУ {} МБ", target_mem));
        }
        // One-click Java selection: pick the best installed runtime for the MC version.
        let mc = self.active_mc_version();
        let required = required_java_major(&mc);
        if let Some(path) = pick_best_java(&self.java_installs, "auto", required) {
            if self.java_installs.iter().any(|j| j.path == path) {
                let s = path.to_string_lossy().to_string();
                if self.cfg.java_mode != s {
                    self.cfg.java_mode = s;
                    changes.push(format!("Java {}", required));
                }
            }
        } else if self.cfg.java_mode == "auto"
            && !self.java_installs.iter().any(|j| j.major == required)
        {
            self.opt_status = Some(format!(
                "Java {} не найдена: скачайте её в настройках или нажмите «Оптимизировать» после установки",
                required
            ));
        }
        if self.total_ram_mb > 0 && self.total_ram_mb < 8192 {
            changes.push(format!(
                "Предупреждение: мало ОЗУ ({} МБ)",
                self.total_ram_mb
            ));
        }
        if changes.is_empty() {
            self.opt_status = Some("Уже применены оптимальные настройки".to_string());
        } else {
            self.opt_status = Some(format!("Применено: {}", changes.join(", ")));
        }
        self.save_cfg();
        let after = analyze_launch_config(
            &self.cfg,
            &version_id,
            &self.java_installs,
            self.gamemode_ok,
            self.total_ram_mb,
        );
        self.perf_test_report = Some(after);
    }

    pub fn record_session_playtime(&mut self, version_id: &str) {
        if let Some(started) = self.session_start.take() {
            let secs = started.elapsed().as_secs();
            if secs > 0 && !version_id.is_empty() {
                let entry = self
                    .profiles
                    .profiles
                    .entry(version_id.to_string())
                    .or_insert_with(|| {
                        ProfileOverrides::new(
                            version_id.to_string(),
                            infer_mc_from_id(version_id),
                            ModLoader::detect(version_id),
                        )
                    });
                entry.playtime_secs = entry.playtime_secs.saturating_add(secs);
                self.save_profiles();
            }
        }
    }

    pub fn total_playtime_secs(&self) -> u64 {
        let base = self.profiles.total_playtime_secs();
        let active = self
            .session_start
            .map(|s| s.elapsed().as_secs())
            .unwrap_or(0);
        base.saturating_add(active)
    }

    pub fn build_playtime_secs(&self, version_id: &str) -> u64 {
        let base = self.profiles.build_playtime_secs(version_id);
        let active = if self.running_version.as_deref() == Some(version_id) {
            self.session_start
                .map(|s| s.elapsed().as_secs())
                .unwrap_or(0)
        } else {
            0
        };
        base.saturating_add(active)
    }

    pub fn kill_running_game(&mut self) {
        if let Some(mut child) = self.running_child.take() {
            let _ = child.kill();
            self.push_log("[MILWHY] Процесс игры принудительно остановлен.");
            if let Some(ver) = self.running_version.take() {
                if self.monitor_session_active {
                    self.finish_monitor_session(ver.clone());
                }
                self.record_session_playtime(&ver);
            }
            self.toast("Игра остановлена", ToastKind::Info);
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        // Handle system tray commands & keep status updated
        let mut tray_cmds = Vec::new();
        if let Some(ref tray) = self.tray {
            while let Ok(cmd) = tray.rx.try_recv() {
                tray_cmds.push(cmd);
            }
            let dl_status = if let Some(ref dp) = self.download_progress {
                let pct = if dp.total > 0 {
                    (dp.done * 100) / dp.total
                } else {
                    0
                };
                format!("{}%", pct)
            } else if self.task_busy {
                self.task_label.clone()
            } else {
                "нет".to_string()
            };
            tray.update(crate::core::tray::TrayState {
                quick_launch_label: self.cfg.selected_version.clone().unwrap_or_default(),
                download_status: dl_status,
                notifications_enabled: self.any_notif_enabled(),
                unread_dm_count: self.dm_unread_total,
                can_launch: self.cfg.selected_version.is_some()
                    && self.running_child.is_none()
                    && !self.task_busy,
            });
        }
        for cmd in tray_cmds {
            match cmd {
                crate::core::tray::TrayCommand::ShowWindow => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                crate::core::tray::TrayCommand::QuickLaunch => {
                    if self.running_child.is_none() && !self.task_busy {
                        self.start_install_or_launch(true);
                    }
                }
                crate::core::tray::TrayCommand::ToggleNotifications => {
                    let next = !self.any_notif_enabled();
                    self.set_all_notifs(next);
                }
                crate::core::tray::TrayCommand::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.milwhy_access_token.is_some() {
            if !self.dm_busy
                && self
                    .dm_last_poll
                    .map(|t| t.elapsed().as_secs() >= 20)
                    .unwrap_or(true)
            {
                self.refresh_dm_conversations();
            }
            let need_bg_friends = self.cfg.notify_friend_in_game || self.cfg.notify_server_invite;
            if need_bg_friends
                && !self.milwhy_friends_busy
                && self
                    .milwhy_friends_last_poll
                    .map(|t| t.elapsed().as_secs() >= 20)
                    .unwrap_or(true)
            {
                self.refresh_milwhy_friends();
            }
            if self.cfg.notify_friend_coop_started
                && !self.coop_busy
                && self
                    .coop_last_poll
                    .map(|t| t.elapsed().as_secs() >= 20)
                    .unwrap_or(true)
            {
                self.refresh_coop_rooms();
            }
        }
        if let Some(child) = self.running_child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                let code = status.code();
                self.running_child = None;
                self.active_server = None;
                let ver = self.running_version.take().unwrap_or_default();
                if self.monitor_session_active {
                    self.finish_monitor_session(ver.clone());
                }
                self.record_session_playtime(&ver);
                if self.milwhy_access_token.is_some() {
                    self.sync_playtime_to_cloud();
                }
                if code.unwrap_or(0) != 0 {
                    self.recovery_offer = true;
                }
                if self.cfg.on_launch == OnLaunchAction::Exit
                    && code.unwrap_or(0) == 0
                    && self.monitor_report.is_none()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                self.push_log(format!(
                    "[MILWHY] Игра ({}) завершилась с кодом {:?}",
                    ver, code
                ));
                if code.unwrap_or(0) != 0 && self.cfg.open_console_on_crash {
                    self.page = Page::Console;
                    self.toast(
                        format!(
                            "Игра завершилась с ошибкой (код {:?}). Открыта консоль.",
                            code
                        ),
                        ToastKind::Error,
                    );
                } else {
                    self.toast("Игровая сессия завершена", ToastKind::Info);
                }
            }
        }

        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BgEvent::ManifestLoaded(Ok(m)) => {
                    self.syncing_manifest = false;
                    self.online_status = Some(true);
                    self.manifest = Some(m);
                    self.refresh_local_versions();
                    self.push_log(format!(
                        "[MILWHY] Манифест Mojang обновлён ({} версий).",
                        self.versions.len()
                    ));
                }
                BgEvent::ManifestLoaded(Err(e)) => {
                    self.syncing_manifest = false;
                    self.online_status = Some(false);
                    self.push_log(format!("[WARN] {}", e));
                }
                BgEvent::ElyLogin(Ok(acc)) => {
                    self.ely_busy = false;
                    let name = acc.username.clone();
                    self.accounts.accounts.retain(|a| a.id != acc.id);
                    self.accounts.selected_id = Some(acc.id.clone());
                    self.accounts.accounts.push(acc);
                    self.save_accs();
                    self.ely_password_input.clear();
                    self.ely_totp_input.clear();
                    self.request_skin(&name);
                    self.toast(
                        format!("Добро пожаловать, {} (Ely.by)!", name),
                        ToastKind::Success,
                    );
                    self.push_log(format!("[ELY] Выполнен вход: {}", name));
                }
                BgEvent::ElyLogin(Err(e)) => {
                    self.ely_busy = false;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] Ely.by login: {}", e));
                }
                BgEvent::MsDeviceCode(dc) => {
                    self.ms_device_code = Some(dc);
                }
                BgEvent::MsLoginDone(Ok(acc)) => {
                    self.ms_busy = false;
                    self.ms_device_code = None;
                    let name = acc.username.clone();
                    self.accounts.accounts.retain(|a| a.id != acc.id);
                    self.accounts.selected_id = Some(acc.id.clone());
                    self.accounts.accounts.push(acc);
                    self.save_accs();
                    self.toast(format!("Microsoft вход: {}", name), ToastKind::Success);
                    self.push_log(format!("[MS] Выполнен вход: {}", name));
                }
                BgEvent::MsLoginDone(Err(e)) => {
                    self.ms_busy = false;
                    self.ms_device_code = None;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] Microsoft login: {}", e));
                }
                BgEvent::MilwhyAuthDone(Ok((acc, access, _refresh, user))) => {
                    self.milwhy_busy = false;
                    self.milwhy_password_input.clear();
                    self.milwhy_access_token = Some(access);
                    if self.preview.synced_uuid.as_deref() != Some(user.uuid.as_str()) {
                        self.preview.clear();
                    }
                    self.sync_milwhy_textures(user.uuid.clone());
                    self.milwhy_user = Some(user);
                    self.request_milwhy_avatar(&acc);
                    let name = acc.username.clone();
                    self.accounts.accounts.retain(|a| a.id != acc.id);
                    self.accounts.selected_id = Some(acc.id.clone());
                    self.accounts.accounts.push(acc);
                    self.save_accs();
                    self.refresh_milwhy_friends();
                    self.refresh_achievements();
                    if self.cfg.cloud_sync_enabled {
                        self.start_pull_cloud_sync();
                    }
                    self.toast(format!("Вход в Milwhy: {}", name), ToastKind::Success);
                    self.push_log(format!("[MILWHY-ACC] Авторизован: {}", name));
                }
                BgEvent::MilwhyAuthDone(Err(e)) => {
                    self.milwhy_busy = false;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] Milwhy auth: {}", e));
                }
                BgEvent::MilwhySessionRestored(Ok((acc, access, _refresh, user))) => {
                    self.milwhy_session_restoring = false;
                    self.milwhy_access_token = Some(access);
                    if self.preview.synced_uuid.as_deref() != Some(user.uuid.as_str()) {
                        self.preview.clear();
                    }
                    self.sync_milwhy_textures(user.uuid.clone());
                    self.milwhy_user = Some(user);
                    self.request_milwhy_avatar(&acc);
                    self.accounts.accounts.retain(|a| a.id != acc.id);
                    self.accounts.accounts.push(acc);
                    self.save_accs();
                    self.refresh_milwhy_friends();
                }
                BgEvent::MilwhySessionRestored(Err(err)) => {
                    self.milwhy_session_restoring = false;
                    match err {
                        milwhy_api::RefreshError::Unauthorized => {
                            self.milwhy_access_token = None;
                            self.milwhy_user = None;
                        }
                        milwhy_api::RefreshError::Transient(msg) => {
                            self.push_log(format!(
                                "[MILWHY-ACC] Сервер недоступен при автовходе: {}",
                                msg
                            ));
                            self.milwhy_restore_failed_at = Some(Instant::now());
                        }
                    }
                }
                BgEvent::MilwhyLoggedOut => {
                    self.milwhy_access_token = None;
                    self.milwhy_user = None;
                    self.milwhy_friends = FriendsResponse::default();
                    self.achievements = None;
                    self.feed_profile = None;
                    self.feed_achievements = None;
                    self.feed_target.clear();
                    self.feed_error = None;
                    self.server_invites = ServerInvitesResponse::default();
                    self.incoming_builds.clear();
                    self.dm_conversations.clear();
                    self.dm_unread_total = 0;
                    self.dm_active_peer.clear();
                    self.dm_messages.clear();
                    self.dm_input.clear();
                    self.lobbies.clear();
                    self.notif_friends_seeded = false;
                    self.notif_invites_seeded = false;
                    self.notif_coop_seeded = false;
                    self.seen_friends_in_game.clear();
                    self.seen_invite_ids.clear();
                    self.seen_coop_codes.clear();
                    self.preview.clear();
                    self.toast("Выход из аккаунта Milwhy выполнен", ToastKind::Info);
                }
                BgEvent::MilwhyPreviewLoaded(remote) => {
                    let current = self.milwhy_user.as_ref().map(|u| u.uuid.clone());
                    if current.as_deref() == Some(remote.uuid.as_str()) {
                        self.preview.loading = false;
                        self.preview.loading_uuid = None;
                        self.preview.slim = remote.model == "slim";
                        if let Some(skin) = remote.skin {
                            self.preview.set_skin(ctx, skin, None);
                        }
                        match remote.cape {
                            Some(frames) => {
                                let is_gif = remote.cape_is_gif && frames.len() > 1;
                                self.preview.set_cape(ctx, frames, is_gif, None);
                                if is_gif {
                                    self.preview.gif_label = None;
                                }
                            }
                            None => self.preview.clear_cape(),
                        }
                        self.preview.status = remote.error.map(|e| (e, true));
                        self.preview.synced_uuid = Some(remote.uuid);
                        self.preview.needs_reload = false;
                    } else if self.preview.loading_uuid.as_deref() == Some(remote.uuid.as_str()) {
                        self.preview.loading = false;
                        self.preview.loading_uuid = None;
                    }
                }
                BgEvent::MilwhyTexturePicked(kind, name, Ok(bytes)) => {
                    self.preview.picking = false;
                    self.apply_texture_picked(ctx, kind, name, bytes);
                }
                BgEvent::MilwhyTexturePicked(_, _, Err(e)) => {
                    self.preview.picking = false;
                    if !e.is_empty() && e != "Файл не выбран" {
                        self.push_log(format!("[ERR] {}", e));
                        self.toast(e, ToastKind::Error);
                    }
                }
                BgEvent::MilwhyTextureUploaded(kind, Ok(user)) => {
                    self.preview.busy_kind = None;
                    self.preview.slim = user.skin_model.as_deref() == Some("slim");
                    self.preview.synced_uuid = Some(user.uuid.clone());
                    self.preview.needs_reload = false;
                    self.preview.status = Some((format!("{} обновлён", kind.label()), false));
                    let mut accounts_changed = false;
                    for acc in self.accounts.accounts.iter_mut() {
                        if acc.account_type == AccountType::Milwhy
                            && acc.uuid.eq_ignore_ascii_case(&user.uuid)
                        {
                            acc.skin_url = user.skin_url.clone();
                            acc.avatar_url = user.avatar_url.clone();
                            accounts_changed = true;
                        }
                    }
                    if accounts_changed {
                        self.save_accs();
                    }
                    self.milwhy_user = Some(user.clone());
                    self.sync_milwhy_textures(user.uuid.clone());
                    self.push_log(format!(
                        "[MILWHY-ACC] {} обновлён: {}",
                        kind.label(),
                        user.username
                    ));
                    self.toast(format!("{} обновлён", kind.label()), ToastKind::Success);
                }
                BgEvent::MilwhyTextureUploaded(kind, Err(e)) => {
                    self.preview.busy_kind = None;
                    self.preview.needs_reload = true;
                    self.preview.synced_uuid = None;
                    self.preview.status = Some((e.clone(), true));
                    self.push_log(format!("[ERR] {}: {}", kind.label(), e));
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::MilwhyFriendsLoaded(Ok(data)) => {
                    self.milwhy_friends_busy = false;
                    let now_in_game: std::collections::HashSet<String> = data
                        .friends
                        .iter()
                        .filter(|f| f.presence.status == "in_game")
                        .map(|f| f.username.to_lowercase())
                        .collect();
                    if self.notif_friends_seeded && self.cfg.notify_friend_in_game {
                        for f in &data.friends {
                            let key = f.username.to_lowercase();
                            if f.presence.status == "in_game"
                                && !self.seen_friends_in_game.contains(&key)
                            {
                                let body = if f.presence.is_public_server {
                                    if let Some(ref host) = f.presence.server_host {
                                        format!("{} зашёл на {}", f.username, host)
                                    } else {
                                        format!("{} зашёл в Minecraft", f.username)
                                    }
                                } else if let Some(ref mc) = f.presence.mc_version {
                                    format!("{} зашёл в Minecraft {}", f.username, mc)
                                } else {
                                    format!("{} зашёл в игру", f.username)
                                };
                                crate::core::notify::send_system_notification(
                                    "Milwhy: друг в игре",
                                    &body,
                                );
                            }
                        }
                    }
                    self.seen_friends_in_game = now_in_game;
                    self.notif_friends_seeded = true;
                    self.milwhy_friends = data;
                    self.refresh_achievements();
                    self.refresh_server_invites();
                    self.refresh_incoming_builds();
                    if self.cfg.cloud_sync_enabled && self.sync_status.is_none() {
                        self.start_pull_cloud_sync();
                    }
                }
                BgEvent::MilwhyFriendsLoaded(Err(e)) => {
                    self.milwhy_friends_busy = false;
                    self.push_log(format!("[ERR] Milwhy friends: {}", e));
                    self.drop_expired_milwhy_session(&e);
                }
                BgEvent::MilwhyFriendActionDone(Ok(msg)) => {
                    self.milwhy_friend_input.clear();
                    self.toast(msg, ToastKind::Success);
                    self.refresh_milwhy_friends();
                }
                BgEvent::MilwhyFriendActionDone(Err(e)) => {
                    self.drop_expired_milwhy_session(&e);
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::JavaDownloaded(major, Ok(path)) => {
                    self.java_dl_busy = None;
                    self.java_installs = detect_java_installs();
                    self.toast(format!("Java {} установлена!", major), ToastKind::Success);
                    self.push_log(format!(
                        "[JAVA] Установлена Java {}: {}",
                        major,
                        path.display()
                    ));
                }
                BgEvent::JavaDownloaded(major, Err(e)) => {
                    self.java_dl_busy = None;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] Java {}: {}", major, e));
                }
                BgEvent::JavaPathPicked(Some(path)) => {
                    let s = path.to_string_lossy().to_string();
                    self.custom_java_input = s.clone();
                    self.cfg.java_mode = s;
                    self.save_cfg();
                    self.toast("Путь к Java сохранён", ToastKind::Success);
                }
                BgEvent::JavaPathPicked(None) => {}
                BgEvent::ElyRefresh(Ok(acc)) => {
                    let name = acc.username.clone();
                    if let Some(slot) = self.accounts.accounts.iter_mut().find(|a| a.id == acc.id) {
                        *slot = acc;
                    }
                    self.save_accs();
                    self.toast(
                        format!("Токен Ely.by обновлён: {}", name),
                        ToastKind::Success,
                    );
                }
                BgEvent::ElyRefresh(Err(e)) => {
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::SkinLoaded(name, w, h, rgba) => {
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let handle =
                        ctx.load_texture(format!("skin_{}", name), img, TextureOptions::NEAREST);
                    self.skin_textures.insert(name, handle);
                }
                BgEvent::RemoteAvatarLoaded(username, w, h, rgba) => {
                    let key = format!("avatar:{}", username.to_lowercase());
                    let local_custom = self.accounts.accounts.iter().any(|account| {
                        account.username.eq_ignore_ascii_case(&username)
                            && account
                                .custom_avatar_path
                                .as_deref()
                                .is_some_and(|p| !p.is_empty())
                    });
                    if !local_custom {
                        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                        let handle = ctx.load_texture(key.clone(), img, TextureOptions::LINEAR);
                        self.custom_avatar_textures.insert(key, handle);
                    }
                }
                BgEvent::RemoteCoverLoaded(username, w, h, rgba) => {
                    let key = format!("cover:{}", username.to_lowercase());
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let handle = ctx.load_texture(key.clone(), img, TextureOptions::LINEAR);
                    self.cover_textures.insert(key, handle);
                }
                BgEvent::AvatarImported(acc_id, username, Ok((path, w, h, rgba))) => {
                    if let Some(acc) = self.accounts.accounts.iter_mut().find(|a| a.id == acc_id) {
                        acc.custom_avatar_path = Some(path);
                    }
                    self.save_accs();
                    let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let key = format!("avatar:{}", username.to_lowercase());
                    let handle = ctx.load_texture(key.clone(), ci, TextureOptions::LINEAR);
                    self.custom_avatar_textures.insert(key, handle);
                    self.toast("Фото профиля обновлено", ToastKind::Success);
                }
                BgEvent::AvatarImported(_, _, Err(e)) => {
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::BuildIconImported(build_id, Ok((path, w, h, rgba))) => {
                    let entry = self
                        .profiles
                        .profiles
                        .entry(build_id.clone())
                        .or_insert_with(|| {
                            crate::models::profile::ProfileOverrides::new(
                                build_id.clone(),
                                build_id.clone(),
                                ModLoader::detect(&build_id),
                            )
                        });
                    entry.custom_icon_path = Some(path);
                    crate::core::storage::save_profiles(&self.profiles);
                    let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let key = format!("build_icon:{}", build_id);
                    let handle = ctx.load_texture(key, ci, TextureOptions::LINEAR);
                    self.build_icon_textures.insert(build_id, handle);
                    self.toast("Иконка сборки обновлена", ToastKind::Success);
                }
                BgEvent::BuildIconImported(_, Err(e)) => {
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::FolderIconPicked(draft_id, Ok((path, w, h, rgba))) => {
                    let ci = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let handle = ctx.load_texture(
                        format!("folder_{}", draft_id),
                        ci,
                        TextureOptions::LINEAR,
                    );
                    self.folder_icon_textures.insert(draft_id.clone(), handle);
                    if let Some(d) = self.folder_modal.as_mut() {
                        if d.id == draft_id {
                            d.icon_path = Some(path.clone());
                            d.pick_busy = false;
                        }
                    }
                    if let Some(f) = self.profiles.folders.iter_mut().find(|f| f.id == draft_id) {
                        f.icon_path = Some(path);
                        self.save_profiles();
                    }
                }
                BgEvent::FolderIconPicked(draft_id, Err(e)) => {
                    if let Some(d) = self.folder_modal.as_mut() {
                        if d.id == draft_id {
                            d.pick_busy = false;
                        }
                    }
                    if !e.is_empty() {
                        self.toast(e, ToastKind::Error);
                    }
                }
                BgEvent::LoaderCatalogLoaded(loader, Ok(entries)) => {
                    if self.catalog_loading == Some(loader) {
                        self.catalog_loading = None;
                    }
                    match loader {
                        ModLoader::Fabric => self.fabric_catalog = entries,
                        ModLoader::Quilt => self.quilt_catalog = entries,
                        ModLoader::Forge => self.forge_catalog = entries,
                        ModLoader::NeoForge => self.neoforge_catalog = entries,
                        ModLoader::OptiFine => self.optifine_catalog = entries,
                        _ => {}
                    }
                }
                BgEvent::LoaderCatalogLoaded(loader, Err(e)) => {
                    if self.catalog_loading == Some(loader) {
                        self.catalog_loading = None;
                    }
                    self.catalog_error = Some(e.clone());
                    self.push_log(format!("[ERR] Catalog {:?}: {}", loader, e));
                }
                BgEvent::LoaderVersionsLoaded(loader, gv, Ok(list)) => {
                    self.fabric_busy = false;
                    if loader == self.fabric_modal_loader && gv == self.fabric_game_version {
                        self.fabric_selected_loader = list.first().cloned().unwrap_or_default();
                        self.fabric_loaders = list;
                    }
                }
                BgEvent::LoaderVersionsLoaded(_, _, Err(e)) => {
                    self.fabric_busy = false;
                    self.fabric_error = Some(e);
                }
                BgEvent::ProfileCreated(Ok((friendly_id, mc_ver, loader))) => {
                    self.fabric_busy = false;
                    self.create_busy = false;
                    self.installing_loader_busy = false;
                    self.fabric_modal_open = false;
                    self.create_modal_open = false;
                    self.profiles
                        .profiles
                        .entry(friendly_id.clone())
                        .or_insert_with(|| {
                            ProfileOverrides::new(friendly_id.clone(), mc_ver.clone(), loader)
                        });
                    self.save_profiles();
                    self.refresh_local_versions();
                    self.cfg.selected_version = Some(friendly_id.clone());
                    self.save_cfg();
                    self.refresh_mods_cache();
                    self.toast(
                        format!("Сборка {} создана", friendly_id),
                        ToastKind::Success,
                    );
                    self.push_log(format!(
                        "[PROFILE] Создана сборка {} ({})",
                        friendly_id, mc_ver
                    ));
                }
                BgEvent::ProfileCreated(Err(e)) => {
                    self.fabric_busy = false;
                    self.create_busy = false;
                    self.installing_loader_busy = false;
                    self.fabric_error = Some(e.clone());
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] {}", e));
                }
                BgEvent::ModrinthResults(source, _) if source != self.mr_source => {
                    self.mr_busy = false;
                    self.run_modrinth_search();
                }
                BgEvent::ModrinthResults(_, Ok(hits)) => {
                    self.mr_busy = false;
                    let icon_jobs: Vec<(String, String)> = hits
                        .iter()
                        .filter_map(|p| {
                            p.icon_url
                                .as_deref()
                                .filter(|u| !u.is_empty())
                                .map(|u| (p.project_id.clone(), u.to_string()))
                        })
                        .collect();
                    self.mr_results = hits;
                    for (pid, url) in icon_jobs {
                        self.request_mr_icon(&pid, &url);
                    }
                }
                BgEvent::ModrinthResults(_, Err(e)) => {
                    self.mr_busy = false;
                    self.mr_error = Some(e);
                }
                BgEvent::ModrinthIcon(pid, w, h, rgba) => {
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let handle =
                        ctx.load_texture(format!("mr_{}", pid), img, TextureOptions::LINEAR);
                    self.mr_icons.insert(pid, handle);
                }
                BgEvent::ModrinthInstalled(Ok(msg)) => {
                    self.mr_installing_id = None;
                    self.refresh_mods_cache();
                    self.toast(msg, ToastKind::Success);
                }
                BgEvent::ModrinthInstalled(Err(e)) => {
                    self.mr_installing_id = None;
                    self.toast(e, ToastKind::Error);
                }
                BgEvent::Progress(prog) => {
                    self.download_progress = Some(prog);
                }
                BgEvent::InstallDone(Ok(ver)) => {
                    self.task_busy = false;
                    self.download_progress = None;
                    self.refresh_local_versions();
                    self.toast(
                        format!("Версия {} готова к запуску!", ver),
                        ToastKind::Success,
                    );
                    self.push_log(format!("[MILWHY] Файлы {} проверены и скачаны.", ver));
                }
                BgEvent::InstallDone(Err(e)) => {
                    self.task_busy = false;
                    self.download_progress = None;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] {}", e));
                }
                BgEvent::LaunchReady(Ok((cmd, ver))) => {
                    self.task_busy = false;
                    self.download_progress = None;
                    self.last_command_line = cmd.display_line.clone();
                    self.push_log(format!("[LAUNCH] {}", cmd.display_line));
                    self.refresh_local_versions();

                    let (proc_tx, proc_rx) = mpsc::channel();
                    match spawn_game(cmd, proc_tx) {
                        Ok(child) => {
                            self.running_child = Some(child);
                            self.running_version = Some(ver.clone());
                            if self.monitor_pending_launch {
                                self.monitor_pending_launch = false;
                                self.monitor_session_active = true;
                                self.monitor_session_started_at = Some(Instant::now());
                                self.monitor_last_sample = None;
                                self.monitor_prev_ticks = None;
                                self.monitor_samples.clear();
                                self.monitor_logs.clear();
                                self.monitor_last_fps = None;
                                self.monitor_lag_warnings = 0;
                                self.toast("Мониторинг включён: отчёт будет после выхода из игры", ToastKind::Info);
                            }
                            self.game_started_once = true;
                            self.session_start = Some(Instant::now());
                            self.discord_game_start_ts = unix_now_secs();
                            self.sync_discord_rpc();
                            self.push_milwhy_presence();
                            self.toast(format!("Minecraft {} запущен!", ver), ToastKind::Success);
                            let main_tx = self.tx.clone();
                            thread::spawn(move || {
                                while let Ok(ev) = proc_rx.recv() {
                                    match ev {
                                        ProcessEvent::Log(l) => {
                                            let _ = main_tx.send(BgEvent::Log(l));
                                        }
                                    }
                                }
                            });
                            let needs_launcher = self
                                .accounts
                                .selected()
                                .is_some_and(|a| self.cfg.uses_milwhy_skins(a));
                            match self.cfg.on_launch {
                                OnLaunchAction::Keep => {}
                                OnLaunchAction::Minimize => {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                                }
                                OnLaunchAction::Exit if needs_launcher => {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                                }
                                OnLaunchAction::Exit => {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                        }
                        Err(e) => {
                            self.push_log(format!("[ERR] {}", e));
                            self.toast(e, ToastKind::Error);
                        }
                    }
                }
                BgEvent::LaunchReady(Err(e)) => {
                    self.task_busy = false;
                    self.download_progress = None;
                    self.toast(e.clone(), ToastKind::Error);
                    self.push_log(format!("[ERR] {}", e));
                }
                BgEvent::OpProgress(label) => {
                    self.task_label = label;
                }
                BgEvent::BackupDone(res) => {
                    self.backup_busy = false;
                    match res {
                        Ok(msg) => {
                            self.toast(msg, ToastKind::Success);
                            self.refresh_backups_list();
                        }
                        Err(e) => {
                            self.toast(e.clone(), ToastKind::Error);
                            self.push_log(format!("[ERR] Бэкап: {}", e));
                        }
                    }
                }
                BgEvent::BuildImportDone(res) => {
                    self.build_import_busy = false;
                    self.task_busy = false;
                    match res {
                        Ok(info) => {
                            self.profiles
                                .profiles
                                .entry(info.id.clone())
                                .or_insert_with(|| {
                                    ProfileOverrides::new(
                                        info.id.clone(),
                                        info.mc_version.clone(),
                                        info.loader,
                                    )
                                });
                            self.save_profiles();
                            self.refresh_local_versions();
                            self.cfg.selected_version = Some(info.id.clone());
                            self.save_cfg();
                            self.refresh_mods_cache();
                            self.toast(
                                format!(
                                    "Сборка «{}» импортирована: файлов {}",
                                    info.name, info.files
                                ),
                                ToastKind::Success,
                            );
                            if !info.warnings.is_empty() {
                                self.push_log(format!("[IMPORT] {}", info.warnings.join("; ")));
                            }
                        }
                        Err(e) => {
                            self.toast(e.clone(), ToastKind::Error);
                            self.push_log(format!("[ERR] Импорт сборки: {}", e));
                        }
                    }
                }
                BgEvent::BuildExportDone(res) => {
                    self.task_busy = false;
                    match res {
                        Ok(path) => {
                            self.toast(
                                format!("Экспорт готов: {}", path.display()),
                                ToastKind::Success,
                            );
                            self.push_log(format!("[EXPORT] {}", path.display()));
                        }
                        Err(e) => {
                            self.toast(e.clone(), ToastKind::Error);
                            self.push_log(format!("[ERR] Экспорт: {}", e));
                        }
                    }
                }
                BgEvent::ShareDone(res) => {
                    self.share_busy = false;
                    match res {
                        Ok(msg) => self.share_result = Some(msg),
                        Err(e) => self.share_result = Some(e),
                    }
                }
                BgEvent::BuildShareSent(res) => {
                    self.share_busy = false;
                    match res {
                        Ok(msg) => {
                            self.share_result = Some(msg.clone());
                            self.toast(msg, ToastKind::Success);
                        }
                        Err(e) => {
                            self.share_result = Some(e.clone());
                            self.toast(e, ToastKind::Error);
                        }
                    }
                }
                BgEvent::IncomingBuildsLoaded(res) => {
                    self.incoming_builds_busy = false;
                    self.incoming_builds_last_refresh = Some(Instant::now());
                    match res {
                        Ok(list) => self.incoming_builds = list,
                        Err(e) => {
                            self.push_log(format!("[ERR] Общие сборки: {}", e));
                            self.drop_expired_milwhy_session(&e);
                        }
                    }
                }
                BgEvent::BuildShareAcceptDone(res) => {
                    self.incoming_builds_busy = false;
                    match res {
                        Ok(msg) => {
                            self.toast(msg, ToastKind::Success);
                            self.refresh_local_versions();
                        }
                        Err(e) => {
                            self.toast(e.clone(), ToastKind::Error);
                            self.push_log(format!("[ERR] Принятие сборки: {}", e));
                        }
                    }
                    self.refresh_incoming_builds();
                }
                BgEvent::BuildShareDeclineDone(res) => {
                    self.incoming_builds_busy = false;
                    match res {
                        Ok(msg) => self.toast(msg, ToastKind::Info),
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                    self.refresh_incoming_builds();
                }
                BgEvent::ShareApplied(res) => {
                    self.share_busy = false;
                    match res {
                        Ok(msg) => {
                            self.share_result = Some(msg.clone());
                            self.refresh_local_versions();
                            self.toast(msg, ToastKind::Success);
                        }
                        Err(e) => {
                            self.share_result = Some(e.clone());
                            self.toast(e, ToastKind::Error);
                        }
                    }
                }
                BgEvent::HistoryLoaded(res) => {
                    self.history_busy = false;
                    match res {
                        Ok(list) => self.history_list = list,
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::SnapshotDone(res) => {
                    self.history_busy = false;
                    match res {
                        Ok(msg) => {
                            self.toast(msg, ToastKind::Success);
                            self.start_load_history();
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::RollbackDone(res) => {
                    self.history_busy = false;
                    match res {
                        Ok(msg) => {
                            self.toast(msg, ToastKind::Success);
                            self.refresh_mods_cache();
                            self.start_load_history();
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::MigrationScanned(res) => {
                    self.migration_busy = false;
                    match res {
                        Ok(list) => {
                            if list.is_empty() {
                                self.toast(
                                    "Установленные Prism, MultiMC, CurseForge или Modrinth не найдены",
                                    ToastKind::Info,
                                );
                            }
                            self.migration_list = list;
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::MigrationDone(res) => {
                    self.migration_busy = false;
                    self.task_busy = false;
                    match res {
                        Ok(summary) => {
                            // The migration worker saved the new profile to disk itself, so reload
                            // before touching state to avoid overwriting it with a stale snapshot.
                            self.profiles = load_profiles();
                            self.profiles
                                .profiles
                                .entry(summary.build_id.clone())
                                .and_modify(|p| {
                                    p.migration_report = Some(summary.report.clone());
                                });
                            self.save_profiles();
                            self.migration_modal_open = false;
                            self.migration_report = Some(summary.clone());
                            self.refresh_local_versions();
                            self.cfg.selected_version = Some(summary.build_id.clone());
                            self.save_cfg();
                            self.refresh_mods_cache();
                            self.toast(
                                format!(
                                    "Миграция завершена: миров {}, модов {}",
                                    summary.report.worlds, summary.report.mods
                                ),
                                ToastKind::Success,
                            );
                        }
                        Err(e) => {
                            self.toast(e.clone(), ToastKind::Error);
                            self.push_log(format!("[ERR] Миграция: {}", e));
                        }
                    }
                }
                BgEvent::ModAuditDone(res) => {
                    self.mods_tool_busy = false;
                    match res {
                        Ok(report) => {
                            let issues = report.issues.len();
                            self.mod_audit = Some(report);
                            if issues == 0 {
                                self.toast("Проблем с модами не найдено", ToastKind::Success);
                            }
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::ModUpdatesChecked(res) => {
                    self.mods_tool_busy = false;
                    match res {
                        Ok(report) => {
                            let n = report.updates.len();
                            self.mod_update_check = Some(report);
                            if n == 0 {
                                self.toast("Все моды актуальны", ToastKind::Success);
                            } else {
                                self.toast(format!("Доступно обновлений: {}", n), ToastKind::Info);
                            }
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::ModUpdatesApplied(res) => {
                    self.mods_tool_busy = false;
                    self.task_busy = false;
                    match res {
                        Ok(result) => {
                            self.refresh_mods_cache();
                            self.mod_update_check = None;
                            let msg = format!(
                                "Обновлено модов: {}, ошибок: {}",
                                result.updated, result.failed
                            );
                            if self.cfg.notify_build_updated && result.updated > 0 {
                                crate::core::notify::send_system_notification(
                                    "Milwhy: сборка обновилась",
                                    &msg,
                                );
                            }
                            self.toast(
                                msg,
                                if result.failed == 0 {
                                    ToastKind::Success
                                } else {
                                    ToastKind::Info
                                },
                            );
                            if !result.messages.is_empty() {
                                self.push_log(format!("[MODS] {}", result.messages.join("; ")));
                            }
                            self.start_mod_audit();
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::BuildVersionMigrated(res) => {
                    self.migrate_busy = false;
                    self.mods_tool_busy = false;
                    self.task_busy = false;
                    match res {
                        Ok(report) => {
                            let bid = report.build_id.clone();
                            let to_mc = report.to_mc.clone();
                            let entry = self
                                .profiles
                                .profiles
                                .entry(bid.clone())
                                .or_insert_with(|| {
                                    ProfileOverrides::new(
                                        bid.clone(),
                                        to_mc.clone(),
                                        ModLoader::detect(&bid),
                                    )
                                });
                            entry.mc_version = Some(to_mc.clone());
                            self.save_profiles();
                            if self
                                .edit_draft
                                .as_ref()
                                .map(|d| d.id == bid)
                                .unwrap_or(false)
                            {
                                self.edit_mc_version = to_mc.clone();
                                if let Some(d) = self.edit_draft.as_mut() {
                                    d.mc_version = Some(to_mc.clone());
                                }
                            }
                            self.refresh_local_versions();
                            self.refresh_mods_cache();
                            let updated_n = report.updated.len();
                            let missing_n = report.missing.len();
                            self.migrate_report = Some(report);
                            if self.cfg.notify_build_updated {
                                crate::core::notify::send_system_notification(
                                    "Milwhy: сборка обновилась",
                                    &format!(
                                        "{} -> {} (обновлено модов: {})",
                                        bid, to_mc, updated_n
                                    ),
                                );
                            }
                            if missing_n == 0 {
                                self.toast(
                                    format!(
                                        "Сборка переведена на {}. Обновлено модов: {}",
                                        to_mc, updated_n
                                    ),
                                    ToastKind::Success,
                                );
                            } else {
                                self.toast(
                                    format!(
                                        "Переход на {}: обновлено {}, не найдено {}",
                                        to_mc, updated_n, missing_n
                                    ),
                                    ToastKind::Info,
                                );
                            }
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::ModDepsDone(res) => {
                    self.mods_tool_busy = false;
                    match res {
                        Ok((n, errors)) => {
                            if errors.is_empty() {
                                self.toast(
                                    format!("Установлено зависимостей: {}", n),
                                    ToastKind::Success,
                                );
                            } else {
                                self.toast(
                                    format!(
                                        "Установлено: {}. Не удалось: {}",
                                        n,
                                        errors.join("; ")
                                    ),
                                    ToastKind::Info,
                                );
                            }
                            self.refresh_mods_cache();
                            self.start_mod_audit();
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::CrashAnalyzed(analysis) => {
                    self.mod_crash = Some(analysis);
                }
                BgEvent::SafeModeDone(res) => {
                    match res {
                        Ok(msg) => self.toast(msg, ToastKind::Success),
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                    self.refresh_mods_cache();
                }
                BgEvent::ServerStatuses(list) => {
                    self.server_ping_busy = false;
                    self.server_statuses = list;
                }
                BgEvent::InvitesLoaded(res) => {
                    self.invites_busy = false;
                    match res {
                        Ok(data) => {
                            let new_ids: std::collections::HashSet<i64> =
                                data.incoming.iter().map(|i| i.id).collect();
                            if self.notif_invites_seeded && self.cfg.notify_server_invite {
                                for inv in &data.incoming {
                                    if !self.seen_invite_ids.contains(&inv.id) {
                                        let srv = if inv.name.trim().is_empty() {
                                            inv.host.as_str()
                                        } else {
                                            inv.name.trim()
                                        };
                                        crate::core::notify::send_system_notification(
                                            "Milwhy: приглашение на сервер",
                                            &format!("{} зовёт на {}", inv.sender_username, srv),
                                        );
                                    }
                                }
                            }
                            self.seen_invite_ids = new_ids;
                            self.notif_invites_seeded = true;
                            self.server_invites = data;
                        }
                        Err(e) => self.push_log(format!("[ERR] Приглашения: {}", e)),
                    }
                }
                BgEvent::InviteActionDone(res) => match res {
                    Ok(msg) => {
                        self.toast(msg, ToastKind::Success);
                        self.refresh_server_invites();
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::AchievementsLoaded(res) => {
                    self.achievements_busy = false;
                    if let Ok(data) = res {
                        self.achievements = Some(data);
                    }
                }
                BgEvent::FeedProfileLoaded(target, res) => {
                    if self.feed_target.eq_ignore_ascii_case(&target)
                        || self
                            .feed_profile
                            .as_ref()
                            .is_some_and(|p| p.uuid == target)
                        || self.feed_busy
                    {
                        self.feed_busy = false;
                        match res {
                            Ok((prof, ach)) => {
                                let av = prof.avatar_url.clone();
                                let cov = prof.cover_url.clone();
                                let sk = prof.skin_url.clone();
                                let uname = prof.username.clone();
                                if prof.is_self {
                                    if let Some(ref a) = ach {
                                        self.achievements = Some(a.clone());
                                    }
                                }
                                self.feed_profile = Some(prof);
                                self.feed_achievements = ach;
                                self.feed_error = None;
                                self.request_skin_with_url(&uname, sk);
                                self.request_remote_avatar_url(&uname, av.as_deref());
                                self.request_remote_cover_url(&uname, cov.as_deref());
                            }
                            Err(e) => {
                                self.feed_profile = None;
                                self.feed_achievements = None;
                                self.feed_error = Some(e);
                            }
                        }
                    }
                }
                BgEvent::ShowcaseImageLoaded(url, w, h, rgba) => {
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                    let handle =
                        ctx.load_texture(format!("sc_{}", url), img, TextureOptions::LINEAR);
                    self.showcase_textures.insert(url, handle);
                }
                BgEvent::ShowcaseListLoaded(res) => {
                    self.showcase_busy = false;
                    match res {
                        Ok(list) => {
                            for b in &list {
                                let av = b.avatar_url.clone();
                                let bn = b.banner_url.clone();
                                self.request_showcase_image(av.as_deref());
                                self.request_showcase_image(bn.as_deref());
                            }
                            self.showcase_list = list;
                            self.showcase_error = None;
                        }
                        Err(e) => {
                            self.showcase_error = Some(e);
                        }
                    }
                }
                BgEvent::ShowcaseQuotaLoaded(res) => {
                    if let Ok(q) = res {
                        self.showcase_quota = Some(q);
                    }
                }
                BgEvent::ShowcaseDetailLoaded(res) => {
                    self.showcase_detail_busy = false;
                    match res {
                        Ok(b) => {
                            let av = b.avatar_url.clone();
                            let bn = b.banner_url.clone();
                            let imgs: Vec<String> =
                                b.images.iter().map(|i| i.url.clone()).collect();
                            self.request_showcase_image(av.as_deref());
                            self.request_showcase_image(bn.as_deref());
                            for u in &imgs {
                                self.request_showcase_image(Some(u.as_str()));
                            }
                            self.showcase_detail = Some(b);
                        }
                        Err(e) => {
                            self.toast(e, ToastKind::Error);
                        }
                    }
                }
                BgEvent::ShowcasePublished(res) => {
                    self.showcase_publish.busy = false;
                    match res {
                        Ok(b) => {
                            let code = b.code.clone();
                            self.showcase_publish = ShowcasePublishDraft::default();
                            self.showcase_detail = Some(b);
                            self.toast(
                                format!("Сборка опубликована! Код: {}", code),
                                ToastKind::Success,
                            );
                            self.refresh_showcase();
                        }
                        Err((missing, msg)) => {
                            self.showcase_publish.missing_mods = missing;
                            self.showcase_publish.error = Some(msg);
                        }
                    }
                }
                BgEvent::ShowcaseUpdated(res) => {
                    self.showcase_detail_busy = false;
                    self.showcase_edit.busy = false;
                    match res {
                        Ok(b) => {
                            self.showcase_edit.open = false;
                            let av = b.avatar_url.clone();
                            let bn = b.banner_url.clone();
                            let imgs: Vec<String> =
                                b.images.iter().map(|i| i.url.clone()).collect();
                            self.request_showcase_image(av.as_deref());
                            self.request_showcase_image(bn.as_deref());
                            for u in &imgs {
                                self.request_showcase_image(Some(u.as_str()));
                            }
                            self.showcase_detail = Some(b);
                            self.toast("Сборка обновлена", ToastKind::Success);
                            self.refresh_showcase();
                        }
                        Err(e) => {
                            self.toast(e, ToastKind::Error);
                        }
                    }
                }
                BgEvent::ShowcaseDeleted(code, res) => match res {
                    Ok(()) => {
                        self.showcase_confirm_delete = None;
                        if self
                            .showcase_detail
                            .as_ref()
                            .is_some_and(|d| d.code == code)
                        {
                            self.showcase_detail = None;
                        }
                        self.showcase_list.retain(|b| b.code != code);
                        self.toast("Сборка удалена из витрины", ToastKind::Success);
                        self.refresh_showcase();
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::ShowcaseLikeToggled(code, Ok(resp)) => {
                    for b in &mut self.showcase_list {
                        if b.code == code {
                            b.liked_by_me = resp.liked;
                            b.likes_count = resp.likes_count;
                        }
                    }
                    if let Some(ref mut d) = self.showcase_detail {
                        if d.code == code {
                            d.liked_by_me = resp.liked;
                            d.likes_count = resp.likes_count;
                        }
                    }
                }
                BgEvent::ShowcaseLikeToggled(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::ShowcaseCommentsUpdated(code, res) => {
                    self.showcase_comment_busy = false;
                    match res {
                        Ok(comments) => {
                            self.showcase_comment_input.clear();
                            self.showcase_comment_error = None;
                            let visible_cnt =
                                comments.iter().filter(|c| c.status == "visible").count() as u64;
                            if let Some(ref mut d) = self.showcase_detail {
                                if d.code == code {
                                    d.comments = comments;
                                    d.comments_count = visible_cnt;
                                }
                            }
                            for b in &mut self.showcase_list {
                                if b.code == code {
                                    b.comments_count = visible_cnt;
                                }
                            }
                        }
                        Err(e) => {
                            self.showcase_comment_error = Some(e);
                        }
                    }
                }
                BgEvent::ShowcaseFollowToggled(username, Ok(resp)) => {
                    for b in &mut self.showcase_list {
                        if b.owner_name.eq_ignore_ascii_case(&username) {
                            b.author_followed = resp.following;
                        }
                    }
                    if let Some(ref mut d) = self.showcase_detail {
                        if d.owner_name.eq_ignore_ascii_case(&username) {
                            d.author_followed = resp.following;
                        }
                    }
                    if let Some(ref mut p) = self.feed_profile {
                        if p.username.eq_ignore_ascii_case(&username) {
                            p.is_following = resp.following;
                            p.followers_count = resp.followers_count;
                        }
                    }
                    self.toast(
                        if resp.following {
                            format!("Вы подписались на {}", username)
                        } else {
                            format!("Подписка на {} отменена", username)
                        },
                        ToastKind::Info,
                    );
                }
                BgEvent::ShowcaseFollowToggled(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::CoopRoomsLoaded(res) => {
                    self.coop_busy = false;
                    if let Ok(data) = res {
                        let ready_codes: std::collections::HashSet<String> = data
                            .friend_rooms
                            .iter()
                            .filter(|r| r.ready)
                            .map(|r| r.code.clone())
                            .collect();
                        if self.notif_coop_seeded && self.cfg.notify_friend_coop_started {
                            for room in &data.friend_rooms {
                                if room.ready && !self.seen_coop_codes.contains(&room.code) {
                                    let bname = if room.build_name.trim().is_empty() {
                                        "кооп-мир"
                                    } else {
                                        room.build_name.trim()
                                    };
                                    crate::core::notify::send_system_notification(
                                        "Milwhy: сервер друга запустился",
                                        &format!(
                                            "{} открыл {} (код {})",
                                            room.owner_name, bname, room.code
                                        ),
                                    );
                                }
                            }
                        }
                        self.seen_coop_codes = ready_codes;
                        self.notif_coop_seeded = true;
                        self.coop_quota = Some(data.quota);
                        self.coop_my_rooms = data.my_rooms;
                        self.coop_friend_rooms = data.friend_rooms;
                    }
                }
                BgEvent::CoopRoomCreated(res) => match res {
                    Ok(resp) => {
                        let code = resp.room.code.clone();
                        self.coop_quota = Some(resp.quota);
                        self.coop_my_rooms.insert(0, resp.room);
                        self.toast(
                            format!(
                                "Кооп-комната {} создана! Запустите мир и нажмите «Открыть для сети»",
                                code
                            ),
                            ToastKind::Success,
                        );
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::CoopRoomUpdated(res) => match res {
                    Ok(room) => {
                        let addr = room.address.clone();
                        if let Some(slot) = self
                            .coop_my_rooms
                            .iter_mut()
                            .find(|r| r.code == room.code)
                        {
                            *slot = room;
                        } else {
                            self.coop_my_rooms.insert(0, room);
                        }
                        if !addr.is_empty() {
                            self.toast(
                                format!("Кооп-сервер онлайн: {}", addr),
                                ToastKind::Success,
                            );
                        }
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::CoopRoomClosed(code, res) => match res {
                    Ok(q) => {
                        self.coop_quota = Some(q);
                        self.coop_my_rooms.retain(|r| r.code != code);
                        self.toast(format!("Комната {} закрыта", code), ToastKind::Info);
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::CoopJoinResolved(res) => match res {
                    Ok(target) => {
                        self.coop_join_code.clear();
                        self.connect_to_friend(target.host, target.port, target.mc_version);
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::E4mcInstalled(res) => {
                    self.coop_install_busy = false;
                    match res {
                        Ok(msg) => {
                            self.toast(msg, ToastKind::Success);
                            self.refresh_mods_cache();
                        }
                        Err(e) => self.toast(format!("Ошибка e4mc: {}", e), ToastKind::Error),
                    }
                }
                BgEvent::ActivityFeedLoaded(res) => {
                    self.activity_busy = false;
                    self.activity_loaded_once = true;
                    match res {
                        Ok(data) => {
                            for it in &data.items {
                                self.request_skin_with_url(&it.username, it.skin_url.clone());
                                self.request_remote_avatar_url(
                                    &it.username,
                                    it.avatar_url.as_deref(),
                                );
                                if it.image_url.is_some() {
                                    self.request_showcase_image(it.image_url.as_deref());
                                }
                            }
                            self.activity_friends_count = data.friends_count;
                            self.activity_items = data.items;
                            self.activity_error = None;
                        }
                        Err(e) => {
                            self.activity_error = Some(e);
                        }
                    }
                }
                BgEvent::DmConvsLoaded(res) => {
                    self.dm_busy = false;
                    if let Ok(data) = res {
                        if data.unread_total > self.dm_unread_total
                            && self.any_notif_enabled()
                            && self.dm_unread_total > 0
                        {
                            crate::core::notify::send_system_notification(
                                "Milwhy: новое сообщение",
                                &format!("Непрочитанных сообщений: {}", data.unread_total),
                            );
                        }
                        for c in &data.conversations {
                            self.request_skin_with_url(&c.username, c.skin_url.clone());
                            self.request_remote_avatar_url(&c.username, c.avatar_url.as_deref());
                        }
                        self.dm_unread_total = data.unread_total;
                        self.dm_conversations = data.conversations;
                    }
                }
                BgEvent::DmThreadLoaded(peer, res) => {
                    self.dm_send_busy = false;
                    match res {
                        Ok(data) => {
                            if self.dm_active_peer.eq_ignore_ascii_case(&peer) {
                                self.dm_messages = data.messages;
                                self.dm_input.clear();
                            }
                            self.refresh_dm_conversations();
                        }
                        Err(e) => self.toast(e, ToastKind::Error),
                    }
                }
                BgEvent::DmDeleted(peer, Ok(())) => {
                    if !peer.is_empty() {
                        self.open_dm_peer(peer);
                    }
                }
                BgEvent::DmDeleted(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::LobbiesLoaded(res) => {
                    self.lobbies_busy = false;
                    if let Ok(list) = res {
                        self.lobbies = list;
                    }
                }
                BgEvent::LobbyUpdated(res) => match res {
                    Ok(lobby) => {
                        if let Some(slot) = self.lobbies.iter_mut().find(|l| l.id == lobby.id) {
                            *slot = lobby;
                        } else {
                            self.lobbies.insert(0, lobby);
                        }
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::LobbyRemoved(lid, Ok(())) => {
                    self.lobbies.retain(|l| l.id != lid);
                }
                BgEvent::LobbyRemoved(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::ThemesLoaded(res) => {
                    self.themes_busy = false;
                    match res {
                        Ok(list) => {
                            for t in &list {
                                self.request_showcase_image(t.avatar_url.as_deref());
                            }
                            self.themes_list = list;
                            self.themes_error = None;
                        }
                        Err(e) => self.themes_error = Some(e),
                    }
                }
                BgEvent::ThemeQuotaLoaded(Ok(q)) => {
                    self.themes_quota = Some(q);
                }
                BgEvent::ThemeQuotaLoaded(Err(_)) => {}
                BgEvent::ThemeDetailLoaded(res) => match res {
                    Ok(t) => {
                        self.request_showcase_image(t.avatar_url.as_deref());
                        self.theme_detail = Some(t);
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::ThemePublished(res) => {
                    self.theme_publish.busy = false;
                    match res {
                        Ok(t) => {
                            self.request_showcase_image(t.avatar_url.as_deref());
                            self.theme_publish = ThemePublishDraft::default();
                            self.theme_detail = Some(t);
                            self.toast("Тема опубликована в сообществе!", ToastKind::Success);
                            self.refresh_themes();
                        }
                        Err(e) => self.theme_publish.error = Some(e),
                    }
                }
                BgEvent::ThemeDeleted(tid, Ok(())) => {
                    if self.theme_detail.as_ref().is_some_and(|d| d.id == tid) {
                        self.theme_detail = None;
                    }
                    self.themes_list.retain(|t| t.id != tid);
                    self.toast("Тема удалена", ToastKind::Success);
                    self.refresh_themes();
                }
                BgEvent::ThemeDeleted(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::ThemeInstalled(res) => match res {
                    Ok(resp) => {
                        if let Ok(mut ct) = serde_json::from_value::<
                            crate::models::config::CustomTheme,
                        >(resp.theme)
                        {
                            ct.enabled = true;
                            self.cfg.custom_theme = ct;
                            self.save_cfg();
                            let pal = Palette::from_config(&self.cfg, ctx.input(|i| i.time));
                            self.rebuild_theme_textures(ctx, &pal);
                            self.toast(
                                format!("Тема «{}» установлена!", resp.name),
                                ToastKind::Success,
                            );
                        } else {
                            self.toast("Некорректный формат темы", ToastKind::Error);
                        }
                    }
                    Err(e) => self.toast(e, ToastKind::Error),
                },
                BgEvent::ThemeRated(tid, Ok(r)) => {
                    for t in &mut self.themes_list {
                        if t.id == tid {
                            t.avg_rating = r.avg_rating;
                            t.ratings_count = r.ratings_count;
                            t.my_rating = r.my_rating;
                        }
                    }
                    if let Some(ref mut d) = self.theme_detail {
                        if d.id == tid {
                            d.avg_rating = r.avg_rating;
                            d.ratings_count = r.ratings_count;
                            d.my_rating = r.my_rating;
                        }
                    }
                }
                BgEvent::ThemeRated(_, Err(e)) => self.toast(e, ToastKind::Error),
                BgEvent::ThemeCommentsUpdated(tid, res) => {
                    self.theme_comment_busy = false;
                    match res {
                        Ok(comments) => {
                            self.theme_comment_input.clear();
                            self.theme_comment_error = None;
                            let vis = comments.iter().filter(|c| c.status == "visible").count()
                                as u64;
                            if let Some(ref mut d) = self.theme_detail {
                                if d.id == tid {
                                    d.comments = comments;
                                    d.comments_count = vis;
                                }
                            }
                            for t in &mut self.themes_list {
                                if t.id == tid {
                                    t.comments_count = vis;
                                }
                            }
                        }
                        Err(e) => self.theme_comment_error = Some(e),
                    }
                }
                BgEvent::PlaytimeSynced(Ok(data)) => {
                    self.achievements = Some(data);
                }
                BgEvent::PlaytimeSynced(Err(_)) => {}
                BgEvent::SyncPulled(res) => {
                    self.sync_busy = false;
                    match res {
                        Ok(state) => {
                            let n = self.apply_cloud_sync_state(&state);
                            self.cfg.last_cloud_sync_at = crate::core::discord_rpc::unix_now_secs();
                            self.save_cfg();
                            if let Some((theme, settings)) = self.cloud_sync_payload() {
                                self.last_sync_sig = format!("{}|{}", theme, settings);
                            }
                            self.sync_status = Some(format!(
                                "Загружено из облака: {}",
                                if n == 0 {
                                    "нет сохранённых настроек".to_string()
                                } else {
                                    format!("параметров {}", n)
                                }
                            ));
                        }
                        Err(e) => {
                            self.sync_status = Some(format!("Ошибка облака: {}", e));
                            self.cfg.last_cloud_sync_at = crate::core::discord_rpc::unix_now_secs();
                            self.save_cfg();
                        }
                    }
                }
                BgEvent::SyncPushed(res) => {
                    self.sync_busy = false;
                    match res {
                        Ok(_) => {
                            self.cfg.last_cloud_sync_at = crate::core::discord_rpc::unix_now_secs();
                            self.save_cfg();
                            if let Some((theme, settings)) = self.cloud_sync_payload() {
                                self.last_sync_sig = format!("{}|{}", theme, settings);
                            }
                            self.sync_status =
                                Some("Тема и настройки сохранены в облако".to_string());
                        }
                        Err(e) => {
                            self.sync_status = Some(format!("Ошибка облака: {}", e));
                            self.cfg.last_cloud_sync_at = crate::core::discord_rpc::unix_now_secs();
                            self.save_cfg();
                        }
                    }
                }
                BgEvent::MonitorAiDone(res) => {
                    let mut saved_thread: Option<AiChatThread> = None;
                    if let Some(ref mut report) = self.monitor_report {
                        report.ai_loading = false;
                        match res {
                            Ok(resp) => {
                                report.ai_text = resp.analysis.clone();
                                report.ai_actions = resp.actions.clone();
                                report.ai_error = None;
                                if let Some(ref mut u) = self.milwhy_user {
                                    u.monitor_trial_used = resp.trial_used;
                                    u.has_plus = resp.has_plus;
                                }
                                saved_thread = Some(AiChatThread {
                                    id: format!("mon_{}", unix_now_secs()),
                                    title: format!("Мониторинг: {}", report.build_id),
                                    kind: "monitor".to_string(),
                                    build_id: report.build_id.clone(),
                                    mc_version: report.mc_version.clone(),
                                    created_at: unix_now_secs(),
                                    messages: vec![AiChatMessage {
                                        role: "assistant".to_string(),
                                        text: resp.analysis,
                                    }],
                                    actions: resp.actions,
                                });
                            }
                            Err(err) => {
                                report.ai_error = Some(err);
                            }
                        }
                    }
                    if let Some(th) = saved_thread {
                        let id = th.id.clone();
                        self.ai_chats.insert(0, th);
                        self.ai_active_chat_id = Some(id);
                        perf_monitor::save_ai_chats(&self.ai_chats);
                    }
                }
                BgEvent::AiChatReplied(chat_id, res) => {
                    self.ai_chat_busy = false;
                    match res {
                        Ok(reply) => {
                            if let Some(ref mut u) = self.milwhy_user {
                                if let Some(used) = reply.plus_ai_used {
                                    u.plus_ai_used = used;
                                }
                                if let Some(lim) = reply.plus_ai_limit {
                                    u.plus_ai_limit = lim;
                                }
                                if let Some(unlim) = reply.plus_ai_unlimited {
                                    u.plus_ai_unlimited = unlim;
                                }
                                if let Some(reset_at) = reply.plus_ai_reset_at {
                                    u.plus_ai_reset_at = reset_at;
                                }
                            }
                            if let Some(th) = self.ai_chats.iter_mut().find(|c| c.id == chat_id) {
                                th.messages.push(AiChatMessage {
                                    role: "assistant".to_string(),
                                    text: reply.answer,
                                });
                            }
                            perf_monitor::save_ai_chats(&self.ai_chats);
                        }
                        Err(err) => {
                            self.toast(err, ToastKind::Error);
                        }
                    }
                }
                BgEvent::Log(line) => {
                    if self.monitor_session_active {
                        if let Some(fps) = perf_monitor::parse_fps_from_log(&line) {
                            self.monitor_last_fps = Some(fps);
                        }
                        let lower = line.to_lowercase();
                        if lower.contains("can't keep up") || lower.contains("outofmemory") {
                            self.monitor_lag_warnings += 1;
                        }
                        if self.monitor_logs.len() < 4000 {
                            self.monitor_logs.push(line.clone());
                        }
                    }
                    if let Some((h, p)) = parse_server_connect(&line) {
                        if self.active_server.as_ref() != Some(&(h.clone(), p)) {
                            self.active_server = Some((h, p));
                            self.push_milwhy_presence();
                        }
                    }
                    if let Some(e4mc_addr) = parse_e4mc_address(&line) {
                        if let Some(waiting_code) = self
                            .coop_my_rooms
                            .iter()
                            .find(|r| r.address.is_empty() || r.address != e4mc_addr)
                            .map(|r| r.code.clone())
                        {
                            self.start_update_coop_address(waiting_code, e4mc_addr);
                        }
                    } else if is_server_disconnect(&line) && self.active_server.is_some() {
                        self.active_server = None;
                        self.push_milwhy_presence();
                    }
                    self.push_log(line);
                }
            }
        }
    }
}

impl MilwhyApp {
    fn show_perf_warning_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(report) = self.perf_warning.clone() else {
            return;
        };
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("perf_warn_dim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(170),
                );
            });

        let mut apply_rec = false;
        let mut ignore_go = false;
        let mut cancel = false;

        egui::Window::new("perf_warning_modal")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(470.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.3_f32, p.warning.gamma_multiply(0.8)))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        ir,
                        egui::CornerRadius::same(8),
                        p.warning.gamma_multiply(0.18),
                    );
                    icons::draw(ui.painter(), ir.shrink(7.0), Icon::Alert, p.warning, 1.7);
                    ui.label(
                        egui::RichText::new("Выбранные параметры снижают FPS")
                            .font(bold_font(15.5))
                            .color(p.text),
                    );
                });
                ui.add_space(12.0);
                for reason in &report.reasons {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("•")
                                .font(bold_font(13.0))
                                .color(p.warning),
                        );
                        ui.label(egui::RichText::new(reason).size(12.0).color(p.text_muted));
                    });
                }
                ui.add_space(14.0);
                crate::theme::toggle_row(
                    ui,
                    &mut self.perf_dont_show_again,
                    "Больше не показывать",
                    p,
                );
                ui.add_space(16.0);
                ui.horizontal_wrapped(|ui| {
                    if crate::theme::action_button(
                        ui,
                        Some(Icon::Bolt),
                        "Использовать рекомендуемые",
                        egui::Vec2::new(210.0, 34.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        apply_rec = true;
                    }
                    if crate::theme::action_button(
                        ui,
                        Some(Icon::Play),
                        "Игнорировать",
                        egui::Vec2::new(124.0, 34.0),
                        p.card,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        true,
                    )
                    .clicked()
                    {
                        ignore_go = true;
                    }
                    if crate::theme::action_button(
                        ui,
                        Some(Icon::Close),
                        "Отмена",
                        egui::Vec2::new(82.0, 34.0),
                        p.surface,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border),
                        true,
                    )
                    .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        if apply_rec {
            if let Some(gpu) = report.rec_gpu {
                self.cfg.gpu_mode = gpu;
            }
            if let Some(mem) = report.rec_memory_mb {
                self.cfg.auto_memory = false;
                self.cfg.memory_mb = mem;
            }
            if let Some(jvm) = report.rec_jvm {
                self.cfg.jvm_preset = jvm;
            }
            if let Some(gm) = report.rec_gamemode {
                self.cfg.use_gamemode = gm;
            }
            if let Some(mx) = report.rec_max_xms {
                self.cfg.max_xms = mx;
            }
            if self.perf_dont_show_again {
                self.cfg.suppress_perf_warning = true;
            }
            self.save_cfg();
            self.perf_warning = None;
            self.toast("Применены рекомендуемые настройки", ToastKind::Success);
            self.start_install_or_launch_inner(true);
        } else if ignore_go {
            if self.perf_dont_show_again {
                self.cfg.suppress_perf_warning = true;
                self.save_cfg();
            }
            self.perf_warning = None;
            self.start_install_or_launch_inner(true);
        } else if cancel {
            self.perf_warning = None;
        }
    }

    fn show_folder_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(draft) = self.folder_modal.clone() else {
            return;
        };
        let mut pick = false;
        let mut create = false;
        let mut cancel = false;
        let icon_tex = self.folder_icon_textures.get(&draft.id).cloned();
        let mut name = draft.name.clone();

        egui::Window::new("folder_modal")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(420.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.2_f32, p.border_bright))
                    .corner_radius(egui::CornerRadius::same(p.radius.saturating_add(2).min(22)))
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        ir,
                        egui::CornerRadius::same(8),
                        p.accent.gamma_multiply(0.18),
                    );
                    icons::draw(ui.painter(), ir.shrink(7.0), Icon::Folder, p.accent, 1.7);
                    ui.label(
                        egui::RichText::new("Новая папка сборок")
                            .font(bold_font(16.0))
                            .color(p.text),
                    );
                });
                ui.add_space(12.0);
                ui.label(egui::RichText::new("Название").size(11.0).color(p.text_dim));
                if styled_input(ui, &mut name, ui.available_width(), false, p).changed() {
                    if let Some(d) = self.folder_modal.as_mut() {
                        d.name = name.clone();
                    }
                }
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Картинка папки")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.horizontal(|ui| {
                    let (pr, _) = ui.allocate_exact_size(Vec2::splat(64.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(pr, egui::CornerRadius::same(12), p.card);
                    if let Some(tex) = &icon_tex {
                        ui.painter().image(
                            tex.id(),
                            pr.shrink(4.0),
                            egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    } else {
                        icons::draw(
                            ui.painter(),
                            pr.shrink(18.0),
                            Icon::Image,
                            p.text_muted,
                            1.6,
                        );
                    }
                    ui.painter().rect_stroke(
                        pr,
                        egui::CornerRadius::same(12),
                        egui::Stroke::new(1.0_f32, p.border),
                        egui::StrokeKind::Inside,
                    );
                    if action_button(
                        ui,
                        Some(Icon::Image),
                        if draft.pick_busy {
                            "Загрузка..."
                        } else if icon_tex.is_some() {
                            "Другая картинка"
                        } else {
                            "Выбрать картинку"
                        },
                        Vec2::new(168.0, 32.0),
                        p.card,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        !draft.pick_busy,
                    )
                    .clicked()
                    {
                        pick = true;
                    }
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Сборки в папке")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.horizontal_wrapped(|ui| {
                    for b in &draft.builds {
                        draw_badge(ui, b, p.accent, p.accent_soft);
                    }
                });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if action_button(
                        ui,
                        Some(Icon::Check),
                        "Создать папку",
                        Vec2::new(150.0, 34.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        create = true;
                    }
                    if action_button(
                        ui,
                        Some(Icon::Close),
                        "Отмена",
                        Vec2::new(104.0, 34.0),
                        p.surface,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border_bright),
                        true,
                    )
                    .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        if pick {
            self.pick_folder_icon();
        } else if create {
            if let Some(d) = self.folder_modal.as_mut() {
                d.name = name;
            }
            self.submit_folder_modal();
        } else if cancel {
            self.folder_modal = None;
        }
    }

    fn show_delete_build_confirm_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some(target_id) = self.confirm_delete_build.clone() else {
            return;
        };
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("del_build_dim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(150),
                );
            });

        let mut confirm = false;
        let mut cancel = false;
        egui::Window::new("confirm_delete_build")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(380.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.2_f32, p.danger.gamma_multiply(0.7)))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(22)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(30.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        ir,
                        egui::CornerRadius::same(8),
                        p.danger.gamma_multiply(0.18),
                    );
                    icons::draw(ui.painter(), ir.shrink(7.0), Icon::Trash, p.danger, 1.7);
                    ui.label(
                        egui::RichText::new("Удалить сборку?")
                            .font(bold_font(16.0))
                            .color(p.text),
                    );
                });
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(format!("«{}» будет удалена с диска.", target_id))
                        .size(12.5)
                        .color(p.text_muted),
                );
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    if crate::theme::action_button(
                        ui,
                        Some(Icon::Trash),
                        "Да",
                        egui::Vec2::new(112.0, 34.0),
                        p.danger,
                        blend(p.danger, egui::Color32::WHITE, 0.14),
                        egui::Color32::WHITE,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        confirm = true;
                    }
                    if crate::theme::action_button(
                        ui,
                        Some(Icon::Close),
                        "Отмена",
                        egui::Vec2::new(112.0, 34.0),
                        p.card,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        true,
                    )
                    .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        if confirm {
            self.confirm_delete_build = None;
            match crate::core::mojang::delete_version(&self.cfg.game_dir_path(), &target_id) {
                Ok(()) => {
                    self.profiles.profiles.remove(&target_id);
                    self.profiles.remove_build_from_folders(&target_id);
                    self.build_icon_textures.remove(&target_id);
                    self.save_profiles();
                    if self.cfg.selected_version.as_deref() == Some(target_id.as_str()) {
                        self.cfg.selected_version = None;
                        self.save_cfg();
                    }
                    self.refresh_local_versions();
                    if self.page == Page::Mods {
                        self.page = Page::Builds;
                    }
                    self.toast(format!("Удалена: {}", target_id), ToastKind::Info);
                }
                Err(e) => self.toast(e, ToastKind::Error),
            }
        } else if cancel {
            self.confirm_delete_build = None;
        }
    }

    fn show_first_run_modal(&mut self, ctx: &egui::Context, p: &Palette) {
        let home = directories::BaseDirs::new()
            .map(|d| d.home_dir().to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("/home/user"));
        let mc_path = home.join(".minecraft").to_string_lossy().to_string();
        let milwhy_path = home.join(".milwhy").to_string_lossy().to_string();

        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("first_run_dim"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(175),
                );
            });

        let mut picked: Option<String> = None;
        egui::Window::new("first_run_window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(500.0)
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.2_f32, p.border_bright))
                    .corner_radius(egui::CornerRadius::same(16))
                    .inner_margin(egui::Margin::same(26)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some(tex) = &self.logo_tex {
                        let (lr, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(48.0), egui::Sense::hover());
                        ui.painter().image(
                            tex.id(),
                            lr,
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                    }
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Какой путь вы хотите использовать для лаунчера?")
                            .font(bold_font(17.0))
                            .color(p.text),
                    );
                });
                ui.add_space(18.0);

                ui.columns(2, |cols| {
                    if path_choice_card(
                        &mut cols[0],
                        p,
                        "~/.minecraft",
                        &mc_path,
                        "Общая с Legacy Launcher",
                    )
                    .clicked()
                    {
                        picked = Some(mc_path.clone());
                    }
                    if path_choice_card(
                        &mut cols[1],
                        p,
                        "~/.milwhy",
                        &milwhy_path,
                        "Отдельная папка Milwhy",
                    )
                    .clicked()
                    {
                        picked = Some(milwhy_path.clone());
                    }
                });
            });

        if let Some(path) = picked {
            let _ = std::fs::create_dir_all(&path);
            self.cfg.game_dir = path;
            self.cfg.first_run_done = true;
            self.save_cfg();
            self.refresh_local_versions();
            self.refresh_mods_cache();
            self.toast("Папка игры сохранена", ToastKind::Success);
        }
    }
}

fn path_choice_card(
    ui: &mut egui::Ui,
    p: &Palette,
    title: &str,
    full_path: &str,
    sub: &str,
) -> egui::Response {
    let desired = egui::Vec2::new(ui.available_width(), 112.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let ht = ease_out(
        ui.ctx()
            .animate_bool_with_time(resp.id, resp.hovered(), 0.18),
    );
    let cr = egui::CornerRadius::same(13);
    let fill = blend(p.card, p.accent_deep, ht);
    let border = blend(p.border_bright, p.accent, ht);
    ui.painter().rect_filled(rect, cr, fill);
    ui.painter().rect_stroke(
        rect,
        cr,
        egui::Stroke::new(1.2_f32 + ht * 0.5, border),
        egui::StrokeKind::Inside,
    );
    let ir = egui::Rect::from_center_size(
        egui::Pos2::new(rect.center().x, rect.top() + 30.0),
        egui::Vec2::splat(24.0),
    );
    icons::draw(
        ui.painter(),
        ir,
        Icon::Folder,
        blend(p.text_muted, p.accent, ht),
        1.7,
    );
    ui.painter().text(
        egui::Pos2::new(rect.center().x, rect.top() + 60.0),
        egui::Align2::CENTER_CENTER,
        title,
        bold_font(15.0),
        p.text,
    );
    ui.painter().text(
        egui::Pos2::new(rect.center().x, rect.top() + 80.0),
        egui::Align2::CENTER_CENTER,
        sub,
        egui::FontId::proportional(11.0),
        p.text_muted,
    );
    ui.painter().text(
        egui::Pos2::new(rect.center().x, rect.top() + 97.0),
        egui::Align2::CENTER_CENTER,
        full_path,
        egui::FontId::proportional(9.5),
        p.text_dim,
    );
    resp
}

impl eframe::App for MilwhyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events(ctx);

        if self.monitor_session_active {
            let due = self
                .monitor_last_sample
                .map(|t| t.elapsed() >= Duration::from_secs(1))
                .unwrap_or(true);
            if due {
                if let Some(pid) = self.running_child.as_ref().map(|c| c.id()) {
                    let (cpu_pct, ram_mb, next_prev) =
                        perf_monitor::sample_process(pid, self.monitor_prev_ticks);
                    self.monitor_prev_ticks = next_prev;
                    let elapsed_secs = self
                        .monitor_session_started_at
                        .map(|t| t.elapsed().as_secs_f32())
                        .unwrap_or(0.0);
                    if self.monitor_samples.len() < 3600 {
                        self.monitor_samples.push(MonitorSample {
                            elapsed_secs,
                            cpu_pct,
                            ram_mb,
                            fps: self.monitor_last_fps,
                        });
                    }
                    self.monitor_last_sample = Some(Instant::now());
                }
            }
        }

        if self.last_discord_poll.elapsed() > Duration::from_secs(2) {
            self.sync_discord_rpc();
            self.last_discord_poll = Instant::now();
        }
        if self.milwhy_access_token.is_some()
            && self
                .milwhy_presence_last_push
                .map(|t| t.elapsed() > Duration::from_secs(20))
                .unwrap_or(true)
        {
            self.push_milwhy_presence();
        }

        if self
            .milwhy_restore_failed_at
            .is_some_and(|t| t.elapsed() > Duration::from_secs(15))
        {
            self.milwhy_restore_failed_at = None;
            if self.milwhy_access_token.is_none() {
                self.restore_milwhy_session();
            }
        }

        let now_time = ctx.input(|i| i.time);
        let p = Palette::from_config(&self.cfg, now_time);
        let sig = theme_signature(&self.cfg);
        if self.last_theme_sig != sig {
            apply_visuals(ctx, &p);
            self.rebuild_theme_textures(ctx, &p);
            self.last_theme_sig = sig;
        }
        if self.cfg.cloud_sync_enabled && self.milwhy_access_token.is_some() && !self.sync_busy {
            if let Some((theme, settings)) = self.cloud_sync_payload() {
                let sync_sig = format!("{}|{}", theme, settings);
                if self.last_sync_sig.is_empty() {
                    self.last_sync_sig = sync_sig;
                } else if self.last_sync_sig != sync_sig
                    && unix_now_secs().saturating_sub(self.cfg.last_cloud_sync_at) > 4
                {
                    self.start_push_cloud_sync();
                }
            }
        }

        if self.last_rss_poll.elapsed() > Duration::from_millis(1500) {
            self.launcher_rss_mb = launcher_rss_mb();
            match self.rss_after_cleanup {
                None => self.rss_after_cleanup = Some(self.launcher_rss_mb),
                Some(base)
                    if self.launcher_rss_mb > base + 4.0
                        && (!cfg!(windows)
                            || self.last_cleanup.elapsed() > Duration::from_secs(30)
                            || base == 0.0) =>
                {
                    self.last_cleanup = Instant::now();
                    thread::spawn(crate::core::memory::release_unused);
                    self.rss_after_cleanup = None;
                }
                Some(_) => {}
            }
            self.last_rss_poll = Instant::now();
        }

        let cur_inst = self.active_instance_dir().to_string_lossy().to_string();
        if cur_inst != self.last_scanned_instance {
            self.refresh_mods_cache();
        }

        if let Some(t) = &self.toast {
            if t.created_at.elapsed() > Duration::from_secs_f32(4.2) {
                self.toast = None;
            }
        }

        if self.task_busy
            || self.syncing_manifest
            || self.ely_busy
            || self.ms_busy
            || self.java_dl_busy.is_some()
            || self.fabric_busy
            || self.create_busy
            || self.installing_loader_busy
            || self.catalog_loading.is_some()
            || self.mr_busy
            || self.mr_installing_id.is_some()
            || self.running_child.is_some()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if self.cfg.custom_theme.enabled
            && self.cfg.custom_theme.animate
            && self.cfg.custom_theme.use_gradient
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.page == Page::Console && self.running_child.is_none() {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.page == Page::Home && self.cfg.animated_banner {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        let s = tr(self.cfg.language);

        if self.page == Page::Dev && !self.is_dev_owner() {
            self.page = Page::Home;
        }
        self.mascot.begin_frame(ctx, self.page);
        ui::sidebar::show(self, ctx, &p, &s);

        ui::bottom_dock::show(self, ctx, &p, &s);

        ui::topbar::show(self, ctx, &p, &s);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(22, 18)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                draw_corner_pixels(ui.painter(), panel_rect, &p);
                match self.page {
                    Page::Home => ui::home::show(self, ui, &p, &s),
                    Page::Builds => ui::versions::show_builds_page(self, ui, &p, &s),
                    Page::Versions => ui::versions::show(self, ui, &p, &s),
                    Page::Friends => ui::friends::show(self, ui, &p, &s),
                    Page::Feed => ui::feed::show(self, ui, &p, &s),
                    Page::Accounts => ui::accounts::show(self, ui, &p, &s),
                    Page::Mods => ui::mods::show(self, ui, &p, &s),
                    Page::Console => ui::console::show(self, ui, &p, &s),
                    Page::Settings => ui::settings::show(self, ui, &p, &s),
                    Page::AiChat => ui::ai_chat::show(self, ui, &p, &s),
                    Page::Dev => ui::dev::show(self, ui, &p, &s),
                }
            });

        let mascot_blocked = !self.cfg.first_run_done
            || self.fabric_modal_open
            || self.create_modal_open
            || self.edit_modal_open
            || self.folder_modal.is_some()
            || self.confirm_delete_build.is_some()
            || self.perf_warning.is_some()
            || self.share_modal_open
            || self.history_modal_open
            || self.migration_modal_open
            || self.recovery_offer
            || self.migrate_report.is_some()
            || self.monitor_report.is_some();
        let dev_override = if self.is_dev_owner() {
            self.cfg.mascot.dev_season
        } else {
            None
        };
        self.mascot.set_dev_override(dev_override);
        let mascot_pos_changed =
            self.mascot
                .update_and_draw(ctx, self.page, &mut self.cfg.mascot, &p, mascot_blocked);
        if mascot_pos_changed {
            self.save_cfg();
        }

        if !self.cfg.first_run_done {
            self.show_first_run_modal(ctx, &p);
        }
        if self.fabric_modal_open {
            ui::versions::show_fabric_modal(self, ctx, &p);
        }
        if self.create_modal_open {
            ui::versions::show_create_profile_modal(self, ctx, &p);
        }
        if self.edit_modal_open {
            ui::versions::show_edit_profile_modal(self, ctx, &p);
        }
        if self.folder_modal.is_some() {
            self.show_folder_modal(ctx, &p);
        }
        if self.confirm_delete_build.is_some() {
            self.show_delete_build_confirm_modal(ctx, &p);
        }
        if self.perf_warning.is_some() {
            self.show_perf_warning_modal(ctx, &p);
        }
        if self.share_modal_open {
            ui::extras::show_share_modal(self, ctx, &p);
        }
        if self.history_modal_open {
            ui::extras::show_history_modal(self, ctx, &p);
        }
        if self.migration_modal_open {
            ui::extras::show_migration_modal(self, ctx, &p);
        }
        if self.recovery_offer {
            ui::extras::show_recovery_modal(self, ctx, &p);
        }
        if self.migrate_report.is_some() {
            ui::extras::show_migrate_report_modal(self, ctx, &p);
        }
        if self.monitor_report.is_some() {
            ui::extras::show_monitor_report_modal(self, ctx, &p);
        }

        if let Some(toast) = self.toast.clone() {
            let (accent, title, icon) = match toast.kind {
                ToastKind::Success => (p.success, "Успешно!", Icon::Check),
                ToastKind::Info => (p.info, "Информация", Icon::Info),
                ToastKind::Error => (p.danger, "Ошибка!", Icon::Close),
            };
            let bg_fill = if p.is_dark {
                blend(p.surface, accent, 0.16)
            } else {
                blend(egui::Color32::WHITE, accent, 0.12)
            };
            let age = toast.created_at.elapsed().as_secs_f32();
            let enter = ease_out((age / 0.24).clamp(0.0, 1.0));
            let exit = ease_out(((4.2 - age) / 0.30).clamp(0.0, 1.0));
            let vis = enter.min(exit);
            if age < 0.30 || age > 3.85 {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
            let slide_x = (1.0 - vis) * 34.0;
            egui::Area::new(egui::Id::new("milwhy_toast"))
                .anchor(
                    egui::Align2::RIGHT_TOP,
                    egui::Vec2::new(-18.0 + slide_x, 62.0),
                )
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(bg_fill.gamma_multiply(vis))
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            accent.gamma_multiply(0.55 * vis),
                        ))
                        .corner_radius(egui::CornerRadius::same(13))
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 8],
                            blur: 22,
                            spread: 0,
                            color: egui::Color32::from_black_alpha(
                                ((if p.is_dark { 140.0 } else { 35.0 }) * vis) as u8,
                            ),
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::Vec2::splat(26.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter().circle_filled(r.center(), 12.0, accent);
                                let icon_fg =
                                    if p.is_dark && toast.kind as u8 == ToastKind::Success as u8 {
                                        egui::Color32::from_rgb(8, 24, 16)
                                    } else {
                                        egui::Color32::WHITE
                                    };
                                icons::draw(ui.painter(), r.shrink(6.0), icon, icon_fg, 2.0);
                                ui.add_space(4.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.label(
                                        egui::RichText::new(title)
                                            .font(bold_font(12.5))
                                            .color(p.text),
                                    );
                                    ui.label(
                                        egui::RichText::new(&toast.message)
                                            .color(p.text_muted)
                                            .size(11.5),
                                    );
                                });
                            });
                        });
                });
        }
        self.snow.update_and_draw(
            ctx,
            self.is_dev_owner(),
            self.cfg.winter_snow_enabled,
            self.cfg.compact_sidebar,
        );
    }
}

fn required_java_major(mc_version: &str) -> u32 {
    let v = mc_version.trim();
    if v.starts_with("1.7")
        || v.starts_with("1.8")
        || v.starts_with("1.9")
        || v.starts_with("1.10")
        || v.starts_with("1.11")
        || v.starts_with("1.12")
        || v.starts_with("1.13")
        || v.starts_with("1.14")
        || v.starts_with("1.15")
        || v.starts_with("1.16")
    {
        8
    } else if v.starts_with("1.17")
        || v.starts_with("1.18")
        || v.starts_with("1.19")
        || v.starts_with("1.20.0")
        || v.starts_with("1.20.1")
        || v.starts_with("1.20.2")
        || v.starts_with("1.20.3")
        || v.starts_with("1.20.4")
    {
        17
    } else {
        21
    }
}

fn parse_server_connect(line: &str) -> Option<(String, u16)> {
    let idx = line.find("Connecting to ")?;
    let rest = line[idx + "Connecting to ".len()..].trim();
    let (raw_host, raw_port) = rest.split_once(',')?;
    let host = raw_host.trim().trim_end_matches('.').to_string();
    if host.is_empty() || host.contains(' ') {
        return None;
    }
    let port_str: String = raw_port
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let port = port_str.parse::<u16>().unwrap_or(25565);
    Some((host, port))
}

fn parse_e4mc_address(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    for suffix in [".e4mc.link", ".e4mc.world"] {
        if let Some(pos) = lower.find(suffix) {
            let end = pos + suffix.len();
            let before = &line[..pos];
            let start = before
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.'))
                .map(|i| i + 1)
                .unwrap_or(0);
            let candidate = line[start..end].trim().trim_matches('.').to_lowercase();
            if candidate.len() > suffix.len() + 1 {
                return Some(candidate);
            }
        }
    }
    None
}

fn is_server_disconnect(line: &str) -> bool {
    line.contains("Stopping!")
        || line.contains("Lost connection")
        || line.contains("Disconnected from server")
        || line.contains("Closing connection")
}
