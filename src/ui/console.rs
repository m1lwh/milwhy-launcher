use crate::app::{MilwhyApp, ToastKind};
use crate::core::fastfetch::{self, SystemInfo};
use crate::i18n::Strings;
use crate::theme::{
    action_button, bold_font, draw_card_frame, icon_button, mono_font, styled_input, Palette,
};
use crate::ui::icons::Icon;
use egui::text::{LayoutJob, LayoutSection, TextFormat, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Sense, Shape, Stroke, Vec2,
};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    let idle = app.running_child.is_none();
    // Fastfetch is the empty-state screen only until the first launch in this
    // launcher session. After the game exits/crashes we keep showing the logs.
    let show_fastfetch = idle && !app.game_started_once;
    let ff_info = if show_fastfetch {
        fastfetch::shared()
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    } else {
        None
    };

    if show_fastfetch {
        show_idle_toolbar(app, ui, p, s, ff_info.as_ref());
    } else {
        show_logs_toolbar(app, ui, p, s);
    }

    ui.add_space(10.0);

    let term_h = ui.available_height();
    let frame = egui::Frame::new()
        .fill(if p.is_dark {
            Color32::from_rgb(7, 9, 14)
        } else {
            Color32::from_rgb(24, 28, 36)
        })
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12));

    if show_fastfetch {
        frame.show(ui, |ui| {
            ui.set_min_height((term_h - 24.0).max(160.0));
            if let Some(info) = ff_info.as_ref() {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        draw_fastfetch(ui, info);
                    });
            } else {
                draw_fastfetch_loading(ui, p, term_h);
            }
        });
    } else {
        frame.show(ui, |ui| {
            ui.set_min_height((term_h - 24.0).max(160.0));
            let q = app.log_search.to_lowercase();
            let only_err = app.log_only_errors;
            let filtered: Vec<&String> = app
                .logs
                .iter()
                .filter(|line| {
                    if only_err {
                        let up = line.to_uppercase();
                        if !(up.contains("ERROR")
                            || up.contains("WARN")
                            || up.contains("ERR")
                            || up.contains("EXCEPTION")
                            || up.contains("FATAL"))
                        {
                            return false;
                        }
                    }
                    if !q.is_empty() && !line.to_lowercase().contains(&q) {
                        return false;
                    }
                    true
                })
                .collect();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(app.log_auto_scroll)
                .show_rows(ui, 16.5, filtered.len(), |ui, row_range| {
                    for i in row_range {
                        let line = filtered[i];
                        let col = if line.contains("[ERR]")
                            || line.contains("/ERROR")
                            || line.contains("Exception")
                            || line.contains("FATAL")
                        {
                            Color32::from_rgb(248, 113, 113)
                        } else if line.contains("[WARN]") || line.contains("/WARN") {
                            Color32::from_rgb(251, 191, 36)
                        } else if line.starts_with("[MILWHY]")
                            || line.starts_with("[ELY]")
                            || line.starts_with("[FABRIC]")
                            || line.starts_with("[LAUNCH]")
                        {
                            p.accent
                        } else {
                            Color32::from_rgb(203, 213, 225)
                        };
                        ui.label(
                            egui::RichText::new(line)
                                .font(mono_font(11.0))
                                .color(col),
                        );
                    }
                });
        });
    }

    if app.running_child.is_some() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (d, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, p.success);
            ui.label(
                egui::RichText::new(app.running_version.as_deref().unwrap_or(""))
                    .font(bold_font(11.5))
                    .color(p.success),
            );
        });
    }
}

fn show_idle_toolbar(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    s: &Strings,
    info: Option<&SystemInfo>,
) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            let t = ui.input(|i| i.time) as f32;
            let pulse = (t * 2.2).sin() * 0.5 + 0.5;
            let (d, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            let center = d.center();
            ui.painter().circle_filled(
                center,
                3.2,
                p.accent.gamma_multiply(0.72 + 0.28 * pulse),
            );
            ui.painter().circle_stroke(
                center,
                5.0 + 2.2 * pulse,
                Stroke::new(
                    1.0_f32,
                    p.accent.gamma_multiply(0.10 + 0.28 * (1.0 - pulse)),
                ),
            );
            ui.label(
                egui::RichText::new("Minecraft не запущен")
                    .font(bold_font(11.5))
                    .color(p.text),
            );
            if let Some(info) = info {
                ui.label(
                    egui::RichText::new("-")
                        .font(regular_font(11.0))
                        .color(p.text_dim),
                );
                ui.label(
                    egui::RichText::new(&info.os_name)
                        .font(regular_font(11.0))
                        .color(p.text_muted),
                );
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(info) = info {
                    if icon_button(
                        ui,
                        Icon::Copy,
                        30.0,
                        p,
                        p.text_muted,
                        p.surface,
                        p.card_hover,
                        s.copy_all,
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(info.plain_text());
                        app.toast("Отчёт скопирован", ToastKind::Success);
                    }
                }
            });
        });
    });
}

