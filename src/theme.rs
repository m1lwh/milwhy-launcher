use crate::models::config::{CustomTheme, LauncherConfig, ThemeKind};
use crate::models::version::ModLoader;
use crate::ui::icons::{self, Icon};
use egui::{
    Color32, CornerRadius, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2,
};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub radius: u8,
    pub bg: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub border_bright: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent_secondary: Color32,
    pub accent_soft: Color32,
    pub accent_deep: Color32,
    pub secondary_deep: Color32,
    pub accent_text: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub info: Color32,
}

impl Palette {
    pub fn from_theme(theme: ThemeKind) -> Self {
        match theme {
            ThemeKind::ObsidianDark => Self {
                is_dark: true,
                radius: 12,
                bg: Color32::from_rgb(0, 0, 0),
                sidebar: Color32::from_rgb(0, 0, 0),
                surface: Color32::from_rgb(0, 0, 0),
                card: Color32::from_rgb(8, 8, 10),
                card_hover: Color32::from_rgb(18, 18, 22),
                border: Color32::from_rgb(28, 28, 34),
                border_bright: Color32::from_rgb(56, 56, 68),
                text: Color32::from_rgb(245, 245, 248),
                text_muted: Color32::from_rgb(156, 156, 168),
                text_dim: Color32::from_rgb(102, 102, 114),
                accent: Color32::from_rgb(18, 236, 132),
                accent_secondary: Color32::from_rgb(122, 66, 245),
                accent_soft: Color32::from_rgba_unmultiplied(18, 236, 132, 28),
                accent_deep: Color32::from_rgb(6, 28, 18),
                secondary_deep: Color32::from_rgb(20, 10, 38),
                accent_text: Color32::from_rgb(0, 0, 0),
                success: Color32::from_rgb(18, 236, 132),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                info: Color32::from_rgb(96, 165, 250),
            },
            ThemeKind::EmeraldVoid => Self {
                is_dark: true,
                radius: 12,
                bg: Color32::from_rgb(7, 9, 14),
                sidebar: Color32::from_rgb(9, 12, 18),
                surface: Color32::from_rgb(12, 16, 23),
                card: Color32::from_rgb(16, 21, 29),
                card_hover: Color32::from_rgb(22, 29, 40),
                border: Color32::from_rgb(30, 39, 54),
                border_bright: Color32::from_rgb(52, 68, 92),
                text: Color32::from_rgb(241, 246, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                text_dim: Color32::from_rgb(98, 112, 134),
                accent: Color32::from_rgb(18, 236, 132),
                accent_secondary: Color32::from_rgb(122, 66, 245),
                accent_soft: Color32::from_rgba_unmultiplied(18, 236, 132, 32),
                accent_deep: Color32::from_rgb(8, 36, 28),
                secondary_deep: Color32::from_rgb(24, 14, 48),
                accent_text: Color32::from_rgb(6, 18, 12),
                success: Color32::from_rgb(18, 236, 132),
                warning: Color32::from_rgb(245, 166, 35),
                danger: Color32::from_rgb(239, 68, 68),
                info: Color32::from_rgb(79, 140, 255),
            },
            ThemeKind::CyberViolet => Self {
                is_dark: true,
                radius: 12,
                bg: Color32::from_rgb(9, 7, 16),
                sidebar: Color32::from_rgb(12, 9, 21),
                surface: Color32::from_rgb(16, 12, 28),
                card: Color32::from_rgb(21, 16, 36),
                card_hover: Color32::from_rgb(29, 22, 50),
                border: Color32::from_rgb(44, 34, 74),
                border_bright: Color32::from_rgb(76, 58, 124),
                text: Color32::from_rgb(245, 243, 255),
                text_muted: Color32::from_rgb(167, 155, 198),
                text_dim: Color32::from_rgb(112, 100, 145),
                accent: Color32::from_rgb(180, 96, 255),
                accent_secondary: Color32::from_rgb(244, 74, 160),
                accent_soft: Color32::from_rgba_unmultiplied(180, 96, 255, 36),
                accent_deep: Color32::from_rgb(34, 15, 58),
                secondary_deep: Color32::from_rgb(48, 14, 36),
                accent_text: Color32::from_rgb(255, 255, 255),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(251, 113, 133),
                info: Color32::from_rgb(125, 211, 252),
            },
            ThemeKind::SunsetAmber => Self {
                is_dark: true,
                radius: 12,
                bg: Color32::from_rgb(12, 9, 10),
                sidebar: Color32::from_rgb(16, 12, 12),
                surface: Color32::from_rgb(21, 16, 15),
                card: Color32::from_rgb(27, 20, 18),
                card_hover: Color32::from_rgb(38, 28, 25),
                border: Color32::from_rgb(56, 39, 34),
                border_bright: Color32::from_rgb(90, 62, 52),
                text: Color32::from_rgb(254, 243, 232),
                text_muted: Color32::from_rgb(192, 164, 148),
                text_dim: Color32::from_rgb(138, 110, 96),
                accent: Color32::from_rgb(251, 168, 36),
                accent_secondary: Color32::from_rgb(244, 63, 94),
                accent_soft: Color32::from_rgba_unmultiplied(251, 168, 36, 34),
                accent_deep: Color32::from_rgb(48, 30, 10),
                secondary_deep: Color32::from_rgb(48, 14, 24),
                accent_text: Color32::from_rgb(24, 14, 4),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(250, 204, 21),
                danger: Color32::from_rgb(244, 63, 94),
                info: Color32::from_rgb(96, 165, 250),
            },
            ThemeKind::IceSapphire => Self {
                is_dark: true,
                radius: 12,
                bg: Color32::from_rgb(7, 10, 18),
                sidebar: Color32::from_rgb(10, 14, 24),
                surface: Color32::from_rgb(13, 19, 32),
                card: Color32::from_rgb(17, 25, 42),
                card_hover: Color32::from_rgb(24, 34, 56),
                border: Color32::from_rgb(32, 46, 74),
                border_bright: Color32::from_rgb(52, 76, 122),
                text: Color32::from_rgb(239, 246, 255),
                text_muted: Color32::from_rgb(148, 172, 206),
                text_dim: Color32::from_rgb(96, 120, 158),
                accent: Color32::from_rgb(48, 156, 255),
                accent_secondary: Color32::from_rgb(99, 102, 241),
                accent_soft: Color32::from_rgba_unmultiplied(48, 156, 255, 36),
                accent_deep: Color32::from_rgb(10, 30, 56),
                secondary_deep: Color32::from_rgb(22, 22, 58),
                accent_text: Color32::from_rgb(255, 255, 255),
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                danger: Color32::from_rgb(248, 113, 113),
                info: Color32::from_rgb(56, 189, 248),
            },
            ThemeKind::LightFrost => Self {
                is_dark: false,
                radius: 12,
                bg: Color32::from_rgb(238, 243, 249),
                sidebar: Color32::from_rgb(247, 250, 252),
                surface: Color32::from_rgb(255, 255, 255),
                card: Color32::from_rgb(255, 255, 255),
                card_hover: Color32::from_rgb(241, 245, 249),
                border: Color32::from_rgb(218, 226, 238),
                border_bright: Color32::from_rgb(180, 194, 214),
                text: Color32::from_rgb(15, 23, 42),
                text_muted: Color32::from_rgb(71, 85, 105),
                text_dim: Color32::from_rgb(100, 116, 139),
                accent: Color32::from_rgb(16, 194, 128),
                accent_secondary: Color32::from_rgb(109, 74, 245),
                accent_soft: Color32::from_rgba_unmultiplied(16, 194, 128, 30),
                accent_deep: Color32::from_rgb(220, 250, 238),
                secondary_deep: Color32::from_rgb(235, 228, 255),
                accent_text: Color32::from_rgb(255, 255, 255),
                success: Color32::from_rgb(18, 172, 92),
                warning: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(225, 29, 72),
                info: Color32::from_rgb(37, 99, 235),
            },
        }
    }

    pub fn from_config(cfg: &LauncherConfig, time: f64) -> Self {
        let mut p = Self::from_theme(cfg.theme);
        let ct = &cfg.custom_theme;
        if !ct.enabled {
            return p;
        }
        let phase = if ct.animate && ct.use_gradient {
            time * ct.safe_speed() as f64 * 0.2
        } else {
            0.0
        };
        let (a, b) = theme_gradient_colors(ct, phase);
        let accent = Color32::from_rgb(a[0], a[1], a[2]);
        let secondary = if ct.use_gradient {
            Color32::from_rgb(b[0], b[1], b[2])
        } else {
            p.accent_secondary
        };
        p.accent = accent;
        p.accent_secondary = secondary;
        p.accent_soft = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 34);
        p.accent_text = if luminance(accent) > 0.58 {
            Color32::from_rgb(8, 10, 12)
        } else {
            Color32::from_rgb(255, 255, 255)
        };
        if ct.use_custom_bg {
            let bg = Color32::from_rgb(ct.bg[0], ct.bg[1], ct.bg[2]);
            let dark = luminance(bg) < 0.5;
            p.is_dark = dark;
            let mix_to = |target: Color32, t: f32| blend(bg, target, t);
            p.bg = bg;
            p.sidebar = if dark {
                blend(bg, Color32::from_rgb(255, 255, 255), 0.025)
            } else {
                blend(bg, Color32::from_rgb(255, 255, 255), 0.35)
            };
            p.surface = if dark {
                mix_to(Color32::from_rgb(255, 255, 255), 0.045)
            } else {
                blend(bg, Color32::from_rgb(255, 255, 255), 0.55)
            };
            p.card = if dark {
                mix_to(Color32::from_rgb(255, 255, 255), 0.075)
            } else {
                blend(bg, Color32::from_rgb(255, 255, 255), 0.72)
            };
            p.card_hover = if dark {
                mix_to(Color32::from_rgb(255, 255, 255), 0.13)
            } else {
                blend(bg, Color32::from_rgb(255, 255, 255), 0.9)
            };
            p.border = if dark {
                mix_to(Color32::from_rgb(255, 255, 255), 0.15)
            } else {
                blend(bg, Color32::from_rgb(0, 0, 0), 0.14)
            };
            p.border_bright = if dark {
                mix_to(Color32::from_rgb(255, 255, 255), 0.27)
            } else {
                blend(bg, Color32::from_rgb(0, 0, 0), 0.28)
            };
            p.text = if dark {
                Color32::from_rgb(244, 246, 250)
            } else {
                Color32::from_rgb(17, 24, 39)
            };
            p.text_muted = if dark {
                Color32::from_rgb(164, 174, 190)
            } else {
                Color32::from_rgb(71, 85, 105)
            };
            p.text_dim = if dark {
                Color32::from_rgb(114, 124, 142)
            } else {
                Color32::from_rgb(100, 116, 139)
            };
        }
        p.accent_deep = blend(p.card, accent, 0.22);
        p.secondary_deep = blend(p.card, secondary, 0.22);
        p.radius = ct.corner_radius.min(26);
        p
    }
}

