use crate::app::MilwhyApp;
use crate::core::ely::open_browser_url;
use crate::core::milwhy_api::MILWHY_SITE_URL;
use crate::theme::{action_button, blend, bold_font, draw_card_frame, icon_button, Palette};
use crate::ui::icons::{self, Icon};
use egui::epaint::{Mesh, Vertex};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, CursorIcon, Pos2, Rect, RichText, Sense, Shape,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use image::AnimationDecoder;
use std::time::Instant;

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
pub const MAX_GIF_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_GIF_FRAMES: usize = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureKind {
    Skin,
    Cape,
    CapeGif,
}

impl TextureKind {
    pub fn api_kind(self) -> &'static str {
        match self {
            TextureKind::Skin => "skin",
            TextureKind::Cape => "cape",
            TextureKind::CapeGif => "cape_gif",
        }
    }

    pub fn pick_kind(self) -> &'static str {
        match self {
            TextureKind::Skin => "skin",
            TextureKind::Cape => "cape",
            TextureKind::CapeGif => "cape_gif",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TextureKind::Skin => "Скин",
            TextureKind::Cape => "Плащ",
            TextureKind::CapeGif => "GIF-плащ",
        }
    }
}

#[derive(Clone)]
pub struct PreviewFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub delay_ms: u32,
}

#[derive(Clone)]
pub struct PreviewSkinData {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct PreviewRemote {
    pub uuid: String,
    pub model: String,
    pub skin: Option<PreviewSkinData>,
    pub cape: Option<Vec<PreviewFrame>>,
    pub cape_is_gif: bool,
    pub error: Option<String>,
}

pub struct SkinPreview {
    pub skin_tex: Option<TextureHandle>,
    pub skin_data: Option<PreviewSkinData>,
    pub cape_frames: Vec<PreviewFrame>,
    pub cape_tex: Option<TextureHandle>,
    pub cape_is_gif: bool,
    pub frame_index: usize,
    pub frame_since: Instant,
    pub frame_count: usize,
    pub yaw: f32,
    pub pitch: f32,
    pub walking: bool,
    pub slim: bool,
    pub walk_phase: f32,
    pub last_tick: Instant,
    pub picking: bool,
    pub busy_kind: Option<TextureKind>,
    pub loading: bool,
    pub loading_uuid: Option<String>,
    pub synced_uuid: Option<String>,
    pub needs_reload: bool,
    pub status: Option<(String, bool)>,
    pub skin_label: Option<String>,
    pub cape_label: Option<String>,
    pub gif_label: Option<String>,
}

impl SkinPreview {
    pub fn new() -> Self {
        Self {
            skin_tex: None,
            skin_data: None,
            cape_frames: Vec::new(),
            cape_tex: None,
            cape_is_gif: false,
            frame_index: 0,
            frame_since: Instant::now(),
            frame_count: 0,
            yaw: -0.42,
            pitch: 0.08,
            walking: true,
            slim: false,
            walk_phase: 0.0,
            last_tick: Instant::now(),
            picking: false,
            busy_kind: None,
            loading: false,
            loading_uuid: None,
            synced_uuid: None,
            needs_reload: false,
            status: None,
            skin_label: None,
            cape_label: None,
            gif_label: None,
        }
    }

    pub fn clear(&mut self) {
        self.skin_tex = None;
        self.skin_data = None;
        self.cape_frames.clear();
        self.cape_tex = None;
        self.cape_is_gif = false;
        self.frame_index = 0;
        self.frame_count = 0;
        self.synced_uuid = None;
        self.loading = false;
        self.loading_uuid = None;
        self.needs_reload = false;
        self.status = None;
        self.skin_label = None;
        self.cape_label = None;
        self.gif_label = None;
    }

    pub fn set_skin(&mut self, ctx: &egui::Context, data: PreviewSkinData, label: Option<String>) {
        let image = ColorImage::from_rgba_unmultiplied([data.width, data.height], &data.rgba);
        self.skin_tex =
            Some(ctx.load_texture("milwhy_preview_skin", image, TextureOptions::NEAREST));
        self.skin_data = Some(data);
        self.skin_label = label;
    }