fn show_logs_toolbar(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            styled_input(ui, &mut app.log_search, 220.0, false, p);
            ui.checkbox(&mut app.log_only_errors, "WARN / ERR");
            ui.checkbox(&mut app.log_auto_scroll, "Автопрокрутка");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    Icon::Trash,
                    30.0,
                    p,
                    p.text_muted,
                    p.surface,
                    p.danger.gamma_multiply(0.18),
                    s.clear,
                )
                .clicked()
                {
                    app.logs.clear();
                }
                if icon_button(
                    ui,
                    Icon::Copy,
                    30.0,
                    p,
                    p.text_muted,
                    p.surface,
                    p.card_hover,
                    s.copy_all,
                )
                .clicked()
                {
                    let all = app.logs.iter().cloned().collect::<Vec<_>>().join("\n");
                    ui.ctx().copy_text(all);
                    app.toast("Скопировано", ToastKind::Success);
                }
                if !app.last_command_line.is_empty()
                    && action_button(
                        ui,
                        Some(Icon::Terminal),
                        "Команда",
                        Vec2::new(98.0, 30.0),
                        p.accent_soft,
                        p.accent.gamma_multiply(0.26),
                        p.accent,
                        None,
                        true,
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(app.last_command_line.clone());
                    app.toast("Команда скопирована", ToastKind::Success);
                }
            });
        });
    });
}

fn regular_font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Proportional)
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

fn lift(c: [u8; 3], amount: f32) -> [u8; 3] {
    let a = amount.clamp(0.0, 1.0);
    [
        (c[0] as f32 + (255.0 - c[0] as f32) * a) as u8,
        (c[1] as f32 + (255.0 - c[1] as f32) * a) as u8,
        (c[2] as f32 + (255.0 - c[2] as f32) * a) as u8,
    ]
}

fn draw_fastfetch_loading(ui: &mut egui::Ui, p: &Palette, term_h: f32) {
    let time = ui.input(|i| i.time) as f32;
    let w = ui.available_width();
    let h = (term_h - 24.0).max(160.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let center = Pos2::new(rect.center().x, rect.center().y - 12.0);
    let radius = 15.0;
    let ring_col = Color32::from_rgb(34, 41, 56);
    let accent = p.accent;
    let painter = ui.painter();
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, ring_col));
    let start = time * 4.2;
    let mut pts = Vec::with_capacity(24);
    for i in 0..=22 {
        let a = start + (i as f32 / 22.0) * 2.0;
        pts.push(Pos2::new(
            center.x + a.cos() * radius,
            center.y + a.sin() * radius,
        ));
    }
    painter.add(Shape::line(pts, Stroke::new(2.4_f32, accent)));
    let dot_a = start + 2.0;
    painter.circle_filled(
        Pos2::new(
            center.x + dot_a.cos() * radius,
            center.y + dot_a.sin() * radius,
        ),
        2.4,
        Color32::from_rgb(235, 245, 240),
    );
    painter.text(
        Pos2::new(center.x, center.y + 31.0),
        Align2::CENTER_CENTER,
        "Определение системы...",
        mono_font(11.5),
        Color32::from_rgb(203, 213, 225),
    );
    painter.text(
        Pos2::new(center.x, center.y + 48.0),
        Align2::CENTER_CENTER,
        "fastfetch",
        mono_font(10.0),
        Color32::from_rgb(92, 102, 122),
    );
}

fn draw_fastfetch(ui: &mut egui::Ui, info: &SystemInfo) {
    let time = ui.input(|i| i.time) as f32;
    let avail_w = ui.available_width();
    let max_cols = info
        .logo
        .iter()
        .map(|line| line.len())
        .max()
        .unwrap_or(20)
        .max(1);

    let target_logo_w = (avail_w - 300.0).clamp(150.0, (avail_w * 0.46).max(150.0));
    let logo_size = (target_logo_w / (max_cols as f32 * 0.62)).clamp(6.0, 11.0);
    let logo_line_h = (logo_size * 1.2).max(8.0);

    let logo_job = build_logo_job(info, logo_size, logo_line_h, time);
    let logo_galley = ui.fonts(|f| f.layout_job(logo_job));

    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (logo_rect, _) =
            ui.allocate_exact_size(logo_galley.size(), Sense::hover());
        let origin = Pos2::new(logo_rect.left(), logo_rect.top() + 2.0);
        ui.painter().galley(origin, logo_galley, Color32::WHITE);
        ui.add_space(22.0);
        ui.vertical(|ui| {
            let detail_w = (ui.available_width() - 4.0).max(180.0);
            let detail_job = build_details_job(info, detail_w, time);
            let galley = ui.fonts(|f| f.layout_job(detail_job));
            let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, Color32::WHITE);
        });
    });

    // Keep enough height for the logo even when the details column is shorter.
    let details_bottom = 4.0 + (info.details.len() as f32 + 3.0) * 16.2;
    let logo_bottom = 4.0 + info.logo.len() as f32 * logo_line_h + 10.0;
    let target_h = details_bottom.max(logo_bottom);
    let used = ui.min_rect().height();
    if used < target_h {
        ui.add_space(target_h - used);
    }
    ui.add_space(8.0);
}