pub fn sample_gradient(colors: &[[u8; 3]], t: f64) -> [u8; 3] {
    if colors.is_empty() {
        return [18, 236, 132];
    }
    if colors.len() == 1 {
        return colors[0];
    }
    let n = colors.len() as f64;
    let pos = t.rem_euclid(1.0) * n;
    let i = pos.floor() as usize % colors.len();
    let j = (i + 1) % colors.len();
    let f = (pos - pos.floor()) as f32;
    let a = colors[i];
    let b = colors[j];
    let mix = |x: u8, y: u8| -> u8 {
        (x as f32 * (1.0 - f) + y as f32 * f)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])]
}

pub fn theme_gradient_colors(ct: &CustomTheme, phase: f64) -> ([u8; 3], [u8; 3]) {
    if !ct.use_gradient {
        return (ct.accent, ct.accent);
    }
    let colors = ct.active_colors();
    if colors.len() == 1 {
        return (colors[0], colors[0]);
    }
    let t = phase;
    (
        sample_gradient(&colors, t),
        sample_gradient(&colors, t + 0.22),
    )
}

pub fn luminance(c: Color32) -> f32 {
    (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0
}

pub fn loader_tag_colors(loader: ModLoader, p: &Palette) -> (Color32, Color32) {
    if !p.is_dark {
        return match loader {
            ModLoader::Vanilla => (
                Color32::from_rgb(6, 118, 71),
                Color32::from_rgb(220, 250, 235),
            ),
            ModLoader::Fabric => (
                Color32::from_rgb(109, 40, 217),
                Color32::from_rgb(237, 233, 254),
            ),
            ModLoader::Forge | ModLoader::NeoForge => (
                Color32::from_rgb(180, 83, 9),
                Color32::from_rgb(254, 243, 199),
            ),
            ModLoader::Quilt => (
                Color32::from_rgb(3, 105, 161),
                Color32::from_rgb(224, 242, 254),
            ),
            _ => (p.text_muted, p.card_hover),
        };
    }
    match loader {
        ModLoader::Vanilla => (
            Color32::from_rgb(46, 238, 152),
            Color32::from_rgb(10, 48, 36),
        ),
        ModLoader::Fabric => (
            Color32::from_rgb(216, 180, 254),
            Color32::from_rgb(56, 24, 102),
        ),
        ModLoader::Forge | ModLoader::NeoForge => (
            Color32::from_rgb(252, 211, 77),
            Color32::from_rgb(58, 42, 16),
        ),
        ModLoader::Quilt => (
            Color32::from_rgb(125, 211, 252),
            Color32::from_rgb(14, 46, 72),
        ),
        _ => (p.text_muted, p.card_hover),
    }
}

pub fn apply_visuals(ctx: &egui::Context, p: &Palette) {
    let mut visuals = if p.is_dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = if p.is_dark {
        blend(p.card, Color32::from_rgb(38, 50, 70), 0.55)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.faint_bg_color = p.card;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent_secondary;

    let vr = p.radius.saturating_add(2).min(22);
    visuals.window_corner_radius = CornerRadius::same(vr);
    visuals.menu_corner_radius = CornerRadius::same(p.radius.min(20));
    visuals.window_stroke = Stroke::new(1.0_f32, p.border_bright);
    visuals.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(if p.is_dark { 135 } else { 32 }),
    };

    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.3_f32, p.accent);

    let rounding = CornerRadius::same(p.radius.saturating_sub(2).min(18));
    visuals.widgets.noninteractive.bg_fill = p.card;
    visuals.widgets.noninteractive.weak_bg_fill = p.card;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.corner_radius = rounding;

    visuals.widgets.inactive.bg_fill = p.card;
    visuals.widgets.inactive.weak_bg_fill = p.card;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.1_f32, p.border_bright);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.corner_radius = rounding;

    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.weak_bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, blend(p.border_bright, p.accent, 0.4));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.corner_radius = rounding;

    visuals.widgets.active.bg_fill = p.accent_deep;
    visuals.widgets.active.weak_bg_fill = p.accent_deep;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.corner_radius = rounding;

    visuals.widgets.open.bg_fill = p.card_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.2_f32, p.accent);
    visuals.widgets.open.corner_radius = rounding;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.animation_time = 0.22;
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.interact_size = Vec2::new(36.0, 30.0);
    style.spacing.slider_width = 180.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating = true;
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    style.visuals.selection.bg_fill = p.accent_soft;
    ctx.set_style(style);
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

