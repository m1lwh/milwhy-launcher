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
    self, ApplyUpdatesResult, AuditReport, CrashAnalysis, UpdateCheckReport,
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
use crate::core::servers::{self, ServerStatus};
use crate::core::skin_server;
use crate::core::storage::{
    import_build_icon, import_custom_avatar, launcher_rss_mb, load_accounts, load_avatar_rgba,
    load_config, load_profiles, pick_archive_file, pick_image_file, pick_texture_file,
    save_accounts, save_config, save_profiles, total_system_ram_mb,
};
use crate::i18n::tr;
use crate::mascot::MascotController;
use crate::models::account::{Account, AccountType, AccountsStore};
use crate::models::config::{LauncherConfig, OnLaunchAction};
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
    Accounts,
    Mods,
    Console,
    Settings,
    Dev,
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
    ModDepsDone(Result<(usize, Vec<String>), String>),
    CrashAnalyzed(CrashAnalysis),
    SafeModeDone(Result<String, String>),
    ServerStatuses(Vec<ServerStatus>),
    InvitesLoaded(Result<ServerInvitesResponse, String>),
    InviteActionDone(Result<String, String>),
    AchievementsLoaded(Result<AchievementsResponse, String>),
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
        self.accounts
            .selected()
            .map(|a| {
                a.account_type == crate::models::account::AccountType::Milwhy
                    && a.username.eq_ignore_ascii_case("m1lwh")
            })
            .unwrap_or(false)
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
                self.record_session_playtime(&ver);
            }
            self.toast("Игра остановлена", ToastKind::Info);
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        if let Some(child) = self.running_child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                let code = status.code();
                self.running_child = None;
                self.active_server = None;
                let ver = self.running_version.take().unwrap_or_default();
                self.record_session_playtime(&ver);
                if self.milwhy_access_token.is_some() {
                    self.sync_playtime_to_cloud();
                }
                if code.unwrap_or(0) != 0 {
                    self.recovery_offer = true;
                }
                if self.cfg.on_launch == OnLaunchAction::Exit && code.unwrap_or(0) == 0 {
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
                    self.server_invites = ServerInvitesResponse::default();
                    self.incoming_builds.clear();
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
                        Ok(data) => self.server_invites = data,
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
                BgEvent::Log(line) => {
                    if let Some((h, p)) = parse_server_connect(&line) {
                        if self.active_server.as_ref() != Some(&(h.clone(), p)) {
                            self.active_server = Some((h, p));
                            self.push_milwhy_presence();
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
                    Page::Accounts => ui::accounts::show(self, ui, &p, &s),
                    Page::Mods => ui::mods::show(self, ui, &p, &s),
                    Page::Console => ui::console::show(self, ui, &p, &s),
                    Page::Settings => ui::settings::show(self, ui, &p, &s),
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
            || self.recovery_offer;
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

fn is_server_disconnect(line: &str) -> bool {
    line.contains("Stopping!")
        || line.contains("Lost connection")
        || line.contains("Disconnected from server")
        || line.contains("Closing connection")
}
