pub mod accounts;
pub mod ai_chat;
pub mod bottom_dock;
pub mod console;
pub mod dev;
pub mod extras;
pub mod feed;
pub mod friends;
pub mod home;
pub mod icons;
pub mod mods;
pub mod settings;
pub mod sidebar;
pub mod skin_preview;
pub mod topbar;
pub mod versions;

use crate::app::MilwhyApp;
use crate::models::account::AccountType;
use crate::theme::{bold_font, Palette};
use egui::{Color32, CornerRadius, Rect, Stroke, Vec2};

pub fn draw_account_avatar(
    ui: &mut egui::Ui,
    app: &MilwhyApp,
    username: &str,
    account_type: AccountType,
    size: f32,
    p: &Palette,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let rounding = CornerRadius::same(0);

    let custom_key = format!("avatar:{}", username.to_lowercase());
    let custom_tex = app.custom_avatar_textures.get(&custom_key);
    let skin_tex = app.skin_textures.get(username);

    if let Some(tex) = custom_tex.or(skin_tex) {
        ui.painter().image(
            tex.id(),
            rect,
            Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        let base_col = match account_type {
            AccountType::ElyBy => Color32::from_rgb(26, 179, 148),
            AccountType::Microsoft => Color32::from_rgb(0, 164, 239),
            AccountType::Milwhy => Color32::from_rgb(31, 145, 90),
            AccountType::Offline => {
                let hash: usize = username
                    .bytes()
                    .fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
                let hues = [
                    Color32::from_rgb(52, 211, 153),
                    Color32::from_rgb(96, 165, 250),
                    Color32::from_rgb(167, 139, 250),
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgb(244, 114, 182),
                ];
                hues[hash % hues.len()]
            }
        };
        ui.painter()
            .rect_filled(rect, rounding, base_col.gamma_multiply(0.24));
        let letter = username
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            letter,
            bold_font(size * 0.44),
            p.text,
        );
    }
}

pub fn draw_build_icon(ui: &mut egui::Ui, app: &MilwhyApp, build_id: &str, size: f32, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_build_icon(ui.painter(), rect, app, build_id, p);
}

pub fn paint_build_icon(
    painter: &egui::Painter,
    rect: Rect,
    app: &MilwhyApp,
    build_id: &str,
    p: &Palette,
) {
    let rounding = CornerRadius::same((rect.width() * 0.2).round() as u8);
    if let Some(tex) = app.build_icon_textures.get(build_id) {
        painter.image(
            tex.id(),
            rect,
            Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        painter.rect_stroke(
            rect,
            rounding,
            Stroke::new(1.0_f32, p.border_bright),
            egui::StrokeKind::Inside,
        );
        return;
    }

    let grass_top = Color32::from_rgb(93, 179, 59);
    let grass_mid = Color32::from_rgb(76, 153, 47);
    let grass_dark = Color32::from_rgb(56, 120, 36);
    let dirt_base = Color32::from_rgb(134, 96, 67);
    let dirt_dark = Color32::from_rgb(104, 71, 47);
    let dirt_light = Color32::from_rgb(156, 115, 81);
    let stone_speck = Color32::from_rgb(122, 122, 122);

    painter.rect_filled(rect, rounding, dirt_base);

    let grid = 8usize;
    let pad = rect.width() * 0.08;
    let inner = rect.shrink(pad);
    let cell_w = inner.width() / grid as f32;
    let cell_h = inner.height() / grid as f32;

    let grass_rows = [2usize, 3, 2, 2, 3, 2, 3, 2];

    for x in 0..grid {
        let g_end = grass_rows[x];
        for y in 0..grid {
            let col = if y == 0 {
                if (x + y) % 3 == 0 {
                    grass_top
                } else {
                    grass_mid
                }
            } else if y < g_end {
                if (x * 7 + y * 3) % 4 == 0 {
                    grass_dark
                } else {
                    grass_mid
                }
            } else if y == g_end {
                if x % 2 == 0 {
                    dirt_dark
                } else {
                    dirt_base
                }
            } else {
                match (x * 13 + y * 7) % 9 {
                    0 => stone_speck,
                    1 | 4 => dirt_dark,
                    2 | 6 => dirt_light,
                    _ => dirt_base,
                }
            };
            let cell = Rect::from_min_size(
                egui::Pos2::new(
                    inner.left() + x as f32 * cell_w,
                    inner.top() + y as f32 * cell_h,
                ),
                Vec2::new(cell_w + 0.4, cell_h + 0.4),
            );
            painter.rect_filled(cell, CornerRadius::ZERO, col);
        }
    }

    painter.rect_stroke(
        rect,
        rounding,
        Stroke::new(1.0_f32, p.border_bright),
        egui::StrokeKind::Inside,
    );
}

pub fn draw_plus_badge(ui: &mut egui::Ui) {
    let t = ui.input(|i| i.time) as f32;
    let size = Vec2::new(42.0, 17.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let cr = CornerRadius::same(5);
    let phase = (t * 2.2).sin() * 0.5 + 0.5;
    let left = Color32::from_rgb(
        (28.0 + 34.0 * phase) as u8,
        (165.0 + 55.0 * phase) as u8,
        (242.0 + 13.0 * phase) as u8,
    );
    let mid = Color32::from_rgb(
        (110.0 + 60.0 * (1.0 - phase)) as u8,
        (218.0 + 32.0 * (1.0 - phase)) as u8,
        255,
    );
    let right = Color32::from_rgb(
        (56.0 + 48.0 * (1.0 - phase)) as u8,
        (189.0 + 50.0 * phase) as u8,
        255,
    );
    ui.painter().rect_filled(rect, cr, left);
    let seg_w = rect.width() / 3.0;
    ui.painter().rect_filled(
        Rect::from_min_size(egui::Pos2::new(rect.left() + seg_w, rect.top()), Vec2::new(seg_w, rect.height())),
        CornerRadius::ZERO,
        mid,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(egui::Pos2::new(rect.left() + seg_w * 2.0, rect.top()), Vec2::new(seg_w, rect.height())),
        cr,
        right,
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "PLUS",
        bold_font(9.5),
        Color32::from_rgb(6, 24, 38),
    );
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
}