pub fn regular_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Proportional)
}

pub fn mono_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Monospace)
}

/// Card frame wrapper. Showing it also registers the card's top edge as a
/// landing block for the desktop mascot (so a mascot dropped over empty space
/// can fall onto the nearest card below instead of floating in mid-air).
pub struct CardFrame(egui::Frame);

impl CardFrame {
    pub fn show<R>(
        self,
        ui: &mut egui::Ui,
        add_contents: impl FnOnce(&mut egui::Ui) -> R,
    ) -> egui::InnerResponse<R> {
        let inner = self.0.show(ui, add_contents);
        crate::mascot::register_block(ui, inner.response.rect);
        inner
    }
}

pub fn draw_card_frame(p: &Palette) -> CardFrame {
    CardFrame(
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(p.radius.min(22)))
            .inner_margin(egui::Margin::same(16)),
    )
}

pub fn draw_badge(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(99))
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).font(bold_font(10.0)).color(fg));
        });
}

pub fn draw_hero_banner(painter: &Painter, rect: Rect, p: &Palette, time: f64, animated: bool) {
    let rounding = CornerRadius::same(p.radius.saturating_add(4).min(24));
    painter.rect_filled(
        rect,
        rounding,
        if p.is_dark {
            Color32::from_rgb(8, 12, 18)
        } else {
            p.surface
        },
    );

    let clip = painter.with_clip_rect(rect);
    let t = if animated { time } else { 0.0 };

    let orb_tl = Pos2::new(
        rect.left() + 80.0 + (t * 0.25).sin() as f32 * 14.0,
        rect.top() + 18.0 + (t * 0.35).cos() as f32 * 8.0,
    );
    clip.circle_filled(
        orb_tl,
        230.0,
        p.accent.gamma_multiply(if p.is_dark { 0.14 } else { 0.10 }),
    );
    clip.circle_filled(
        orb_tl,
        120.0,
        p.accent.gamma_multiply(if p.is_dark { 0.12 } else { 0.08 }),
    );

    let orb_br = Pos2::new(
        rect.right() - 70.0 + (t * 0.22).cos() as f32 * 16.0,
        rect.bottom() - 10.0,
    );
    clip.circle_filled(
        orb_br,
        240.0,
        p.accent_secondary
            .gamma_multiply(if p.is_dark { 0.22 } else { 0.10 }),
    );
    clip.circle_filled(
        orb_br,
        115.0,
        p.accent_secondary
            .gamma_multiply(if p.is_dark { 0.16 } else { 0.07 }),
    );

    let curve_pts: Vec<Pos2> = (0..=28)
        .map(|i| {
            let u = i as f32 / 28.0;
            let x = rect.left() - 20.0 + u * (rect.width() * 0.72);
            let y = rect.top() + u * u * (rect.height() * 1.15);
            Pos2::new(x, y)
        })
        .collect();
    clip.add(egui::Shape::line(
        curve_pts,
        Stroke::new(
            3.5_f32,
            p.accent.gamma_multiply(if p.is_dark { 0.16 } else { 0.20 }),
        ),
    ));

    let pixels = [
        (0.14, 0.20, 18.0, true, 0.10),
        (0.24, 0.56, 22.0, true, 0.08),
        (0.38, 0.24, 14.0, false, 0.09),
        (0.56, 0.68, 20.0, true, 0.09),
        (0.68, 0.22, 16.0, false, 0.11),
        (0.76, 0.72, 24.0, false, 0.14),
        (0.88, 0.30, 14.0, true, 0.12),
        (0.94, 0.64, 18.0, false, 0.16),
        (0.46, 0.80, 12.0, true, 0.07),
    ];
    for (i, (fx, fy, sz, is_acc, alpha)) in pixels.iter().enumerate() {
        let dy = if animated {
            ((t * 0.7 + i as f64 * 0.9).sin() as f32) * 3.0
        } else {
            0.0
        };
        let pos = Pos2::new(
            rect.left() + rect.width() * fx,
            rect.top() + rect.height() * fy + dy,
        );
        let col = if *is_acc {
            p.accent
        } else {
            p.accent_secondary
        };
        clip.rect_filled(
            Rect::from_center_size(pos, Vec2::splat(*sz)),
            CornerRadius::same(2),
            col.gamma_multiply(*alpha),
        );
    }

    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(
            1.0_f32,
            blend(p.accent, p.accent_secondary, 0.5).gamma_multiply(0.30),
        ),
        StrokeKind::Inside,
    );
}