    pub fn set_cape(
        &mut self,
        ctx: &egui::Context,
        frames: Vec<PreviewFrame>,
        is_gif: bool,
        label: Option<String>,
    ) {
        if frames.is_empty() {
            self.clear_cape();
            return;
        }
        let first = &frames[0];
        let image = ColorImage::from_rgba_unmultiplied([first.width, first.height], &first.rgba);
        self.cape_tex =
            Some(ctx.load_texture("milwhy_preview_cape", image, TextureOptions::NEAREST));
        self.frame_count = frames.len();
        self.frame_index = 0;
        self.frame_since = Instant::now();
        self.cape_is_gif = is_gif;
        self.cape_frames = frames;
        self.cape_label = label;
    }

    pub fn clear_cape(&mut self) {
        self.cape_frames.clear();
        self.cape_tex = None;
        self.cape_is_gif = false;
        self.frame_index = 0;
        self.frame_count = 0;
        self.cape_label = None;
        self.gif_label = None;
    }
}

pub fn decode_gif_frames(bytes: &[u8]) -> Result<Vec<PreviewFrame>, String> {
    if bytes.len() > MAX_GIF_BYTES {
        return Err("GIF-плащ превышает лимит 5 MB".to_string());
    }
    let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes))
        .map_err(|_| "Повреждённый GIF-файл".to_string())?;
    let frames = decoder
        .into_frames()
        .collect_frames()
        .map_err(|_| "Не удалось декодировать GIF-файл".to_string())?;
    if frames.is_empty() {
        return Err("GIF-файл не содержит кадров".to_string());
    }
    if frames.len() > MAX_GIF_FRAMES {
        return Err(format!("В GIF-плаще максимум {} кадров", MAX_GIF_FRAMES));
    }
    let mut out = Vec::with_capacity(frames.len());
    for frame in frames {
        let (num, den) = frame.delay().numer_denom_ms();
        let delay_ms = if den > 0 {
            (num / den).clamp(40, 2000)
        } else {
            100
        };
        let buffer = frame.into_buffer();
        let (w, h) = buffer.dimensions();
        let resized = if (w, h) == (64, 32) {
            buffer
        } else {
            image::imageops::resize(&buffer, 64, 32, image::imageops::FilterType::Triangle)
        };
        out.push(PreviewFrame {
            width: 64,
            height: 32,
            rgba: resized.into_raw(),
            delay_ms,
        });
    }
    Ok(out)
}

pub fn decode_cape_png(bytes: &[u8]) -> Result<PreviewFrame, String> {
    if bytes.len() > 128 * 1024 {
        return Err("Файл плаща превышает лимит 128 KB".to_string());
    }
    if !bytes.starts_with(PNG_MAGIC) {
        return Err("Плащ должен быть PNG-файлом 64x32".to_string());
    }
    let img = image::load_from_memory(bytes)
        .map_err(|_| "Повреждённый PNG-файл".to_string())?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if (w, h) != (64, 32) {
        return Err("Размер плаща должен быть ровно 64x32 пикселей".to_string());
    }
    Ok(PreviewFrame {
        width: 64,
        height: 32,
        rgba: img.into_raw(),
        delay_ms: 0,
    })
}