fn push_section(
    job: &mut LayoutJob,
    text: &str,
    font: &FontId,
    color: Color32,
    line_height: f32,
) {
    if text.is_empty() {
        return;
    }
    let start = job.text.len();
    job.text.push_str(text);
    job.sections.push(LayoutSection {
        leading_space: 0.0,
        byte_range: start..job.text.len(),
        format: TextFormat {
            font_id: font.clone(),
            color,
            line_height: Some(line_height),
            ..Default::default()
        },
    });
}

fn build_logo_job(info: &SystemInfo, size: f32, line_height: f32, time: f32) -> LayoutJob {
    let font = mono_font(size);
    let tint = info.primary();
    let mut job = LayoutJob {
        wrap: TextWrapping {
            max_width: f32::INFINITY,
            ..Default::default()
        },
        ..Default::default()
    };
    for (y, line) in info.logo.iter().enumerate() {
        for (x, chip) in line.iter().enumerate() {
            let bx = x as f32;
            let by = y as f32;
            let band = ((bx * 0.17 - by * 0.58 + time * 2.35).sin() * 0.5 + 0.5).powf(5.0);
            let breathe = 0.76
                + 0.24
                    * ((time * 1.35 + by * 0.23 + bx * 0.035).sin() * 0.5 + 0.5);
            let mut out = [0u8; 3];
            for i in 0..3 {
                let base = chip.color[i] as f32 * breathe;
                let tinted = base * (1.0 - band * 0.46) + tint[i] as f32 * band * 0.46;
                out[i] = (tinted + (255.0 - tinted) * band * 0.18)
                    .clamp(0.0, 255.0) as u8;
            }
            let start = job.text.len();
            job.text.push(chip.ch);
            job.sections.push(LayoutSection {
                leading_space: 0.0,
                byte_range: start..job.text.len(),
                format: TextFormat {
                    font_id: font.clone(),
                    color: Color32::from_rgb(out[0], out[1], out[2]),
                    line_height: Some(line_height),
                    ..Default::default()
                },
            });
        }
        let start = job.text.len();
        job.text.push('\n');
        job.sections.push(LayoutSection {
            leading_space: 0.0,
            byte_range: start..job.text.len(),
            format: TextFormat {
                font_id: font.clone(),
                color: Color32::TRANSPARENT,
                line_height: Some(line_height),
                ..Default::default()
            },
        });
    }
    job
}

fn build_details_job(info: &SystemInfo, max_width: f32, time: f32) -> LayoutJob {
    let font = mono_font(11.2);
    let title_font = mono_font(12.0);
    let line_h = 16.2;
    let primary = lift(info.primary(), 0.18);
    let secondary = lift(info.secondary(), 0.1);
    let key_col = rgb(primary);
    let value_col = Color32::from_rgb(205, 214, 226);
    let muted = Color32::from_rgb(112, 122, 142);
    let separator = rgb(primary).gamma_multiply(0.62);

    let mut job = LayoutJob {
        wrap: TextWrapping {
            max_width,
            ..Default::default()
        },
        ..Default::default()
    };

    if let Some((user, host)) = info.title.split_once('@') {
        push_section(&mut job, user, &title_font, key_col, 17.5);
        push_section(&mut job, "@", &title_font, rgb(secondary), 17.5);
        push_section(&mut job, host, &title_font, key_col, 17.5);
    } else {
        push_section(&mut job, &info.title, &title_font, key_col, 17.5);
    }
    push_section(&mut job, "\n", &title_font, value_col, 17.5);
    let dash_len = info.title.chars().count().clamp(6, 32);
    let dashes = "-".repeat(dash_len);
    push_section(&mut job, &dashes, &font, separator, line_h);
    push_section(&mut job, "\n", &font, value_col, line_h);

    let _ = time;
    for (key, value) in &info.details {
        push_section(&mut job, key, &font, key_col, line_h);
        push_section(&mut job, ": ", &font, muted, line_h);
        push_section(&mut job, value, &font, value_col, line_h);
        push_section(&mut job, "\n", &font, value_col, line_h);
    }
    job
}