pub fn draw_corner_pixels(painter: &Painter, rect: Rect, p: &Palette) {
    let base = rect.right_bottom();
    let specs = [
        (-28.0, -28.0, 20.0, false, 0.22),
        (-56.0, -18.0, 12.0, true, 0.16),
        (-16.0, -64.0, 14.0, true, 0.18),
        (-48.0, -52.0, 10.0, false, 0.14),
    ];
    for (dx, dy, s, acc, a) in specs {
        let col = if acc { p.accent } else { p.accent_secondary };
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(base.x + dx, base.y + dy), Vec2::splat(s)),
            CornerRadius::same(2),
            col.gamma_multiply(if p.is_dark { a } else { a * 0.7 }),
        );
    }
}

pub fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { ((x as f32) * (1.0 - t) + (y as f32) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

pub fn recolor_for_theme(
    width: usize,
    height: usize,
    orig_rgba: &[u8],
    theme: ThemeKind,
    p: &Palette,
    is_logo: bool,
    custom: bool,
) -> Vec<u8> {
    if !custom && (theme == ThemeKind::EmeraldVoid || theme == ThemeKind::ObsidianDark) {
        return orig_rgba.to_vec();
    }
    let mut out = orig_rgba.to_vec();
    for px in out.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            continue;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        let lum = (0.299 * r + 0.587 * g + 0.114 * b).clamp(0.0, 1.0);
        if is_logo {
            let is_top = g > b * 0.92;
            let mix_t = if is_top {
                (1.0 - (g - b).clamp(0.0, 0.7) / 0.7) * 0.45
            } else {
                (0.65 + (b - g).clamp(0.0, 0.7) * 0.5).clamp(0.0, 1.0)
            };
            let target = blend(p.accent, p.accent_secondary, mix_t);
            let boost = if lum < 0.18 {
                0.42
            } else {
                (lum * 1.48).clamp(0.18, 1.18)
            };
            px[0] = (target.r() as f32 * boost).clamp(0.0, 255.0) as u8;
            px[1] = (target.g() as f32 * boost).clamp(0.0, 255.0) as u8;
            px[2] = (target.b() as f32 * boost).clamp(0.0, 255.0) as u8;
        } else {
            if lum < 0.045 {
                px[0] = 6;
                px[1] = 8;
                px[2] = 10;
            } else {
                let shade = (lum / 0.24).clamp(0.15, 1.35);
                let base = blend(Color32::from_rgb(8, 10, 14), p.accent, 0.30);
                px[0] = (base.r() as f32 * shade).clamp(0.0, 255.0) as u8;
                px[1] = (base.g() as f32 * shade).clamp(0.0, 255.0) as u8;
                px[2] = (base.b() as f32 * shade).clamp(0.0, 255.0) as u8;
            }
        }
    }
    let _ = (width, height);
    out
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn styled_input(
    ui: &mut egui::Ui,
    text: &mut String,
    width: f32,
    password: bool,
    p: &Palette,
) -> egui::Response {
    let salt = ui.next_auto_id();
    let prev_focused = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(salt.with("focus")).unwrap_or(false));
    let prev_hovered = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(salt.with("hover")).unwrap_or(false));

    let focus_t = ease_out(
        ui.ctx()
            .animate_bool_with_time(salt.with("ft"), prev_focused, 0.22),
    );
    let hover_t = ease_out(
        ui.ctx()
            .animate_bool_with_time(salt.with("ht"), prev_hovered, 0.18),
    );

    let bg_base = if p.is_dark {
        blend(p.surface, Color32::from_rgb(32, 42, 58), 0.72)
    } else {
        Color32::from_rgb(248, 250, 253)
    };
    let bg_focus = if p.is_dark {
        blend(bg_base, p.accent_deep, 0.45)
    } else {
        Color32::WHITE
    };
    let fill = blend(bg_base, bg_focus, focus_t * 0.85 + hover_t * 0.15);

    let border_idle = blend(p.border_bright, p.accent, 0.14);
    let border_hov = blend(p.border_bright, p.accent, 0.48);
    let border_col = blend(blend(border_idle, border_hov, hover_t), p.accent, focus_t);
    let border_w = 1.15 + hover_t * 0.25 + focus_t * 0.55;
    let cr = CornerRadius::same(p.radius.saturating_sub(1).min(18));

    let glow_idx = ui.painter().add(egui::Shape::Noop);
    let out = egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(border_w, border_col))
        .corner_radius(cr)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let te = egui::TextEdit::singleline(text)
                .password(password)
                .frame(false)
                .desired_width((width - 24.0).max(40.0))
                .margin(Vec2::ZERO)
                .text_color(p.text);
            ui.add(te)
        });

    let rect = out.response.rect;
    if focus_t > 0.02 || hover_t > 0.02 {
        let glow_alpha = (focus_t * 0.24 + hover_t * 0.08).clamp(0.0, 0.28);
        let spread = 2.0 + focus_t * 2.5;
        ui.painter().set(
            glow_idx,
            egui::Shape::rect_filled(
                rect.expand(spread),
                CornerRadius::same(p.radius.saturating_add(1).min(20)),
                p.accent.gamma_multiply(glow_alpha),
            ),
        );
    }

    let resp = out.inner;
    let is_foc = resp.has_focus();
    let is_hov = resp.hovered() || out.response.hovered();
    ui.ctx().data_mut(|d| {
        d.insert_temp(salt.with("focus"), is_foc);
        d.insert_temp(salt.with("hover"), is_hov);
    });
    resp
}

