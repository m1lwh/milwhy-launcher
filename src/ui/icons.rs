use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Home,
    Accounts,
    Mods,
    Console,
    Settings,
    Play,
    Stop,
    Download,
    Refresh,
    Folder,
    Trash,
    Plus,
    Close,
    Check,
    Bolt,
    Copy,
    Terminal,
    Cpu,
    Memory,
    Palette,
    Image,
    Sparkles,
    Globe,
    Camera,
    FileText,
    Alert,
    Sliders,
    Key,
    Info,
    ElyBy,
    Microsoft,
    Offline,
    Milwhy,
    Discord,
    DonationAlerts,
    Upload,
}

pub fn draw(painter: &Painter, rect: Rect, icon: Icon, color: Color32, stroke_w: f32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let st = Stroke::new(stroke_w, color);

    match icon {
        Icon::Home => {
            let roof_top = Pos2::new(c.x, c.y - s * 0.85);
            let roof_l = Pos2::new(c.x - s * 0.9, c.y - s * 0.05);
            let roof_r = Pos2::new(c.x + s * 0.9, c.y - s * 0.05);
            painter.line_segment([roof_l, roof_top], st);
            painter.line_segment([roof_top, roof_r], st);

            let body_l = c.x - s * 0.66;
            let body_r = c.x + s * 0.66;
            let body_b = c.y + s * 0.82;
            painter.line_segment(
                [Pos2::new(body_l, c.y - s * 0.15), Pos2::new(body_l, body_b)],
                st,
            );
            painter.line_segment(
                [Pos2::new(body_r, c.y - s * 0.15), Pos2::new(body_r, body_b)],
                st,
            );
            painter.line_segment([Pos2::new(body_l, body_b), Pos2::new(body_r, body_b)], st);
            let door_w = s * 0.30;
            painter.line_segment(
                [
                    Pos2::new(c.x - door_w, body_b),
                    Pos2::new(c.x - door_w, c.y + s * 0.25),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + door_w, body_b),
                    Pos2::new(c.x + door_w, c.y + s * 0.25),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - door_w, c.y + s * 0.25),
                    Pos2::new(c.x + door_w, c.y + s * 0.25),
                ],
                st,
            );
        }
        Icon::Accounts => {
            painter.circle_stroke(Pos2::new(c.x, c.y - s * 0.34), s * 0.34, st);
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let t = std::f32::consts::PI + (i as f32 / 12.0) * std::f32::consts::PI;
                    Pos2::new(
                        c.x + t.cos() * s * 0.74,
                        c.y + s * 0.78 + t.sin() * s * 0.56,
                    )
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Mods => {
            let g = s * 0.14;
            let b = s * 0.62;
            let cr = CornerRadius::same(2);
            let rects = [
                Rect::from_min_size(Pos2::new(c.x - b - g, c.y - b - g), Vec2::splat(b)),
                Rect::from_min_size(Pos2::new(c.x + g, c.y - b - g), Vec2::splat(b)),
                Rect::from_min_size(Pos2::new(c.x - b - g, c.y + g), Vec2::splat(b)),
                Rect::from_min_size(Pos2::new(c.x + g, c.y + g), Vec2::splat(b)),
            ];
            for (i, r) in rects.iter().enumerate() {
                if i == 1 {
                    painter.rect_filled(*r, cr, color.gamma_multiply(0.45));
                }
                painter.rect_stroke(*r, cr, st, egui::StrokeKind::Middle);
            }
        }
        Icon::Console | Icon::Terminal => {
            let box_r = Rect::from_center_size(c, Vec2::new(s * 1.66, s * 1.36));
            painter.rect_stroke(box_r, CornerRadius::same(3), st, egui::StrokeKind::Middle);
            let px = c.x - s * 0.45;
            painter.line_segment(
                [Pos2::new(px, c.y - s * 0.25), Pos2::new(px + s * 0.30, c.y)],
                st,
            );
            painter.line_segment(
                [Pos2::new(px + s * 0.30, c.y), Pos2::new(px, c.y + s * 0.25)],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.04, c.y + s * 0.26),
                    Pos2::new(c.x + s * 0.48, c.y + s * 0.26),
                ],
                st,
            );
        }
        Icon::Settings => {
            painter.circle_stroke(c, s * 0.36, st);
            let outer = s * 0.88;
            let inner = s * 0.58;
            let mut pts = Vec::with_capacity(16);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::TAU / 8.0;
                let a1 = a - 0.17;
                let a2 = a + 0.17;
                let a3 = a + std::f32::consts::TAU / 16.0 - 0.15;
                let a4 = a + std::f32::consts::TAU / 16.0 + 0.15;
                pts.push(Pos2::new(c.x + a1.cos() * outer, c.y + a1.sin() * outer));
                pts.push(Pos2::new(c.x + a2.cos() * outer, c.y + a2.sin() * outer));
                pts.push(Pos2::new(c.x + a3.cos() * inner, c.y + a3.sin() * inner));
                pts.push(Pos2::new(c.x + a4.cos() * inner, c.y + a4.sin() * inner));
            }
            painter.add(egui::Shape::closed_line(pts, st));
        }
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - s * 0.50, c.y - s * 0.72),
                Pos2::new(c.x + s * 0.72, c.y),
                Pos2::new(c.x - s * 0.50, c.y + s * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Stop => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.15));
            painter.rect_filled(r, CornerRadius::same(2), color);
        }
        Icon::Download => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.76),
                    Pos2::new(c.x, c.y + s * 0.28),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.44, c.y - s * 0.10),
                    Pos2::new(c.x, c.y + s * 0.34),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.44, c.y - s * 0.10),
                    Pos2::new(c.x, c.y + s * 0.34),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.74, c.y + s * 0.70),
                    Pos2::new(c.x + s * 0.74, c.y + s * 0.70),
                ],
                st,
            );
        }
        Icon::Refresh => {
            let r = s * 0.68;
            let pts: Vec<Pos2> = (0..=18)
                .map(|i| {
                    let a = -0.35 + (i as f32 / 18.0) * (std::f32::consts::TAU * 0.78);
                    Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
            let tip = Pos2::new(c.x + (-0.35f32).cos() * r, c.y + (-0.35f32).sin() * r);
            painter.line_segment([tip, Pos2::new(tip.x - s * 0.08, tip.y - s * 0.42)], st);
            painter.line_segment([tip, Pos2::new(tip.x - s * 0.42, tip.y + s * 0.04)], st);
        }
        Icon::Folder => {
            let l = c.x - s * 0.80;
            let r = c.x + s * 0.80;
            let t = c.y - s * 0.56;
            let b = c.y + s * 0.62;
            let pts = vec![
                Pos2::new(l, t),
                Pos2::new(c.x - s * 0.12, t),
                Pos2::new(c.x + s * 0.08, t + s * 0.24),
                Pos2::new(r, t + s * 0.24),
                Pos2::new(r, b),
                Pos2::new(l, b),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
        }
        Icon::Trash => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.70, c.y - s * 0.42),
                    Pos2::new(c.x + s * 0.70, c.y - s * 0.42),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y - s * 0.70),
                    Pos2::new(c.x + s * 0.28, c.y - s * 0.70),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y - s * 0.70),
                    Pos2::new(c.x - s * 0.28, c.y - s * 0.42),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.28, c.y - s * 0.70),
                    Pos2::new(c.x + s * 0.28, c.y - s * 0.42),
                ],
                st,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.50, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.50, c.y + s * 0.72),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.14),
                    Pos2::new(c.x, c.y + s * 0.44),
                ],
                st,
            );
        }
        Icon::Plus => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.66, c.y),
                    Pos2::new(c.x + s * 0.66, c.y),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.66),
                    Pos2::new(c.x, c.y + s * 0.66),
                ],
                st,
            );
        }
        Icon::Close => {
            let d = s * 0.58;
            painter.line_segment(
                [Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)],
                st,
            );
        }
        Icon::Check => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.64, c.y + s * 0.04),
                    Pos2::new(c.x - s * 0.16, c.y + s * 0.52),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.16, c.y + s * 0.52),
                    Pos2::new(c.x + s * 0.68, c.y - s * 0.46),
                ],
                st,
            );
        }
        Icon::Bolt => {
            let pts = vec![
                Pos2::new(c.x + s * 0.12, c.y - s * 0.85),
                Pos2::new(c.x - s * 0.58, c.y + s * 0.06),
                Pos2::new(c.x - s * 0.02, c.y + s * 0.06),
                Pos2::new(c.x - s * 0.16, c.y + s * 0.85),
                Pos2::new(c.x + s * 0.58, c.y - s * 0.10),
                Pos2::new(c.x + s * 0.02, c.y - s * 0.10),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Copy => {
            let back = Rect::from_center_size(
                Pos2::new(c.x - s * 0.18, c.y - s * 0.18),
                Vec2::new(s * 0.96, s * 1.12),
            );
            let front = Rect::from_center_size(
                Pos2::new(c.x + s * 0.20, c.y + s * 0.20),
                Vec2::new(s * 0.96, s * 1.12),
            );
            painter.rect_stroke(
                back,
                CornerRadius::same(2),
                Stroke::new(stroke_w, color.gamma_multiply(0.55)),
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(front, CornerRadius::same(2), st, egui::StrokeKind::Middle);
        }
        Icon::Cpu => {
            let core = Rect::from_center_size(c, Vec2::splat(s * 1.04));
            painter.rect_stroke(core, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            for off in [-0.28, 0.28] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * off, c.y - s * 0.52),
                        Pos2::new(c.x + s * off, c.y - s * 0.84),
                    ],
                    st,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * off, c.y + s * 0.52),
                        Pos2::new(c.x + s * off, c.y + s * 0.84),
                    ],
                    st,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x - s * 0.52, c.y + s * off),
                        Pos2::new(c.x - s * 0.84, c.y + s * off),
                    ],
                    st,
                );
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * 0.52, c.y + s * off),
                        Pos2::new(c.x + s * 0.84, c.y + s * off),
                    ],
                    st,
                );
            }
        }
        Icon::Memory => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.66, s * 0.96));
            painter.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            for off in [-0.42, 0.0, 0.42] {
                let chip = Rect::from_center_size(
                    Pos2::new(c.x + s * off, c.y - s * 0.04),
                    Vec2::new(s * 0.26, s * 0.36),
                );
                painter.rect_filled(chip, CornerRadius::same(1), color.gamma_multiply(0.7));
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * off, c.y + s * 0.48),
                        Pos2::new(c.x + s * off, c.y + s * 0.72),
                    ],
                    st,
                );
            }
        }
        Icon::Palette => {
            painter.circle_stroke(c, s * 0.76, st);
            painter.circle_filled(Pos2::new(c.x - s * 0.30, c.y - s * 0.20), s * 0.14, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.16, c.y - s * 0.34), s * 0.14, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.32, c.y + s * 0.14), s * 0.14, color);
            painter.circle_filled(Pos2::new(c.x - s * 0.18, c.y + s * 0.28), s * 0.14, color);
        }
        Icon::Image => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.62, s * 1.32));
            painter.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.circle_filled(Pos2::new(c.x - s * 0.36, c.y - s * 0.22), s * 0.16, color);
            painter.line_segment(
                [
                    Pos2::new(r.left() + s * 0.16, r.bottom() - s * 0.16),
                    Pos2::new(c.x + s * 0.14, c.y + s * 0.02),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.14, c.y + s * 0.02),
                    Pos2::new(r.right() - s * 0.16, r.bottom() - s * 0.16),
                ],
                st,
            );
        }
        Icon::Sparkles => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.82),
                Pos2::new(c.x + s * 0.22, c.y - s * 0.22),
                Pos2::new(c.x + s * 0.82, c.y),
                Pos2::new(c.x + s * 0.22, c.y + s * 0.22),
                Pos2::new(c.x, c.y + s * 0.82),
                Pos2::new(c.x - s * 0.22, c.y + s * 0.22),
                Pos2::new(c.x - s * 0.82, c.y),
                Pos2::new(c.x - s * 0.22, c.y - s * 0.22),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
        }
        Icon::Globe => {
            painter.circle_stroke(c, s * 0.74, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.74, c.y),
                    Pos2::new(c.x + s * 0.74, c.y),
                ],
                st,
            );
            let rx = s * 0.34;
            let pts_l: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0) * std::f32::consts::PI;
                    Pos2::new(c.x + a.cos() * rx, c.y + a.sin() * s * 0.74)
                })
                .collect();
            let pts_r: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_2 + (i as f32 / 16.0) * std::f32::consts::PI;
                    Pos2::new(c.x + a.cos() * rx, c.y + a.sin() * s * 0.74)
                })
                .collect();
            painter.add(egui::Shape::line(pts_l, st));
            painter.add(egui::Shape::line(pts_r, st));
        }
        Icon::Camera => {
            let body = Rect::from_center_size(
                Pos2::new(c.x, c.y + s * 0.12),
                Vec2::new(s * 1.62, s * 1.08),
            );
            painter.rect_stroke(body, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y - s * 0.62),
                    Pos2::new(c.x + s * 0.28, c.y - s * 0.62),
                ],
                st,
            );
            painter.circle_stroke(Pos2::new(c.x, c.y + s * 0.12), s * 0.30, st);
        }
        Icon::FileText => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.24, s * 1.56));
            painter.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            for y in [-0.30, 0.04, 0.38] {
                painter.line_segment(
                    [
                        Pos2::new(c.x - s * 0.32, c.y + s * y),
                        Pos2::new(c.x + s * 0.32, c.y + s * y),
                    ],
                    st,
                );
            }
        }
        Icon::Alert => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.76),
                Pos2::new(c.x + s * 0.80, c.y + s * 0.68),
                Pos2::new(c.x - s * 0.80, c.y + s * 0.68),
            ];
            painter.add(egui::Shape::closed_line(pts, st));
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.24),
                    Pos2::new(c.x, c.y + s * 0.22),
                ],
                st,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + s * 0.44), stroke_w * 0.75, color);
        }
        Icon::Sliders => {
            for (y, x_knob) in [(-0.46, -0.22), (0.0, 0.28), (0.46, -0.10)] {
                painter.line_segment(
                    [
                        Pos2::new(c.x - s * 0.74, c.y + s * y),
                        Pos2::new(c.x + s * 0.74, c.y + s * y),
                    ],
                    st,
                );
                painter.circle_filled(Pos2::new(c.x + s * x_knob, c.y + s * y), s * 0.18, color);
            }
        }
        Icon::Key => {
            painter.circle_stroke(Pos2::new(c.x - s * 0.38, c.y), s * 0.34, st);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.04, c.y),
                    Pos2::new(c.x + s * 0.78, c.y),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.46, c.y),
                    Pos2::new(c.x + s * 0.46, c.y + s * 0.32),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.72, c.y),
                    Pos2::new(c.x + s * 0.72, c.y + s * 0.24),
                ],
                st,
            );
        }
        Icon::Info => {
            painter.circle_filled(Pos2::new(c.x, c.y - s * 0.44), stroke_w * 0.85, color);
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y - s * 0.06),
                    Pos2::new(c.x, c.y + s * 0.60),
                ],
                st,
            );
        }
        Icon::ElyBy => {
            let mut hex = Vec::with_capacity(6);
            for i in 0..6 {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::TAU / 6.0;
                hex.push(Pos2::new(
                    c.x + a.cos() * s * 0.88,
                    c.y + a.sin() * s * 0.88,
                ));
            }
            painter.add(egui::Shape::convex_polygon(
                hex,
                color.gamma_multiply(0.22),
                st,
            ));
            let lx = c.x - s * 0.34;
            let rx = c.x + s * 0.34;
            painter.line_segment(
                [Pos2::new(lx, c.y - s * 0.36), Pos2::new(lx, c.y + s * 0.36)],
                st,
            );
            painter.line_segment(
                [Pos2::new(lx, c.y - s * 0.36), Pos2::new(rx, c.y - s * 0.36)],
                st,
            );
            painter.line_segment([Pos2::new(lx, c.y), Pos2::new(rx - s * 0.12, c.y)], st);
            painter.line_segment(
                [Pos2::new(lx, c.y + s * 0.36), Pos2::new(rx, c.y + s * 0.36)],
                st,
            );
        }
        Icon::Microsoft => {
            let g = s * 0.10;
            let b = s * 0.68;
            let r1 = Rect::from_min_size(
                Pos2::new(c.x - b - g * 0.5, c.y - b - g * 0.5),
                Vec2::splat(b),
            );
            let r2 =
                Rect::from_min_size(Pos2::new(c.x + g * 0.5, c.y - b - g * 0.5), Vec2::splat(b));
            let r3 =
                Rect::from_min_size(Pos2::new(c.x - b - g * 0.5, c.y + g * 0.5), Vec2::splat(b));
            let r4 = Rect::from_min_size(Pos2::new(c.x + g * 0.5, c.y + g * 0.5), Vec2::splat(b));
            painter.rect_filled(r1, CornerRadius::same(1), Color32::from_rgb(242, 80, 34));
            painter.rect_filled(r2, CornerRadius::same(1), Color32::from_rgb(127, 186, 0));
            painter.rect_filled(r3, CornerRadius::same(1), Color32::from_rgb(0, 164, 239));
            painter.rect_filled(r4, CornerRadius::same(1), Color32::from_rgb(255, 185, 0));
        }
        Icon::Offline => {
            let box_r = Rect::from_center_size(c, Vec2::splat(s * 1.48));
            painter.rect_filled(box_r, CornerRadius::same(3), color.gamma_multiply(0.18));
            painter.rect_stroke(box_r, CornerRadius::same(3), st, egui::StrokeKind::Middle);
            let e_y = c.y - s * 0.10;
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x - s * 0.30, e_y), Vec2::splat(s * 0.24)),
                CornerRadius::same(1),
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(c.x + s * 0.30, e_y), Vec2::splat(s * 0.24)),
                CornerRadius::same(1),
                color,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y + s * 0.30),
                    Pos2::new(c.x + s * 0.28, c.y + s * 0.30),
                ],
                st,
            );
        }
        Icon::Milwhy => {
            let l = c.x - s * 0.68;
            let r = c.x + s * 0.68;
            let t = c.y - s * 0.56;
            let b = c.y + s * 0.58;
            let mid_y = c.y + s * 0.04;
            painter.line_segment([Pos2::new(l, b), Pos2::new(l, t)], st);
            painter.line_segment([Pos2::new(l, t), Pos2::new(c.x, mid_y)], st);
            painter.line_segment([Pos2::new(c.x, mid_y), Pos2::new(r, t)], st);
            painter.line_segment([Pos2::new(r, t), Pos2::new(r, b)], st);
        }
        Icon::Discord => {
            let outline = vec![
                Pos2::new(c.x - s * 0.42, c.y - s * 0.62),
                Pos2::new(c.x - s * 0.24, c.y - s * 0.50),
                Pos2::new(c.x + s * 0.24, c.y - s * 0.50),
                Pos2::new(c.x + s * 0.42, c.y - s * 0.62),
                Pos2::new(c.x + s * 0.72, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.88, c.y + s * 0.16),
                Pos2::new(c.x + s * 0.76, c.y + s * 0.54),
                Pos2::new(c.x + s * 0.42, c.y + s * 0.66),
                Pos2::new(c.x + s * 0.26, c.y + s * 0.48),
                Pos2::new(c.x - s * 0.26, c.y + s * 0.48),
                Pos2::new(c.x - s * 0.42, c.y + s * 0.66),
                Pos2::new(c.x - s * 0.76, c.y + s * 0.54),
                Pos2::new(c.x - s * 0.88, c.y + s * 0.16),
                Pos2::new(c.x - s * 0.72, c.y - s * 0.42),
            ];
            painter.add(egui::Shape::convex_polygon(outline, color, Stroke::NONE));
            let eye_col = Color32::from_rgb(14, 16, 22);
            painter.circle_filled(Pos2::new(c.x - s * 0.30, c.y + s * 0.04), s * 0.19, eye_col);
            painter.circle_filled(Pos2::new(c.x + s * 0.30, c.y + s * 0.04), s * 0.19, eye_col);
        }
        Icon::DonationAlerts => {
            painter.circle_filled(Pos2::new(c.x - s * 0.34, c.y - s * 0.24), s * 0.36, color);
            painter.circle_filled(Pos2::new(c.x + s * 0.34, c.y - s * 0.24), s * 0.36, color);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - s * 0.68, c.y - s * 0.04),
                    Pos2::new(c.x + s * 0.68, c.y - s * 0.04),
                    Pos2::new(c.x, c.y + s * 0.74),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Upload => {
            painter.line_segment(
                [
                    Pos2::new(c.x, c.y + s * 0.32),
                    Pos2::new(c.x, c.y - s * 0.68),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.42, c.y - s * 0.26),
                    Pos2::new(c.x, c.y - s * 0.68),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x + s * 0.42, c.y - s * 0.26),
                    Pos2::new(c.x, c.y - s * 0.68),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.72, c.y + s * 0.68),
                    Pos2::new(c.x + s * 0.72, c.y + s * 0.68),
                ],
                st,
            );
        }
    }
}