fn mirror_legacy_region(src: &[u8], dst: &mut [u8], sx: i32, sy: i32, dx: i32, dy: i32) {
    for y in 0..16 {
        for x in 0..16 {
            let src_x = (sx + (15 - x)) as usize;
            let src_y = (sy + y) as usize;
            let dst_x = (dx + x) as usize;
            let dst_y = (dy + y) as usize;
            let si = (src_y * 64 + src_x) * 4;
            let di = (dst_y * 64 + dst_x) * 4;
            dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

fn normalize_legacy_skin(rgba: Vec<u8>) -> Vec<u8> {
    let mut dst = vec![0u8; 64 * 64 * 4];
    let copy_len = 64 * 32 * 4;
    dst[..copy_len].copy_from_slice(&rgba[..copy_len]);
    mirror_legacy_region(&rgba, &mut dst, 0, 16, 16, 48);
    mirror_legacy_region(&rgba, &mut dst, 40, 16, 32, 48);
    dst
}

pub fn decode_skin_image(bytes: &[u8]) -> Result<PreviewSkinData, String> {
    if !bytes.starts_with(PNG_MAGIC) {
        return Err("Скин должен быть PNG-файлом".to_string());
    }
    let img = image::load_from_memory(bytes)
        .map_err(|_| "Повреждённый PNG-файл".to_string())?
        .to_rgba8();
    let (w, h) = img.dimensions();
    if !((w == 64 && h == 64) || (w == 64 && h == 32)) {
        return Err("Размер скина должен быть 64x64 или 64x32 пикселей".to_string());
    }
    let raw = img.into_raw();
    let rgba = if h == 32 {
        normalize_legacy_skin(raw)
    } else {
        raw
    };
    Ok(PreviewSkinData {
        width: 64,
        height: 64,
        rgba,
        bytes: bytes.to_vec(),
    })
}

pub fn validate_gif_upload(bytes: &[u8]) -> Result<Vec<PreviewFrame>, String> {
    let frames = decode_gif_frames(bytes)?;
    if frames.len() < 2 {
        return Err("GIF-плащ должен содержать хотя бы 2 кадра".to_string());
    }
    Ok(frames)
}

pub(crate) fn frames_word(n: usize) -> &'static str {
    let mod100 = n % 100;
    let mod10 = n % 10;
    if mod10 == 1 && mod100 != 11 {
        "кадр"
    } else if (2..=4).contains(&mod10) && !(12..=14).contains(&mod100) {
        "кадра"
    } else {
        "кадров"
    }
}

pub fn show_panel(app: &mut MilwhyApp, ui: &mut Ui, p: &Palette) {
    let logged_in = app.milwhy_user.is_some();
    if logged_in {
        ensure_loaded(app);
    } else if app.preview.synced_uuid.is_some()
        || app.preview.skin_tex.is_some()
        || !app.preview.cape_frames.is_empty()
    {
        app.preview.clear();
    }

    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            ui.painter()
                .rect_filled(ir, CornerRadius::same(8), p.accent.gamma_multiply(0.18));
            icons::draw(ui.painter(), ir.shrink(5.5), Icon::Image, p.accent, 1.7);
            ui.label(
                RichText::new("Скин и плащ")
                    .font(bold_font(14.5))
                    .color(p.text),
            );
            if logged_in {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        Icon::Refresh,
                        28.0,
                        p,
                        p.text_muted,
                        p.surface,
                        p.card_hover,
                        "Обновить с сервера",
                    )
                    .clicked()
                    {
                        app.preview.needs_reload = true;
                        app.preview.synced_uuid = None;
                    }
                });
            }
        });
        ui.add_space(12.0);

        if !logged_in {
            ui.label(
                RichText::new("Войдите в Milwhy-аккаунт, чтобы менять скин, плащ и GIF-плащ.")
                    .size(12.0)
                    .color(p.text_dim),
            );
        } else {
            let stacked = ui.available_width() < 620.0;
            if stacked {
                show_preview_block(app, ui, p, 300.0);
                ui.add_space(12.0);
                show_controls(app, ui, p);
            } else {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(300.0);
                        show_preview_block(app, ui, p, 300.0);
                    });
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());
                        show_controls(app, ui, p);
                    });
                });
            }
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Для изменения аватарки/описания и т.д. перейдите на")
                    .size(12.0)
                    .color(p.text_dim),
            );
            let link = ui.add(
                egui::Label::new(RichText::new("сайт").size(12.0).color(p.accent).underline())
                    .sense(Sense::click()),
            );
            if link.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if link.clicked() {
                open_browser_url(MILWHY_SITE_URL);
            }
        });
    });
}

fn ensure_loaded(app: &mut MilwhyApp) {
    let Some(user) = app.milwhy_user.clone() else {
        return;
    };
    if app.preview.busy_kind.is_some() || app.preview.picking {
        return;
    }
    if app.preview.loading && app.preview.loading_uuid.as_deref() == Some(user.uuid.as_str()) {
        return;
    }
    let synced = app.preview.synced_uuid.as_deref() == Some(user.uuid.as_str());
    if app.preview.needs_reload || !synced {
        app.request_milwhy_preview();
    }
}