pub fn icon_button(
    ui: &mut egui::Ui,
    icon: Icon,
    size: f32,
    p: &Palette,
    fg: Color32,
    bg: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let hover_t = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id, resp.hovered(), 0.18),
        );
        let pressed = resp.is_pointer_button_down_on();
        let press_t = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("p"), pressed, 0.10),
        );
        let draw_rect = rect.shrink(press_t * 1.8);
        let fill = blend(bg, hover_bg, hover_t);
        let border_col = blend(p.border, p.border_bright, hover_t);
        let icon_col = blend(fg, p.text, hover_t * 0.45);
        let ir_cr = CornerRadius::same(p.radius.saturating_sub(1).min(18));
        if hover_t > 0.04 {
            ui.painter().rect_filled(
                draw_rect.expand(1.8 * hover_t),
                CornerRadius::same(p.radius.min(18)),
                hover_bg.gamma_multiply(0.16 * hover_t),
            );
        }
        ui.painter().rect_filled(draw_rect, ir_cr, fill);
        ui.painter().rect_stroke(
            draw_rect,
            ir_cr,
            Stroke::new(1.0_f32 + hover_t * 0.25, border_col),
            StrokeKind::Inside,
        );
        let icon_rect = Rect::from_center_size(draw_rect.center(), Vec2::splat(size * 0.52));
        icons::draw(ui.painter(), icon_rect, icon, icon_col, 1.65);
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

