use crate::app::{MilwhyApp, ToastKind};
use crate::i18n::Strings;
use crate::theme::{action_button, bold_font, draw_card_frame, icon_button, mono_font, styled_input, Palette};
use crate::ui::icons::Icon;
use egui::{Color32, CornerRadius, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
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

    ui.add_space(10.0);

    let term_h = ui.available_height();
    egui::Frame::new()
        .fill(if p.is_dark {
            Color32::from_rgb(7, 9, 14)
        } else {
            Color32::from_rgb(24, 28, 36)
        })
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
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

    if app.running_child.is_some() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (d, _) = ui.allocate_exact_size(Vec2::splat(8.0), egui::Sense::hover());
            ui.painter().circle_filled(d.center(), 4.0, p.success);
            ui.label(
                egui::RichText::new(
                    app.running_version.as_deref().unwrap_or(""),
                )
                .font(bold_font(11.5))
                .color(p.success),
            );
        });
    }
}