fn show_preview_block(app: &mut MilwhyApp, ui: &mut Ui, p: &Palette, width: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 320.0), Sense::click_and_drag());
    if response.dragged() {
        app.preview.yaw -= response.drag_delta().x * 0.012;
        app.preview.pitch =
            (app.preview.pitch + response.drag_delta().y * 0.008).clamp(-0.85, 0.85);
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(if response.dragged() {
            CursorIcon::Grabbing
        } else {
            CursorIcon::Grab
        });
    }
    draw_scene(ui, &mut app.preview, rect, p);

    ui.add_space(8.0);
    let busy = app.preview.picking || app.preview.busy_kind.is_some();
    ui.horizontal(|ui| {
        let walk_label = if app.preview.walking {
            "Пауза"
        } else {
            "Ходьба"
        };
        if action_button(
            ui,
            if app.preview.walking {
                None
            } else {
                Some(Icon::Play)
            },
            walk_label,
            Vec2::new(86.0, 28.0),
            p.surface,
            p.card_hover,
            p.text,
            Some(p.border_bright),
            true,
        )
        .clicked()
        {
            app.preview.walking = !app.preview.walking;
        }
        let back_view = app.preview.yaw.cos() < -0.15;
        let view_label = if back_view {
            "Спереди"
        } else {
            "Сзади"
        };
        if action_button(
            ui,
            Some(Icon::Refresh),
            view_label,
            Vec2::new(88.0, 28.0),
            p.surface,
            p.card_hover,
            p.text,
            Some(p.border_bright),
            true,
        )
        .clicked()
        {
            if back_view {
                app.preview.yaw = -0.42;
            } else {
                app.preview.yaw = std::f32::consts::PI - 0.36;
            }
            app.preview.pitch = 0.08;
        }
    });
    ui.add_space(3.0);
    ui.label(
        RichText::new("Потяните мышью, чтобы повернуть")
            .size(10.5)
            .color(p.text_dim),
    );
    if busy {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spinner();
            let label = if app.preview.picking {
                "Выбор файла...".to_string()
            } else if let Some(kind) = app.preview.busy_kind {
                format!("Загрузка: {}...", kind.label())
            } else {
                String::new()
            };
            ui.label(RichText::new(label).size(11.0).color(p.text_dim));
        });
    }
}

fn show_controls(app: &mut MilwhyApp, ui: &mut Ui, p: &Palette) {
    let busy = app.preview.picking || app.preview.busy_kind.is_some();
    let logged_in = app.milwhy_user.is_some();

    ui.label(RichText::new("Скин").font(bold_font(13.0)).color(p.text));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if action_button(
            ui,
            Some(Icon::Upload),
            "Выбрать файл",
            Vec2::new(140.0, 32.0),
            p.surface,
            p.card_hover,
            p.text,
            Some(p.border_bright),
            logged_in && !busy,
        )
        .clicked()
        {
            app.start_milwhy_texture_pick(TextureKind::Skin);
        }
        let model_enabled = logged_in && !busy && app.preview.skin_data.is_some();
        let classic_active = !app.preview.slim;
        if action_button(
            ui,
            None,
            "Classic",
            Vec2::new(74.0, 32.0),
            if classic_active { p.accent } else { p.surface },
            if classic_active {
                blend(p.accent, Color32::WHITE, 0.12)
            } else {
                p.card_hover
            },
            if classic_active {
                p.accent_text
            } else {
                p.text_muted
            },
            if classic_active { None } else { Some(p.border) },
            model_enabled,
        )
        .clicked()
        {
            app.set_milwhy_skin_model(false);
        }
        let slim_active = app.preview.slim;
        if action_button(
            ui,
            None,
            "Slim",
            Vec2::new(62.0, 32.0),
            if slim_active { p.accent } else { p.surface },
            if slim_active {
                blend(p.accent, Color32::WHITE, 0.12)
            } else {
                p.card_hover
            },
            if slim_active {
                p.accent_text
            } else {
                p.text_muted
            },
            if slim_active { None } else { Some(p.border) },
            model_enabled,
        )
        .clicked()
        {
            app.set_milwhy_skin_model(true);
        }
    });
    let skin_info = app
        .preview
        .skin_label
        .clone()
        .unwrap_or_else(|| "Из профиля".to_string());
    ui.label(
        RichText::new(format!(
            "Скин: {} · модель {}",
            skin_info,
            if app.preview.slim { "Slim" } else { "Classic" }
        ))
        .size(11.0)
        .color(p.text_dim),
    );

    ui.add_space(12.0);
    ui.label(RichText::new("Плащ").font(bold_font(13.0)).color(p.text));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if action_button(
            ui,
            Some(Icon::Image),
            "PNG 64x32",
            Vec2::new(140.0, 32.0),
            p.surface,
            p.card_hover,
            p.text,
            Some(p.border_bright),
            logged_in && !busy,
        )
        .clicked()
        {
            app.start_milwhy_texture_pick(TextureKind::Cape);
        }
    });
    let cape_info = if let Some(label) = &app.preview.cape_label {
        label.clone()
    } else if app.preview.cape_frames.is_empty() {
        "не установлен".to_string()
    } else {
        "из профиля".to_string()
    };
    ui.label(
        RichText::new(format!("Плащ: {}", cape_info))
            .size(11.0)
            .color(p.text_dim),
    );

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("GIF-плащ")
                .font(bold_font(13.0))
                .color(p.text),
        );
        if app.preview.cape_is_gif && !app.preview.cape_frames.is_empty() {
            let (w, h) = (54.0, 18.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
            ui.painter()
                .rect_filled(r, CornerRadius::same(6), p.success.gamma_multiply(0.18));
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                "АНИМАЦИЯ",
                egui::FontId::proportional(8.5),
                p.success,
            );
        }
    });
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        if action_button(
            ui,
            Some(Icon::Sparkles),
            "Выбрать GIF",
            Vec2::new(140.0, 32.0),
            p.surface,
            p.card_hover,
            p.text,
            Some(p.border_bright),
            logged_in && !busy,
        )
        .clicked()
        {
            app.start_milwhy_texture_pick(TextureKind::CapeGif);
        }
    });
    let gif_info = if let Some(label) = &app.preview.gif_label {
        label.clone()
    } else if app.preview.cape_is_gif && app.preview.frame_count > 1 {
        format!(
            "анимация, {} {}",
            app.preview.frame_count,
            frames_word(app.preview.frame_count)
        )
    } else {
        "не установлен".to_string()
    };
    ui.label(
        RichText::new(format!("GIF-плащ: {}", gif_info))
            .size(11.0)
            .color(p.text_dim),
    );
    ui.label(
        RichText::new("GIF до 5 MB, до 80 кадров. Плащ заменит обычный плащ.")
            .size(10.5)
            .color(p.text_dim),
    );

    if let Some((message, is_error)) = &app.preview.status {
        ui.add_space(6.0);
        ui.label(RichText::new(message).size(11.0).color(if *is_error {
            p.danger
        } else {
            p.success
        }));
    }
}