pub fn action_button(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    label: &str,
    min_size: Vec2,
    bg: Color32,
    hover_bg: Color32,
    fg: Color32,
    border: Option<Color32>,
    enabled: bool,
) -> egui::Response {
    let text_galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), bold_font(12.0), fg);
    let icon_space = if icon.is_some() { 20.0 } else { 0.0 };
    let desired_w = (text_galley.size().x + icon_space + 26.0).max(min_size.x);
    let desired_h = min_size.y.max(30.0);

    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(desired_w, desired_h),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let hover_t = if enabled {
            ease_out(
                ui.ctx()
                    .animate_bool_with_time(resp.id, resp.hovered(), 0.18),
            )
        } else {
            0.0
        };
        let pressed = enabled && resp.is_pointer_button_down_on();
        let press_t = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("p"), pressed, 0.10),
        );
        let draw_rect = rect.shrink(press_t * 1.5);
        let alpha = if enabled { 1.0 } else { 0.45 };
        let fill = blend(bg, hover_bg, hover_t).gamma_multiply(alpha);
        let cr = CornerRadius::same(10);

        if hover_t > 0.04 && enabled {
            ui.painter().rect_filled(
                draw_rect.expand(2.0 * hover_t),
                CornerRadius::same(12),
                hover_bg.gamma_multiply(0.18 * hover_t),
            );
        }
        ui.painter().rect_filled(draw_rect, cr, fill);
        if let Some(bc) = border {
            ui.painter().rect_stroke(
                draw_rect,
                cr,
                Stroke::new(1.0_f32, bc.gamma_multiply(alpha + hover_t * 0.25)),
                StrokeKind::Inside,
            );
        }

        let total_content = icon_space + text_galley.size().x;
        let start_x = draw_rect.center().x - total_content * 0.5;
        let cy = draw_rect.center().y;
        let draw_fg = fg.gamma_multiply(alpha);

        if let Some(ic) = icon {
            let ir = Rect::from_center_size(Pos2::new(start_x + 7.0, cy), Vec2::splat(13.5));
            icons::draw(ui.painter(), ir, ic, draw_fg, 1.65);
        }
        ui.painter().galley(
            Pos2::new(start_x + icon_space, cy - text_galley.size().y * 0.5),
            text_galley,
            draw_fg,
        );
    }
    resp
}

