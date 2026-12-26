use crate::app::{MilwhyApp, ModsTab, Page};
use crate::core::storage::open_path_in_os;
use crate::i18n::Strings;
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, draw_hero_banner, icon_button,
    loader_tag_colors, Palette,
};
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Pos2, Rect, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let time = ui.input(|i| i.time);

            let banner_w = ui.available_width();
            let banner_h = 158.0;
            let (banner_rect, _) =
                ui.allocate_exact_size(Vec2::new(banner_w, banner_h), egui::Sense::hover());
            draw_hero_banner(ui.painter(), banner_rect, p, time, app.cfg.animated_banner);

            if let Some(creep) = &app.creeper_tex {
                let float_y = if app.cfg.animated_banner {
                    (time * 1.1).sin() as f32 * 4.0
                } else {
                    0.0
                };
                let creep_sz = 128.0;
                let creep_rect = Rect::from_min_size(
                    Pos2::new(
                        banner_rect.right() - creep_sz - 28.0,
                        banner_rect.bottom() - creep_sz + 8.0 + float_y,
                    ),
                    Vec2::splat(creep_sz),
                );
                let clip = ui.painter().with_clip_rect(banner_rect);
                clip.image(
                    creep.id(),
                    creep_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    egui::Color32::from_white_alpha(230),
                );
            }

            let inner = banner_rect.shrink2(Vec2::new(26.0, 22.0));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                let sel_ver = app.selected_version_summary().cloned();
                if let Some(ver) = &sel_ver {
                    let (tfg, tbg) = loader_tag_colors(ver.loader, p);
                    ui.horizontal(|ui| {
                        draw_badge(ui, ver.loader.badge(), tfg, tbg);
                        let dot_col = if ver.installed { p.success } else { p.text_dim };
                        let (dr, _) =
                            ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                        ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                        ui.label(
                            egui::RichText::new(if ver.installed {
                                "Активная сборка"
                            } else {
                                "Не скачана"
                            })
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    });
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(&ver.id)
                            .font(bold_font(30.0))
                            .color(p.text),
                    );
                } else {
                    ui.label(
                        egui::RichText::new(s.select_version)
                            .font(bold_font(26.0))
                            .color(p.text),
                    );
                }

                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if let Some(ver) = &sel_ver {
                        if ver.installed {
                            let is_vanilla = ver.loader == crate::models::version::ModLoader::Vanilla;
                            if action_button(
                                ui,
                                Some(if is_vanilla { Icon::Sliders } else { Icon::Mods }),
                                "Открыть сборку",
                                Vec2::new(140.0, 34.0),
                                p.accent,
                                blend(p.accent, egui::Color32::WHITE, 0.14),
                                p.accent_text,
                                None,
                                true,
                            )
                            .clicked()
                            {
                                app.open_build(
                                    &ver.id,
                                    if is_vanilla {
                                        ModsTab::Settings
                                    } else {
                                        ModsTab::Installed
                                    },
                                );
                            }
                            if !is_vanilla
                                && action_button(
                                    ui,
                                    Some(Icon::Plus),
                                    "Modrinth",
                                    Vec2::new(108.0, 34.0),
                                    p.card,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border_bright),
                                    true,
                                )
                                .clicked()
                            {
                                app.open_modrinth_for_profile(&ver.id);
                            }
                            if action_button(
                                ui,
                                Some(Icon::Folder),
                                "Папка",
                                Vec2::new(98.0, 34.0),
                                p.card,
                                p.card_hover,
                                p.text,
                                Some(p.border_bright),
                                true,
                            )
                            .clicked()
                            {
                                open_path_in_os(&app.active_instance_dir());
                            }
                        } else if action_button(
                            ui,
                            Some(Icon::Download),
                            "Установить",
                            Vec2::new(132.0, 34.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            true,
                        )
                        .clicked()
                        {
                            app.start_install_or_launch(false);
                        }
                    } else if action_button(
                        ui,
                        Some(Icon::Download),
                        "Установить версию",
                        Vec2::new(164.0, 34.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        app.page = Page::Versions;
                    }
                });
            });

            ui.add_space(16.0);

            let installed_cnt = app.versions.iter().filter(|v| v.installed).count();
            let active_mods = app.mods_list.iter().filter(|m| m.enabled).count();
            let ram_mb = app.cfg.effective_memory_mb(app.total_ram_mb);
            let total_pt = crate::models::profile::format_playtime(app.total_playtime_secs());

            ui.columns(4, |cols| {
                stat_card(&mut cols[0], p, Icon::Play, "Всего в игре", &total_pt, p.accent);
                stat_card(&mut cols[1], p, Icon::Mods, "Сборок", &format!("{}", installed_cnt), p.info);
                stat_card(&mut cols[2], p, Icon::Memory, "ОЗУ игры", &format!("{} MB", ram_mb), p.warning);
                stat_card(&mut cols[3], p, Icon::Sparkles, "Модов", &format!("{}", active_mods), p.success);
            });

            ui.add_space(18.0);

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Мои сборки")
                        .font(bold_font(15.5))
                        .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        Some(Icon::Plus),
                        "Новая",
                        Vec2::new(86.0, 28.0),
                        p.accent_soft,
                        p.accent.gamma_multiply(0.28),
                        p.accent,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        app.open_create_profile_modal();
                    }
                    if action_button(
                        ui,
                        None,
                        "Все сборки",
                        Vec2::new(92.0, 28.0),
                        p.card,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border),
                        true,
                    )
                    .clicked()
                    {
                        app.page = Page::Builds;
                    }
                });
            });
            ui.add_space(8.0);

            let installed: Vec<_> = app
                .versions
                .iter()
                .filter(|v| v.installed)
                .take(8)
                .cloned()
                .collect();

            if installed.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(14.0);
                        ui.label(
                            egui::RichText::new("Пока нет ни одной сборки")
                                .font(bold_font(14.0))
                                .color(p.text_muted),
                        );
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if action_button(
                                ui,
                                Some(Icon::Plus),
                                "Создать сборку",
                                Vec2::new(146.0, 34.0),
                                p.accent,
                                blend(p.accent, egui::Color32::WHITE, 0.14),
                                p.accent_text,
                                None,
                                true,
                            )
                            .clicked()
                            {
                                app.open_create_profile_modal();
                            }
                            if action_button(
                                ui,
                                Some(Icon::Download),
                                "Скачать версию",
                                Vec2::new(146.0, 34.0),
                                p.card,
                                p.card_hover,
                                p.text,
                                Some(p.border_bright),
                                true,
                            )
                            .clicked()
                            {
                                app.page = Page::Versions;
                            }
                        });
                        ui.add_space(14.0);
                    });
                });
            } else {
                let mut open_id: Option<String> = None;
                let mut play_id: Option<String> = None;
                let cols_n = 2;
                for chunk in installed.chunks(cols_n) {
                    ui.columns(cols_n, |cols| {
                        for (i, ver) in chunk.iter().enumerate() {
                            let is_selected =
                                app.cfg.selected_version.as_deref() == Some(ver.id.as_str());
                            let (tfg, tbg) = loader_tag_colors(ver.loader, p);
                            let frame = egui::Frame::new()
                                .fill(if is_selected { p.card_hover } else { p.card })
                                .stroke(Stroke::new(
                                    if is_selected { 1.4_f32 } else { 1.0_f32 },
                                    if is_selected { p.accent } else { p.border },
                                ))
                                .corner_radius(CornerRadius::same(13))
                                .inner_margin(egui::Margin::symmetric(16, 13));
                            let card_out = frame.show(&mut cols[i], |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    crate::ui::draw_build_icon(ui, app, &ver.id, 44.0, p);
                                    ui.add_space(4.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        ui.horizontal(|ui| {
                                            draw_badge(ui, ver.loader.badge(), tfg, tbg);
                                            if is_selected {
                                                draw_badge(
                                                    ui,
                                                    "АКТИВНА",
                                                    p.success,
                                                    p.success.gamma_multiply(0.14),
                                                );
                                            }
                                        });
                                        ui.label(
                                            egui::RichText::new(&ver.id)
                                                .font(bold_font(15.5))
                                                .color(p.text),
                                        );
                                        let pt = crate::models::profile::format_playtime(
                                            app.build_playtime_secs(&ver.id),
                                        );
                                        let sub = match ver.release_time.get(..10) {
                                            Some(date) => format!("{}  •  {}", date, pt),
                                            None => pt,
                                        };
                                        ui.label(
                                            egui::RichText::new(sub)
                                                .size(11.0)
                                                .color(p.text_dim),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Play,
                                                38.0,
                                                p,
                                                p.accent_text,
                                                p.accent,
                                                blend(p.accent, egui::Color32::WHITE, 0.22),
                                                "Запустить",
                                            )
                                            .clicked()
                                            {
                                                play_id = Some(ver.id.clone());
                                            }
                                        },
                                    );
                                });
                            });
                            let c_resp = card_out.response.interact(egui::Sense::click());
                            if c_resp.hovered() {
                                cols[i].ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if c_resp.clicked() && play_id.is_none() {
                                open_id = Some(ver.id.clone());
                            }
                        }
                    });
                    ui.add_space(6.0);
                }
                if let Some(id) = open_id {
                    app.open_build(&id, ModsTab::Installed);
                }
                if let Some(id) = play_id {
                    app.cfg.selected_version = Some(id);
                    app.save_cfg();
                    app.refresh_mods_cache();
                    app.start_install_or_launch(true);
                }
            }
        });
}

fn stat_card(
    ui: &mut egui::Ui,
    p: &Palette,
    icon: Icon,
    label: &str,
    value: &str,
    accent: egui::Color32,
) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (ir, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(ir, CornerRadius::same(9), accent.gamma_multiply(0.14));
            icons::draw(ui.painter(), ir.shrink(7.0), icon, accent, 1.65);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = -1.0;
                ui.label(egui::RichText::new(value).font(bold_font(17.0)).color(p.text));
                ui.label(egui::RichText::new(label).size(11.0).color(p.text_dim));
            });
        });
    });
}