fn draw_scene(ui: &Ui, preview: &mut SkinPreview, rect: Rect, p: &Palette) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        CornerRadius::same(12),
        blend(p.surface, p.accent, 0.05),
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(12),
        Stroke::new(1.0_f32, p.border),
        StrokeKind::Inside,
    );

    let now = Instant::now();
    let dt = now
        .duration_since(preview.last_tick)
        .as_secs_f32()
        .clamp(0.0, 0.1);
    preview.last_tick = now;
    if preview.walking {
        preview.walk_phase = (preview.walk_phase + dt * 8.0) % std::f32::consts::TAU;
    }

    let mut animated = false;
    if preview.cape_frames.len() > 1 {
        animated = true;
        let delays: usize = preview.frame_count.max(1);
        let mut guard = 0;
        while guard < delays {
            let delay = preview
                .cape_frames
                .get(preview.frame_index)
                .map(|f| f.delay_ms.max(40) as u128)
                .unwrap_or(100);
            if now.duration_since(preview.frame_since).as_millis() < delay {
                break;
            }
            preview.frame_index = (preview.frame_index + 1) % preview.cape_frames.len();
            preview.frame_since = now;
            if let (Some(tex), Some(frame)) = (
                preview.cape_tex.as_mut(),
                preview.cape_frames.get(preview.frame_index),
            ) {
                let image =
                    ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba);
                tex.set(image, TextureOptions::NEAREST);
            }
            guard += 1;
        }
    }

    if preview.walking || animated {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(16));
    }

    let Some(skin_tex) = preview.skin_tex.as_ref() else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if preview.loading {
                "Загрузка скина..."
            } else {
                "Нет скина"
            },
            egui::FontId::proportional(13.0),
            p.text_dim,
        );
        return;
    };

    let faces = build_model_faces(
        preview.slim,
        preview.walk_phase,
        !preview.cape_frames.is_empty(),
    );
    let scale = (rect.height() * 0.72 / 32.0).max(1.0);
    let cx = rect.center().x;
    let cy = rect.center().y + rect.height() * 0.015;
    let (sy_sin, sy_cos) = preview.yaw.sin_cos();
    let (sp_sin, sp_cos) = preview.pitch.sin_cos();
    let light = normalize3([-0.25, 0.55, 0.8]);

    let mut projected: Vec<ProjectedFace> = Vec::with_capacity(faces.len());
    for face in faces {
        let mut pts2 = [Pos2::ZERO; 4];
        let mut depth_sum = 0.0_f32;
        for (i, corner) in face.pts.iter().enumerate() {
            let y0 = corner[1] - 16.0;
            let x1 = corner[0] * sy_cos - corner[2] * sy_sin;
            let z1 = corner[0] * sy_sin + corner[2] * sy_cos;
            let y2 = y0 * sp_cos - z1 * sp_sin;
            let z2 = y0 * sp_sin + z1 * sp_cos;
            let factor = 120.0 / (120.0 - z2).max(40.0);
            pts2[i] = Pos2::new(cx + x1 * scale * factor, cy - y2 * scale * factor);
            depth_sum += z2;
        }
        let nx1 = face.normal[0] * sy_cos - face.normal[2] * sy_sin;
        let nz1 = face.normal[0] * sy_sin + face.normal[2] * sy_cos;
        let ny2 = face.normal[1] * sp_cos - nz1 * sp_sin;
        let nz2 = face.normal[1] * sp_sin + nz1 * sp_cos;
        let n2 = normalize3([nx1, ny2, nz2]);
        let diffuse = (n2[0] * light[0] + n2[1] * light[1] + n2[2] * light[2]).max(0.0);
        let shade = (0.70 + 0.30 * diffuse).clamp(0.0, 1.0);
        let s = (shade * 255.0) as u8;
        projected.push(ProjectedFace {
            depth: depth_sum / 4.0 + face.depth_bias,
            tex: face.tex,
            pts: pts2,
            uvs: face.uvs,
            color: Color32::from_rgb(s, s, s),
        });
    }

    projected.sort_by(|a, b| {
        a.depth
            .partial_cmp(&b.depth)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut i = 0;
    while i < projected.len() {
        let tex = projected[i].tex;
        let tex_id = if tex == 1 {
            match preview.cape_tex.as_ref() {
                Some(t) => t.id(),
                None => {
                    i += 1;
                    continue;
                }
            }
        } else {
            skin_tex.id()
        };
        let mut mesh = Mesh::with_texture(tex_id);
        while i < projected.len() && projected[i].tex == tex {
            let face = &projected[i];
            let base = mesh.vertices.len() as u32;
            for k in 0..4 {
                mesh.vertices.push(Vertex {
                    pos: face.pts[k],
                    uv: face.uvs[k],
                    color: face.color,
                });
            }
            mesh.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            i += 1;
        }
        painter.add(Shape::mesh(mesh));
    }
}

struct ProjectedFace {
    depth: f32,
    tex: u8,
    pts: [Pos2; 4],
    uvs: [Pos2; 4],
    color: Color32,
}

struct WorldFace {
    pts: [[f32; 3]; 4],
    uvs: [Pos2; 4],
    normal: [f32; 3],
    tex: u8,
    depth_bias: f32,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

struct BoxSpec {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    z0: f32,
    z1: f32,
    ox: f32,
    oy: f32,
    uw: f32,
    uh: f32,
    ud: f32,
    amp: f32,
    phase: f32,
    pivot_y: f32,
    pivot_z: f32,
    tex: u8,
    depth_bias: f32,
    y_pi: bool,
}

fn rot_x_about(p: [f32; 3], py: f32, pz: f32, angle: f32) -> [f32; 3] {
    if angle == 0.0 {
        return p;
    }
    let dy = p[1] - py;
    let dz = p[2] - pz;
    let (s, c) = angle.sin_cos();
    [p[0], py + dy * c - dz * s, pz + dy * s + dz * c]
}

fn push_box(
    out: &mut Vec<WorldFace>,
    spec: &BoxSpec,
    walk_phase: f32,
    uv_h: f32,
    pre_rot: Option<(f32, f32, f32)>,
) {
    let angle = if spec.amp != 0.0 {
        (walk_phase + spec.phase).sin() * spec.amp
    } else {
        0.0
    };
    let transform = |p: [f32; 3]| -> [f32; 3] {
        let p = if spec.y_pi {
            [-p[0], p[1], -5.0 - p[2]]
        } else {
            p
        };
        let mut q = rot_x_about(p, spec.pivot_y, spec.pivot_z, angle);
        if let Some((py, pz, pre_angle)) = pre_rot {
            q = rot_x_about(q, py, pz, pre_angle);
        }
        q
    };
    let transform_normal = |n: [f32; 3]| -> [f32; 3] {
        let n = if spec.y_pi { [-n[0], n[1], -n[2]] } else { n };
        let mut q = if angle == 0.0 {
            n
        } else {
            let (s, c) = angle.sin_cos();
            [n[0], n[1] * c - n[2] * s, n[1] * s + n[2] * c]
        };
        if let Some((_, _, pre_angle)) = pre_rot {
            let (s, c) = pre_angle.sin_cos();
            q = [q[0], q[1] * c - q[2] * s, q[1] * s + q[2] * c];
        }
        normalize3(q)
    };

    let x0 = spec.x0;
    let x1 = spec.x1;
    let y0 = spec.y0;
    let y1 = spec.y1;
    let z0 = spec.z0;
    let z1 = spec.z1;
    let ox = spec.ox;
    let oy = spec.oy;
    let w = spec.uw;
    let h = spec.uh;
    let d = spec.ud;
    let rw = 64.0_f32;
    let rh = if spec.tex == 1 { 32.0 } else { uv_h };

    let mut add = |pts: [[f32; 3]; 4], uv_px: [(f32, f32); 4], normal: [f32; 3]| {
        let tpts = [
            transform(pts[0]),
            transform(pts[1]),
            transform(pts[2]),
            transform(pts[3]),
        ];
        let uvs = [
            Pos2::new(uv_px[0].0 / rw, uv_px[0].1 / rh),
            Pos2::new(uv_px[1].0 / rw, uv_px[1].1 / rh),
            Pos2::new(uv_px[2].0 / rw, uv_px[2].1 / rh),
            Pos2::new(uv_px[3].0 / rw, uv_px[3].1 / rh),
        ];
        out.push(WorldFace {
            pts: tpts,
            uvs,
            normal: transform_normal(normal),
            tex: spec.tex,
            depth_bias: spec.depth_bias,
        });
    };

    // Front (+z)
    add(
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [
            (ox + d, oy + d + h),
            (ox + d + w, oy + d + h),
            (ox + d + w, oy + d),
            (ox + d, oy + d),
        ],
        [0.0, 0.0, 1.0],
    );
    // Back (-z)
    add(
        [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]],
        [
            (ox + d + w + d + w, oy + d + h),
            (ox + d + w + d, oy + d + h),
            (ox + d + w + d, oy + d),
            (ox + d + w + d + w, oy + d),
        ],
        [0.0, 0.0, -1.0],
    );
    // Left (-x)
    add(
        [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
        [
            (ox, oy + d + h),
            (ox + d, oy + d + h),
            (ox + d, oy + d),
            (ox, oy + d),
        ],
        [-1.0, 0.0, 0.0],
    );
    // Right (+x)
    add(
        [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
        [
            (ox + d + w + d, oy + d + h),
            (ox + d + w, oy + d + h),
            (ox + d + w, oy + d),
            (ox + d + w + d, oy + d),
        ],
        [1.0, 0.0, 0.0],
    );
    // Top (+y)
    add(
        [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
        [
            (ox + d, oy),
            (ox + d + w, oy),
            (ox + d + w, oy + d),
            (ox + d, oy + d),
        ],
        [0.0, 1.0, 0.0],
    );
    // Bottom (-y)
    add(
        [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        [
            (ox + d + w, oy),
            (ox + d + w + w, oy),
            (ox + d + w + w, oy + d),
            (ox + d + w, oy + d),
        ],
        [0.0, -1.0, 0.0],
    );
}

fn build_model_faces(slim: bool, walk_phase: f32, has_cape: bool) -> Vec<WorldFace> {
    let mut out = Vec::with_capacity(84);
    let skin_h = 64.0;

    // Head + hat layer
    for (inflate, ox, oy, bias) in [(0.0, 0.0, 0.0, 0.0), (0.5, 32.0, 0.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: -4.0 - inflate,
                x1: 4.0 + inflate,
                y0: 24.0 - inflate,
                y1: 32.0 + inflate,
                z0: -4.0 - inflate,
                z1: 4.0 + inflate,
                ox,
                oy,
                uw: 8.0,
                uh: 8.0,
                ud: 8.0,
                amp: 0.0,
                phase: 0.0,
                pivot_y: 24.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }

    // Body + jacket layer
    for (inflate, ox, oy, bias) in [(0.0, 16.0, 16.0, 0.0), (0.25, 16.0, 32.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: -4.0 - inflate,
                x1: 4.0 + inflate,
                y0: 12.0 - inflate,
                y1: 24.0 + inflate,
                z0: -2.0 - inflate,
                z1: 2.0 + inflate,
                ox,
                oy,
                uw: 8.0,
                uh: 12.0,
                ud: 4.0,
                amp: 0.0,
                phase: 0.0,
                pivot_y: 24.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }

    let arm_amp = 0.5;
    let leg_amp = 0.5;
    let arm_x_outer = if slim { 7.0 } else { 8.0 };
    // Right arm (-x)
    for (inflate, ox, oy, bias) in [(0.0, 40.0, 16.0, 0.0), (0.25, 40.0, 32.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: -4.0 - arm_x_outer - inflate,
                x1: -4.0 + inflate,
                y0: 12.0 - inflate,
                y1: 24.0 + inflate,
                z0: -2.0 - inflate,
                z1: 2.0 + inflate,
                ox,
                oy,
                uw: if slim { 3.0 } else { 4.0 },
                uh: 12.0,
                ud: 4.0,
                amp: arm_amp,
                phase: 0.0,
                pivot_y: 22.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }
    // Left arm (+x)
    for (inflate, ox, oy, bias) in [(0.0, 32.0, 48.0, 0.0), (0.25, 48.0, 48.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: 4.0 - inflate,
                x1: 4.0 + arm_x_outer + inflate,
                y0: 12.0 - inflate,
                y1: 24.0 + inflate,
                z0: -2.0 - inflate,
                z1: 2.0 + inflate,
                ox,
                oy,
                uw: if slim { 3.0 } else { 4.0 },
                uh: 12.0,
                ud: 4.0,
                amp: arm_amp,
                phase: std::f32::consts::PI,
                pivot_y: 22.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }
    // Right leg (-x)
    for (inflate, ox, oy, bias) in [(0.0, 0.0, 16.0, 0.0), (0.25, 0.0, 32.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: -4.0 - inflate,
                x1: 0.0 + inflate,
                y0: 0.0 - inflate,
                y1: 12.0 + inflate,
                z0: -2.0 - inflate,
                z1: 2.0 + inflate,
                ox,
                oy,
                uw: 4.0,
                uh: 12.0,
                ud: 4.0,
                amp: leg_amp,
                phase: std::f32::consts::PI,
                pivot_y: 12.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }
    // Left leg (+x)
    for (inflate, ox, oy, bias) in [(0.0, 16.0, 48.0, 0.0), (0.25, 0.0, 48.0, 0.55)] {
        push_box(
            &mut out,
            &BoxSpec {
                x0: 0.0 - inflate,
                x1: 4.0 + inflate,
                y0: 0.0 - inflate,
                y1: 12.0 + inflate,
                z0: -2.0 - inflate,
                z1: 2.0 + inflate,
                ox,
                oy,
                uw: 4.0,
                uh: 12.0,
                ud: 4.0,
                amp: leg_amp,
                phase: 0.0,
                pivot_y: 12.0,
                pivot_z: 0.0,
                tex: 0,
                depth_bias: bias,
                y_pi: false,
            },
            walk_phase,
            skin_h,
            None,
        );
    }

    if has_cape {
        let tilt = 0.06 * std::f32::consts::PI
            + if walk_phase != 0.0 {
                0.06 * (walk_phase / 1.5).sin()
            } else {
                0.0
            };
        push_box(
            &mut out,
            &BoxSpec {
                x0: -5.0,
                x1: 5.0,
                y0: 8.0,
                y1: 24.0,
                z0: -3.0,
                z1: -2.0,
                ox: 0.0,
                oy: 0.0,
                uw: 10.0,
                uh: 16.0,
                ud: 1.0,
                amp: 0.0,
                phase: 0.0,
                pivot_y: 24.0,
                pivot_z: -2.0,
                tex: 1,
                depth_bias: 0.0,
                y_pi: true,
            },
            walk_phase,
            32.0,
            Some((24.0, -2.0, tilt)),
        );
    }

    out
}