pub fn play_state_button(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    size: Vec2,
    p: &Palette,
    primary: Color32,
    secondary: Color32,
    deep_primary: Color32,
    deep_secondary: Color32,
    dark_text: Color32,
    enabled: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(
        size,
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let hover_t = if enabled {
            ease_out(
                ui.ctx()
                    .animate_bool_with_time(resp.id, resp.hovered(), 0.22),
            )
        } else {
            0.0
        };
        let pressed = enabled && resp.is_pointer_button_down_on();
        let press_t = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("p"), pressed, 0.12),
        );
        let draw_rect = rect.shrink(press_t * 2.0);
        let rounding = CornerRadius::same(p.radius.min(20));
        let alpha = if enabled { 1.0 } else { 0.42 };

        let (fill, stroke_col, stroke_w, fg, glow_col) = if pressed {
            (
                deep_secondary,
                secondary,
                1.8_f32,
                if p.is_dark {
                    Color32::from_rgb(235, 224, 255)
                } else {
                    secondary
                },
                secondary.gamma_multiply(0.32),
            )
        } else if hover_t > 0.05 {
            let f = blend(primary, deep_primary, hover_t);
            let sc = blend(primary, primary, hover_t);
            let txt = blend(dark_text, primary, hover_t);
            (
                f,
                sc,
                1.0 + hover_t * 0.7,
                txt,
                primary.gamma_multiply(0.14 + hover_t * 0.20),
            )
        } else {
            (
                primary,
                primary,
                0.0_f32,
                dark_text,
                primary.gamma_multiply(0.12),
            )
        };

        if enabled {
            painter.rect_filled(draw_rect.expand(3.0), CornerRadius::same(14), glow_col);
        }
        painter.rect_filled(draw_rect, rounding, fill.gamma_multiply(alpha));
        if stroke_w > 0.1 {
            painter.rect_stroke(
                draw_rect,
                rounding,
                Stroke::new(stroke_w, stroke_col.gamma_multiply(alpha)),
                StrokeKind::Inside,
            );
        }

        let galley = painter.layout_no_wrap(text.to_owned(), bold_font(14.5), fg);
        let gap = 9.0;
        let icon_s = 14.0;
        let total_w = icon_s + gap + galley.size().x;
        let sx = draw_rect.center().x - total_w * 0.5;
        let cy = draw_rect.center().y;
        let fg_a = fg.gamma_multiply(alpha);

        icons::draw(
            painter,
            Rect::from_center_size(Pos2::new(sx + icon_s * 0.5, cy), Vec2::splat(icon_s)),
            icon,
            fg_a,
            2.0,
        );
        painter.galley(
            Pos2::new(sx + icon_s + gap, cy - galley.size().y * 0.5),
            galley,
            fg_a,
        );
    }
    resp
}

