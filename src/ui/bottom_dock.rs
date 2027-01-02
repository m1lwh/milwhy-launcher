use crate::app::{MilwhyApp, Page};
use crate::core::storage::format_bytes;
use crate::i18n::Strings;
use crate::models::account::AccountType;
use crate::models::version::VersionKind;
use crate::theme::{
    bold_font, draw_badge, loader_tag_colors, play_state_button, styled_input, Palette,
};
use crate::ui::draw_account_avatar;
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette, s: &Strings) {
    let bottom_inset = if crate::platform::is_i3() {
        crate::platform::I3_BOTTOM_INSET as i8
    } else {
        0
    };
    let dock_resp = egui::TopBottomPanel::bottom("milwhy_dock")
        .exact_height(78.0 + f32::from(bottom_inset))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin {
                    left: 20,
                    right: 20,
                    top: 12,
                    bottom: 12 + bottom_inset,
                }),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let acc_frame = egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_min_width(166.0);
                        ui.horizontal(|ui| {
                            if let Some(acc) = app.accounts.selected().cloned() {
                                draw_account_avatar(
                                    ui,
                                    app,
                                    &acc.username,
                                    acc.account_type,
                                    32.0,
                                    p,
                                );
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 0.0;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        ui.label(
                                            egui::RichText::new(&acc.username)
                                                .font(bold_font(12.5))
                                                .color(p.text),
                                        );
                                        if acc.account_type == AccountType::Milwhy
                                            && app.has_ai_chat_access()
                                        {
                                            crate::ui::draw_plus_badge(ui);
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        let (br, _) = ui.allocate_exact_size(
                                            Vec2::splat(13.0),
                                            egui::Sense::hover(),
                                        );
                                        let (bic, bcol, blbl) = match acc.account_type {
                                            AccountType::ElyBy => (
                                                Icon::ElyBy,
                                                egui::Color32::from_rgb(26, 179, 148),
                                                "Ely.by",
                                            ),
                                            AccountType::Microsoft => {
                                                (Icon::Microsoft, p.info, "Microsoft")
                                            }
                                            AccountType::Milwhy => {
                                                (Icon::Milwhy, p.accent, "Milwhy")
                                            }
                                            AccountType::Offline => {
                                                (Icon::Offline, p.text_muted, "Free")
                                            }
                                        };
                                        icons::draw(ui.painter(), br, bic, bcol, 1.45);
                                        ui.label(
                                            egui::RichText::new(blbl)
                                                .font(bold_font(9.5))
                                                .color(bcol),
                                        );
                                    });
                                });
                            } else {
                                ui.label(
                                    egui::RichText::new(s.no_account)
                                        .font(bold_font(12.0))
                                        .color(p.text_muted),
                                );
                            }
                        });
                    });
                let acc_resp = acc_frame.response.interact(egui::Sense::click());
                if acc_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if acc_resp.clicked() {
                    app.page = Page::Accounts;
                }

                ui.add_space(6.0);

                let sel_label = app
                    .cfg
                    .selected_version
                    .clone()
                    .unwrap_or_else(|| s.select_version.to_string());
                let sel_installed = app
                    .selected_version_summary()
                    .map(|v| v.installed)
                    .unwrap_or(false);

                egui::ComboBox::from_id_salt("dock_version_combo")
                    .selected_text(
                        egui::RichText::new(&sel_label)
                            .font(bold_font(12.5))
                            .color(if sel_installed { p.text } else { p.text_muted }),
                    )
                    .width(230.0)
                    .height(340.0)
                    .show_ui(ui, |ui| {
                        styled_input(ui, &mut app.version_picker_search, 210.0, false, p);
                        ui.separator();
                        let q = app.version_picker_search.to_lowercase();
                        let filters = &app.cfg.filters;
                        let mut count = 0usize;
                        let mut picked: Option<String> = None;

                        for v in &app.versions {
                            if !v.installed {
                                if filters.only_installed {
                                    continue;
                                }
                                let allowed = match v.kind {
                                    VersionKind::Release => filters.release,
                                    VersionKind::Snapshot => filters.snapshot,
                                    VersionKind::Modified => filters.modified,
                                    VersionKind::OldBeta => filters.old_beta,
                                    VersionKind::OldAlpha => filters.old_alpha,
                                };
                                if !allowed {
                                    continue;
                                }
                            }
                            if !q.is_empty() && !v.id.to_lowercase().contains(&q) {
                                continue;
                            }
                            let selected =
                                app.cfg.selected_version.as_deref() == Some(v.id.as_str());
                            let resp = ui.horizontal(|ui| {
                                let dot_col = if v.installed { p.success } else { p.text_dim };
                                let (r, _) =
                                    ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                                ui.painter().circle_filled(r.center(), 3.2, dot_col);
                                let (tfg, tbg) = loader_tag_colors(v.loader, p);
                                draw_badge(ui, v.loader.badge(), tfg, tbg);
                                ui.selectable_label(selected, &v.id)
                            });
                            if resp.inner.clicked() {
                                picked = Some(v.id.clone());
                            }
                            count += 1;
                            if count >= 120 {
                                break;
                            }
                        }
                        if let Some(id) = picked {
                            app.cfg.selected_version = Some(id);
                            app.save_cfg();
                            app.refresh_mods_cache();
                        }
                    });

                ui.add_space(10.0);
                let avail_mid = (ui.available_width() - 196.0).max(40.0);
                ui.allocate_ui(Vec2::new(avail_mid, 44.0), |ui| {
                    if let Some(prog) = &app.download_progress {
                        let frac = if prog.total > 0 {
                            (prog.done as f32 / prog.total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.horizontal(|ui| {
                                let fname = prog
                                    .current_file
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or(&prog.current_file);
                                ui.label(
                                    egui::RichText::new(fname)
                                        .font(bold_font(11.0))
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{}/{}  •  {}/s",
                                                prog.done,
                                                prog.total,
                                                format_bytes(prog.speed_bps)
                                            ))
                                            .size(10.5)
                                            .color(p.accent),
                                        );
                                    },
                                );
                            });
                            let (bar_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 9.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                bar_rect,
                                CornerRadius::same(99),
                                p.card_hover,
                            );
                            let fill_w = (bar_rect.width() * frac).max(10.0);
                            let fill_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new(fill_w, bar_rect.height()),
                            );
                            ui.painter()
                                .rect_filled(fill_rect, CornerRadius::same(99), p.accent);
                        });
                    } else if let Some(ver) = app.selected_version_summary() {
                        let ram_mb = app.cfg.effective_memory_mb(app.total_ram_mb);
                        let (tfg, tbg) = loader_tag_colors(ver.loader, p);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                draw_badge(ui, ver.loader.badge(), tfg, tbg);
                                ui.label(
                                    egui::RichText::new(if ver.installed {
                                        "Готова"
                                    } else {
                                        "Не скачана"
                                    })
                                    .size(11.0)
                                    .color(if ver.installed {
                                        p.success
                                    } else {
                                        p.text_muted
                                    }),
                                );
                            });
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} MB  •  {}×{}",
                                    ram_mb, app.cfg.window_width, app.cfg.window_height
                                ))
                                .size(10.5)
                                .color(p.text_dim),
                            );
                        });
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.running_child.is_some() {
                        if play_state_button(
                            ui,
                            Icon::Stop,
                            s.stop,
                            Vec2::new(172.0, 48.0),
                            p,
                            p.danger,
                            p.warning,
                            egui::Color32::from_rgb(48, 12, 16),
                            egui::Color32::from_rgb(48, 30, 10),
                            egui::Color32::WHITE,
                            true,
                        )
                        .clicked()
                        {
                            app.kill_running_game();
                        }
                    } else if app.task_busy {
                        if play_state_button(
                            ui,
                            Icon::Close,
                            "ОТМЕНА",
                            Vec2::new(172.0, 48.0),
                            p,
                            p.warning,
                            p.danger,
                            egui::Color32::from_rgb(48, 30, 10),
                            egui::Color32::from_rgb(48, 12, 16),
                            egui::Color32::from_rgb(20, 12, 4),
                            true,
                        )
                        .clicked()
                        {
                            app.cancel_flag
                                .store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    } else {
                        let (icon, label) = if sel_installed {
                            (Icon::Play, s.play)
                        } else {
                            (Icon::Download, s.install)
                        };
                        if play_state_button(
                            ui,
                            icon,
                            label,
                            Vec2::new(172.0, 48.0),
                            p,
                            p.accent,
                            p.accent_secondary,
                            p.accent_deep,
                            p.secondary_deep,
                            p.accent_text,
                            app.cfg.selected_version.is_some(),
                        )
                        .clicked()
                        {
                            app.start_install_or_launch(true);
                        }
                    }
                });
            });
        });
    crate::mascot::register_block_rect_ctx(ctx, dock_resp.response.rect);
}
