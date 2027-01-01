use crate::mascot::assets::BBox;
use egui::{Color32, Painter, Pos2, Rect, Shape, TextureId, Vec2};

/// Source canvas size of every mascot GIF.
pub const CANVAS: f32 = 256.0;
/// Horizontal body centre and ground line on the shared 256x256 canvas.
/// Keeping these fixed prevents horizontal jumps when switching poses whose
/// alpha bounding boxes differ (standing, sitting, sleeping).
pub const CENTER_X: f32 = 128.0;
pub const GROUND_Y: f32 = 240.0;

fn scale_for(canvas_px: f32) -> f32 {
    canvas_px / CANVAS
}

/// Rectangle of the whole source canvas, aligned to the ground anchor.
pub fn canvas_rect(anchor: Pos2, canvas_px: f32) -> Rect {
    let s = scale_for(canvas_px);
    Rect::from_min_size(
        Pos2::new(anchor.x - CENTER_X * s, anchor.y - GROUND_Y * s),
        Vec2::splat(canvas_px),
    )
}

/// Visible sprite rectangle (alpha bbox of the current clip) in screen space.
pub fn visual_rect(anchor: Pos2, canvas_px: f32, bbox: BBox) -> Rect {
    let s = scale_for(canvas_px);
    Rect::from_min_max(
        Pos2::new(
            anchor.x + (bbox.min_x - CENTER_X) * s,
            anchor.y + (bbox.min_y - GROUND_Y) * s,
        ),
        Pos2::new(
            anchor.x + (bbox.max_x - CENTER_X) * s,
            anchor.y + (bbox.max_y - GROUND_Y) * s,
        ),
    )
}

pub fn paint_shadow(painter: &Painter, anchor: Pos2, canvas_px: f32, opacity: f32) {
    let center = Pos2::new(anchor.x, anchor.y + 1.0);
    let radius = Vec2::new(canvas_px * 0.19, canvas_px * 0.043);
    let alpha = (44.0 * opacity.clamp(0.0, 1.0)) as u8;
    painter.add(Shape::ellipse_filled(
        center,
        radius,
        Color32::from_black_alpha(alpha),
    ));
}

pub fn paint_texture(
    painter: &Painter,
    anchor: Pos2,
    canvas_px: f32,
    opacity: f32,
    texture: TextureId,
) {
    let rect = canvas_rect(anchor, canvas_px);
    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha == 0 {
        return;
    }
    painter.image(texture, rect, uv, Color32::from_white_alpha(alpha));
}