pub fn styled_slider_u32(
    ui: &mut egui::Ui,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    step: u32,
    width: f32,
    p: &Palette,
) -> bool {
    let min = *range.start() as f32;
    let max = (*range.end() as f32).max(min + 1.0);
    let desired = Vec2::new(width.max(120.0), 26.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

    let mut changed = false;
    if (resp.clicked() || resp.dragged()) && ui.is_enabled() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let pad = 10.0;
            let t = ((pos.x - (rect.left() + pad)) / (rect.width() - pad * 2.0)).clamp(0.0, 1.0);
            let raw = min + t * (max - min);
            let stepped = if step > 1 {
                ((raw / step as f32).round() * step as f32).clamp(min, max)
            } else {
                raw.round().clamp(min, max)
            } as u32;
            if stepped != *value {
                *value = stepped;
                changed = true;
            }
        }
    }

    if ui.is_rect_visible(rect) {
        let pad = 10.0;
        let frac = ((*value as f32 - min) / (max - min)).clamp(0.0, 1.0);
        let ht = ease_out(ui.ctx().animate_bool_with_time(
            resp.id,
            resp.hovered() || resp.dragged(),
            0.16,
        ));
        let track_h = 8.0;
        let track_rect = Rect::from_min_max(
            Pos2::new(rect.left() + pad, rect.center().y - track_h * 0.5),
            Pos2::new(rect.right() - pad, rect.center().y + track_h * 0.5),
        );
        let track_bg = if p.is_dark {
            Color32::from_rgb(38, 42, 54)
        } else {
            Color32::from_rgb(218, 226, 238)
        };
        ui.painter()
            .rect_filled(track_rect, CornerRadius::same(99), track_bg);
        ui.painter().rect_stroke(
            track_rect,
            CornerRadius::same(99),
            Stroke::new(1.0_f32, p.border_bright),
            StrokeKind::Inside,
        );

        let knob_x = track_rect.left() + track_rect.width() * frac;
        let fill_rect = Rect::from_min_max(
            track_rect.min,
            Pos2::new(knob_x.max(track_rect.left() + 6.0), track_rect.bottom()),
        );
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(99), p.accent);

        let knob_c = Pos2::new(knob_x, rect.center().y);
        if ht > 0.04 {
            ui.painter()
                .circle_filled(knob_c, 12.0 + ht * 3.0, p.accent.gamma_multiply(0.24 * ht));
        }
        let knob_r = 9.0 + ht * 1.4;
        ui.painter().circle_filled(
            knob_c,
            knob_r,
            if p.is_dark { Color32::WHITE } else { p.accent },
        );
        ui.painter()
            .circle_stroke(knob_c, knob_r, Stroke::new(2.0_f32, p.accent));
    }
    changed
}

pub fn segmented_pill(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    p: &Palette,
) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), bold_font(11.5), p.text);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new((galley.size().x + 24.0).max(60.0), 30.0),
        egui::Sense::click(),
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let ht = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id, resp.hovered(), 0.16),
        );
        let st = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("s"), selected, 0.20),
        );
        let cr = CornerRadius::same(9);
        let fill = blend(blend(p.surface, p.card_hover, ht), p.accent, st);
        let border = blend(blend(p.border, p.border_bright, ht), p.accent, st);
        let fg = blend(blend(p.text_muted, p.text, ht), p.accent_text, st);
        ui.painter().rect_filled(rect, cr, fill);
        ui.painter()
            .rect_stroke(rect, cr, Stroke::new(1.0_f32, border), StrokeKind::Inside);
        ui.painter().galley(
            Pos2::new(
                rect.center().x - galley.size().x * 0.5,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }
    resp
}

pub fn toggle_row(ui: &mut egui::Ui, value: &mut bool, label: &str, p: &Palette) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        if toggle_switch(ui, *value, p).clicked() {
            *value = !*value;
            changed = true;
        }
        let resp = ui.add(
            egui::Label::new(egui::RichText::new(label).size(12.5).color(if *value {
                p.text
            } else {
                p.text_muted
            }))
            .sense(egui::Sense::click()),
        );
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if resp.clicked() {
            *value = !*value;
            changed = true;
        }
    });
    changed
}

pub fn section_header(ui: &mut egui::Ui, icon: Icon, title: &str, p: &Palette) {
    ui.horizontal(|ui| {
        let (ir, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(ir, CornerRadius::same(7), p.accent_soft);
        icons::draw(ui.painter(), ir.shrink(6.0), icon, p.accent, 1.65);
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(title)
                .font(bold_font(14.5))
                .color(p.text),
        );
    });
}

pub fn toggle_switch(ui: &mut egui::Ui, on: bool, p: &Palette) -> egui::Response {
    let desired = Vec2::new(40.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let how_on = ease_out(ui.ctx().animate_bool_with_time(resp.id, on, 0.20));
        let ht = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.15),
        );
        let bg = blend(p.card_hover, p.accent, how_on);
        let border = blend(p.border_bright, p.accent, how_on.max(ht * 0.6));
        let r = rect.height() * 0.5;
        if ht > 0.04 {
            ui.painter().rect_filled(
                rect.expand(2.0 * ht),
                CornerRadius::same((r + 2.0) as u8),
                p.accent.gamma_multiply(0.16 * ht),
            );
        }
        ui.painter()
            .rect_filled(rect, CornerRadius::same(r as u8), bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(r as u8),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
        let knob_x = egui::lerp((rect.left() + r)..=(rect.right() - r), how_on);
        let knob_r = r - 3.2 + ht * 0.6;
        ui.painter().circle_filled(
            Pos2::new(knob_x, rect.center().y),
            knob_r,
            if how_on > 0.5 {
                p.accent_text
            } else {
                p.text_muted
            },
        );
    }
    resp
}
