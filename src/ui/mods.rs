use crate::app::{MilwhyApp, ModsTab, Page, ToastKind};
use crate::core::modrinth::format_downloads;
use crate::core::mods::{delete_mod, toggle_mod};
use crate::core::storage::{format_bytes, open_path_in_os};
use crate::i18n::Strings;
use crate::models::version::ModLoader;
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, ease_out, icon_button,
    loader_tag_colors, mono_font, styled_input, toggle_row, toggle_switch, Palette,
};
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::fs;
use std::path::Path;

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    let inst_dir = app.active_instance_dir();
    let active_id = app.cfg.selected_version.clone().unwrap_or_default();
    let loader = app
        .profile_for(&active_id)
        .map(|o| o.loader())
        .unwrap_or_else(|| ModLoader::detect(&active_id));
    let (tfg, tbg) = loader_tag_colors(loader, p);
    let is_vanilla = loader == ModLoader::Vanilla;

    ui.horizontal(|ui| {
        if action_button(
            ui,
            None,
            "← Сборки",
            Vec2::new(88.0, 32.0),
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
        ui.add_space(4.0);
        if !active_id.is_empty() {
            let (icon_rect, icon_resp) =
                ui.allocate_exact_size(Vec2::splat(32.0), egui::Sense::click());
            crate::ui::paint_build_icon(ui.painter(), icon_rect, app, &active_id, p);
            if icon_resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let has_custom = app.build_icon_textures.contains_key(&active_id);
            let icon_tip = if has_custom {
                "ЛКМ: изменить иконку  |  ПКМ: сбросить на блок травы"
            } else {
                "Нажмите, чтобы выбрать иконку сборки"
            };
            let icon_resp = icon_resp.on_hover_text(icon_tip);
            if icon_resp.clicked() {
                app.start_pick_build_icon(active_id.clone());
            } else if icon_resp.secondary_clicked() && has_custom {
                app.clear_build_icon(&active_id);
            }
            ui.add_space(2.0);
        }
        draw_badge(ui, loader.badge(), tfg, tbg);
        ui.label(
            egui::RichText::new(if active_id.is_empty() {
                "Сборка"
            } else {
                &active_id
            })
            .font(bold_font(16.0))
            .color(p.text),
        );
        if !active_id.is_empty() {
            draw_badge(
                ui,
                &crate::models::profile::format_playtime(app.build_playtime_secs(&active_id)),
                p.text_muted,
                p.card,
            );
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if !active_id.is_empty()
                && icon_button(
                    ui,
                    Icon::Trash,
                    32.0,
                    p,
                    p.danger,
                    p.card,
                    p.danger.gamma_multiply(0.18),
                    "Удалить сборку",
                )
                .clicked()
            {
                app.confirm_delete_build = Some(active_id.clone());
            }
            if icon_button(
                ui,
                Icon::Folder,
                32.0,
                p,
                p.text_muted,
                p.card,
                p.card_hover,
                "Открыть папку в файловом менеджере",
            )
            .clicked()
            {
                open_path_in_os(&inst_dir);
            }
            if action_button(
                ui,
                Some(Icon::Play),
                "Играть",
                Vec2::new(108.0, 32.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !active_id.is_empty(),
            )
            .clicked()
            {
                app.start_install_or_launch(true);
            }
            if !active_id.is_empty() {
                let access = app.monitor_access_state();
                let (btn_lbl, bg, hov, fg, stroke, tip) = match access {
                    crate::core::perf_monitor::MonitorAccess::Owner
                    | crate::core::perf_monitor::MonitorAccess::Plus => (
                        "Мониторинг",
                        p.card,
                        p.card_hover,
                        p.accent,
                        Some(p.accent.gamma_multiply(0.55)),
                        "Запустить сборку с мониторингом FPS/RAM/CPU и ИИ-отчётом после выхода",
                    ),
                    crate::core::perf_monitor::MonitorAccess::TrialAvailable => (
                        "Мониторинг (1 бесплатн.)",
                        p.card,
                        p.card_hover,
                        p.success,
                        Some(p.success.gamma_multiply(0.55)),
                        "Один раз бесплатно попробовать мониторинг во время игры и ИИ-отчёт",
                    ),
                    crate::core::perf_monitor::MonitorAccess::Locked => (
                        "Мониторинг",
                        p.surface,
                        p.surface,
                        p.text_dim,
                        Some(p.border),
                        "Чтобы использовать эту функцию, приобретите подписку Plus на сайте",
                    ),
                };
                let btn_w = if matches!(
                    access,
                    crate::core::perf_monitor::MonitorAccess::TrialAvailable
                ) {
                    196.0
                } else {
                    128.0
                };
                let m_resp = action_button(
                    ui,
                    Some(Icon::Bolt),
                    btn_lbl,
                    Vec2::new(btn_w, 32.0),
                    bg,
                    hov,
                    fg,
                    stroke,
                    true,
                )
                .on_hover_text(tip);
                if m_resp.clicked() {
                    if access.can_use() {
                        app.start_launch_with_monitor();
                    } else {
                        crate::core::ely::open_browser_url("https://milwhy.lol/");
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    ui.horizontal(|ui| {
        let tabs: Vec<(ModsTab, &str, Icon)> = if is_vanilla {
            vec![
                (ModsTab::Files, "Файлы", Icon::Folder),
                (ModsTab::Settings, "Параметры", Icon::Sliders),
            ]
        } else {
            vec![
                (ModsTab::Installed, "Моды", Icon::Mods),
                (ModsTab::Modrinth, "Modrinth", Icon::Download),
                (ModsTab::CurseForge, "CurseForge", Icon::Download),
                (ModsTab::Files, "Файлы", Icon::Folder),
                (ModsTab::Settings, "Параметры", Icon::Sliders),
            ]
        };
        for (tab, label, icon) in tabs {
            let active = app.mods_tab == tab;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(122.0, 34.0), egui::Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            let ht = ease_out(
                ui.ctx()
                    .animate_bool_with_time(resp.id, resp.hovered(), 0.18),
            );
            let active_t = ease_out(ui.ctx().animate_bool_with_time(
                resp.id.with("a"),
                active,
                0.22,
            ));
            let cr = CornerRadius::same(10);
            ui.painter().rect_filled(
                rect,
                cr,
                blend(blend(p.card, p.card_hover, ht), p.accent_deep, active_t),
            );
            ui.painter().rect_stroke(
                rect,
                cr,
                Stroke::new(
                    1.0 + active_t * 0.3,
                    blend(blend(p.border, p.border_bright, ht), p.accent, active_t),
                ),
                StrokeKind::Inside,
            );
            let fg = blend(blend(p.text_muted, p.text, ht), p.text, active_t);
            let ir = Rect::from_center_size(
                Pos2::new(rect.left() + 20.0, rect.center().y),
                Vec2::splat(14.0),
            );
            icons::draw(
                ui.painter(),
                ir,
                icon,
                if active { p.accent } else { fg },
                1.65,
            );
            ui.painter().text(
                Pos2::new(rect.left() + 36.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                bold_font(12.0),
                fg,
            );
            if resp.clicked() {
                if tab == ModsTab::Settings && app.edit_draft.is_none() && !active_id.is_empty() {
                    app.open_build(&active_id, ModsTab::Settings);
                } else if matches!(tab, ModsTab::Modrinth | ModsTab::CurseForge) {
                    app.open_mod_site(tab);
                } else {
                    app.mods_tab = tab;
                }
            }
        }
    });

    ui.add_space(10.0);

    match app.mods_tab {
        ModsTab::Installed if !is_vanilla => show_installed_mods(app, ui, p, s),
        ModsTab::Modrinth | ModsTab::CurseForge if !is_vanilla => show_modrinth_browser(app, ui, p),
        ModsTab::Files => show_in_launcher_files_viewer(app, ui, p, is_vanilla),
        _ => show_inline_settings(app, ui, p),
    }
}

fn show_in_launcher_files_viewer(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    is_vanilla: bool,
) {
    let inst_dir = app.active_instance_dir();

    let mut tiles: Vec<(Icon, &str, &str)> = vec![
        (Icon::Image, "Resourcepacks", "resourcepacks"),
        (Icon::Globe, "Saves", "saves"),
        (Icon::Camera, "Screenshots", "screenshots"),
        (Icon::FileText, "Logs", "logs"),
        (Icon::Alert, "Crashes", "crash-reports"),
    ];
    if !is_vanilla {
        tiles.insert(1, (Icon::Sparkles, "Shaderpacks", "shaderpacks"));
        tiles.insert(4, (Icon::Sliders, "Config", "config"));
    }

    ui.horizontal_wrapped(|ui| {
        for (icon, label, sub) in &tiles {
            let active = app.viewer_subdir == *sub;
            if folder_tile(ui, *icon, label, p, active).clicked() {
                app.viewer_subdir = (*sub).to_string();
                app.viewer_preview_name.clear();
                app.viewer_preview_text.clear();
                app.viewer_preview_tex = None;
            }
        }
    });

    ui.add_space(10.0);

    let target_dir = inst_dir.join(&app.viewer_subdir);
    let entries = scan_dir_entries(&target_dir);

    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("{} ({})", app.viewer_subdir, entries.len()))
                    .font(bold_font(14.5))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    Icon::Folder,
                    30.0,
                    p,
                    p.accent,
                    p.surface,
                    p.card_hover,
                    "Открыть в файловом менеджере",
                )
                .clicked()
                {
                    open_path_in_os(&target_dir);
                }
                if !app.viewer_preview_name.is_empty()
                    && action_button(
                        ui,
                        None,
                        "← К списку",
                        Vec2::new(88.0, 28.0),
                        p.surface,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border),
                        true,
                    )
                    .clicked()
                {
                    app.viewer_preview_name.clear();
                    app.viewer_preview_text.clear();
                    app.viewer_preview_tex = None;
                }
            });
        });

        ui.add_space(8.0);

        if !app.viewer_preview_name.is_empty() {
            if is_image_previewable(&app.viewer_preview_name) {
                let img_entries: Vec<&DirEntryInfo> = entries
                    .iter()
                    .filter(|e| !e.is_dir && is_image_previewable(&e.name))
                    .collect();
                let cur_idx = img_entries
                    .iter()
                    .position(|e| e.name == app.viewer_preview_name);
                let mut switch_to: Option<(String, std::path::PathBuf)> = None;
                let mut delete_cur: Option<(String, std::path::PathBuf)> = None;

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&app.viewer_preview_name)
                            .font(bold_font(12.5))
                            .color(p.accent),
                    );
                    if let Some(i) = cur_idx {
                        ui.label(
                            egui::RichText::new(format!("({} / {})", i + 1, img_entries.len()))
                                .size(11.0)
                                .color(p.text_dim),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(i) = cur_idx {
                            if icon_button(
                                ui,
                                Icon::Trash,
                                28.0,
                                p,
                                p.danger,
                                p.surface,
                                p.danger.gamma_multiply(0.18),
                                "Удалить скриншот",
                            )
                            .clicked()
                            {
                                delete_cur = Some((
                                    img_entries[i].name.clone(),
                                    img_entries[i].path.clone(),
                                ));
                            }
                            if i + 1 < img_entries.len()
                                && action_button(
                                    ui,
                                    None,
                                    "→",
                                    Vec2::new(38.0, 28.0),
                                    p.surface,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border_bright),
                                    true,
                                )
                                .clicked()
                            {
                                switch_to = Some((
                                    img_entries[i + 1].name.clone(),
                                    img_entries[i + 1].path.clone(),
                                ));
                            }
                            if i > 0
                                && action_button(
                                    ui,
                                    None,
                                    "←",
                                    Vec2::new(38.0, 28.0),
                                    p.surface,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border_bright),
                                    true,
                                )
                                .clicked()
                            {
                                switch_to = Some((
                                    img_entries[i - 1].name.clone(),
                                    img_entries[i - 1].path.clone(),
                                ));
                            }
                        }
                    });
                });
                ui.add_space(8.0);
                if let Some(tex) = &app.viewer_preview_tex {
                    let max_w = (ui.available_width() - 8.0).max(240.0);
                    let max_h = (ui.available_height() - 18.0).max(260.0);
                    let sz = tex.size_vec2();
                    let scale = (max_w / sz.x).min(max_h / sz.y).min(1.0);
                    ui.vertical_centered(|ui| {
                        ui.image((tex.id(), sz * scale));
                    });
                }
                if let Some((name, path)) = switch_to {
                    load_image_preview(app, ui.ctx(), &name, &path);
                }
                if let Some((name, path)) = delete_cur {
                    let _ = fs::remove_file(&path);
                    app.screenshot_thumbs.remove(&name);
                    app.viewer_preview_name.clear();
                    app.viewer_preview_tex = None;
                    app.toast(format!("Удалено: {}", name), ToastKind::Info);
                }
                return;
            }

            ui.label(
                egui::RichText::new(&app.viewer_preview_name)
                    .font(bold_font(12.5))
                    .color(p.accent),
            );
            ui.add_space(6.0);
            let term_h = (ui.available_height() - 16.0).max(220.0);
            egui::Frame::new()
                .fill(if p.is_dark {
                    egui::Color32::from_rgb(7, 8, 12)
                } else {
                    egui::Color32::from_rgb(24, 28, 36)
                })
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_height(term_h);
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(term_h)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(&app.viewer_preview_text)
                                    .font(mono_font(11.0))
                                    .color(egui::Color32::from_rgb(212, 220, 232)),
                            );
                        });
                });
            return;
        }

        if app.viewer_subdir == "screenshots" {
            let shots: Vec<DirEntryInfo> = entries
                .into_iter()
                .filter(|e| !e.is_dir && is_image_previewable(&e.name))
                .collect();
            if shots.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        egui::RichText::new("Скриншотов пока нет (F2 в игре)")
                            .size(13.0)
                            .color(p.text_dim),
                    );
                    ui.add_space(20.0);
                });
                return;
            }
            for shot in shots.iter().take(48) {
                if !app.screenshot_thumbs.contains_key(&shot.name) {
                    if let Ok(bytes) = fs::read(&shot.path) {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let thumb = img.thumbnail(320, 180).to_rgba8();
                            let (w, h) = thumb.dimensions();
                            let ci = egui::ColorImage::from_rgba_unmultiplied(
                                [w as usize, h as usize],
                                &thumb.into_raw(),
                            );
                            let tex = ui.ctx().load_texture(
                                format!("thumb_{}", shot.name),
                                ci,
                                egui::TextureOptions::LINEAR,
                            );
                            app.screenshot_thumbs.insert(shot.name.clone(), tex);
                        }
                    }
                }
            }

            let mut open_shot: Option<(String, std::path::PathBuf)> = None;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 10.0).max(260.0))
                .show(ui, |ui| {
                    let cols_n = 3;
                    for chunk in shots.chunks(cols_n) {
                        ui.columns(cols_n, |cols| {
                            for (i, shot) in chunk.iter().enumerate() {
                                let card = egui::Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(11))
                                    .inner_margin(egui::Margin::same(8))
                                    .show(&mut cols[i], |ui| {
                                        ui.set_width(ui.available_width());
                                        let img_w = ui.available_width();
                                        let img_h = (img_w * 0.5625).clamp(90.0, 155.0);
                                        if let Some(tex) = app.screenshot_thumbs.get(&shot.name) {
                                            let (ir, _) = ui.allocate_exact_size(
                                                Vec2::new(img_w, img_h),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().image(
                                                tex.id(),
                                                ir,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                egui::Color32::WHITE,
                                            );
                                        } else {
                                            let (ir, _) = ui.allocate_exact_size(
                                                Vec2::new(img_w, img_h),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                ir,
                                                CornerRadius::same(8),
                                                p.card_hover,
                                            );
                                        }
                                        ui.add_space(4.0);
                                        let short: String = shot.name.chars().take(24).collect();
                                        ui.label(
                                            egui::RichText::new(short)
                                                .font(bold_font(11.0))
                                                .color(p.text),
                                        );
                                        ui.label(
                                            egui::RichText::new(&shot.modified)
                                                .size(10.0)
                                                .color(p.text_dim),
                                        );
                                    });
                                let resp = card.response.interact(egui::Sense::click());
                                if resp.hovered() {
                                    cols[i].ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    open_shot = Some((shot.name.clone(), shot.path.clone()));
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }
                });
            if let Some((name, path)) = open_shot {
                load_image_preview(app, ui.ctx(), &name, &path);
            }
            return;
        }

        if entries.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(18.0);
                ui.label(
                    egui::RichText::new("Папка пуста")
                        .size(13.0)
                        .color(p.text_dim),
                );
                ui.add_space(18.0);
            });
            return;
        }

        let mut open_preview: Option<(String, std::path::PathBuf)> = None;
        let mut delete_path: Option<(String, std::path::PathBuf)> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height((ui.available_height() - 10.0).max(240.0))
            .show(ui, |ui| {
                for ent in &entries {
                    let can_preview =
                        is_text_previewable(&ent.name) || is_image_previewable(&ent.name);
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let (ir, _) =
                                    ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                let ic = if ent.is_dir {
                                    Icon::Folder
                                } else if is_image_previewable(&ent.name) {
                                    Icon::Image
                                } else {
                                    Icon::FileText
                                };
                                icons::draw(ui.painter(), ir, ic, p.text_muted, 1.5);
                                ui.label(
                                    egui::RichText::new(&ent.name)
                                        .font(bold_font(12.5))
                                        .color(p.text),
                                );
                                if !ent.is_dir {
                                    ui.label(
                                        egui::RichText::new(format_bytes(ent.size))
                                            .size(10.5)
                                            .color(p.text_dim),
                                    );
                                }
                                if !ent.modified.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&ent.modified)
                                            .size(10.5)
                                            .color(p.text_dim),
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            Icon::Trash,
                                            26.0,
                                            p,
                                            p.danger,
                                            p.card,
                                            p.danger.gamma_multiply(0.18),
                                            "Удалить",
                                        )
                                        .clicked()
                                        {
                                            delete_path =
                                                Some((ent.name.clone(), ent.path.clone()));
                                        }
                                        if can_preview
                                            && action_button(
                                                ui,
                                                Some(Icon::FileText),
                                                "Открыть",
                                                Vec2::new(82.0, 26.0),
                                                p.accent_soft,
                                                p.accent.gamma_multiply(0.28),
                                                p.accent,
                                                None,
                                                true,
                                            )
                                            .clicked()
                                        {
                                            open_preview =
                                                Some((ent.name.clone(), ent.path.clone()));
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some((name, path)) = open_preview {
            app.viewer_preview_name = name.clone();
            app.viewer_preview_tex = None;
            app.viewer_preview_text.clear();
            if is_image_previewable(&name) {
                if let Ok(bytes) = fs::read(&path) {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let (w, h) = rgba.dimensions();
                        let ci = egui::ColorImage::from_rgba_unmultiplied(
                            [w as usize, h as usize],
                            &rgba.into_raw(),
                        );
                        app.viewer_preview_tex = Some(ui.ctx().load_texture(
                            format!("preview_{}", name),
                            ci,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            } else {
                let text =
                    fs::read_to_string(&path).unwrap_or_else(|e| format!("Ошибка чтения: {}", e));
                app.viewer_preview_text = if text.len() > 48_000 {
                    let start = text.len() - 48_000;
                    let safe = text.ceil_char_boundary(start);
                    format!("... (показан конец файла)\n{}", &text[safe..])
                } else {
                    text
                };
            }
        }
        if let Some((name, path)) = delete_path {
            let res = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            match res {
                Ok(()) => app.toast(format!("Удалено: {}", name), ToastKind::Info),
                Err(e) => app.toast(format!("Ошибка: {}", e), ToastKind::Error),
            }
        }
    });
}

fn load_image_preview(app: &mut MilwhyApp, ctx: &egui::Context, name: &str, path: &Path) {
    app.viewer_preview_name = name.to_string();
    app.viewer_preview_tex = None;
    app.viewer_preview_text.clear();
    if let Ok(bytes) = fs::read(path) {
        if let Ok(img) = image::load_from_memory(&bytes) {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [w as usize, h as usize],
                &rgba.into_raw(),
            );
            app.viewer_preview_tex = Some(ctx.load_texture(
                format!("preview_{}", name),
                ci,
                egui::TextureOptions::LINEAR,
            ));
        }
    }
}

struct DirEntryInfo {
    name: String,
    path: std::path::PathBuf,
    is_dir: bool,
    size: u64,
    modified: String,
}

fn scan_dir_entries(dir: &Path) -> Vec<DirEntryInfo> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let meta = fs::metadata(&path).ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .and_then(|m| m.modified().ok())
            .map(|t| {
                let dt: chrono::DateTime<chrono::Local> = t.into();
                dt.format("%d.%m %H:%M").to_string()
            })
            .unwrap_or_default();
        out.push(DirEntryInfo {
            name,
            path,
            is_dir,
            size,
            modified,
        });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| b.name.cmp(&a.name)));
    out
}

fn is_text_previewable(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".log")
        || l.ends_with(".txt")
        || l.ends_with(".json")
        || l.ends_with(".toml")
        || l.ends_with(".cfg")
        || l.ends_with(".properties")
        || l.ends_with(".yml")
        || l.ends_with(".yaml")
}

fn is_image_previewable(name: &str) -> bool {
    let l = name.to_lowercase();
    l.ends_with(".png") || l.ends_with(".jpg") || l.ends_with(".jpeg")
}

fn show_inline_settings(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    let Some(ref draft_ref) = app.edit_draft else {
        ui.label(egui::RichText::new("Выберите сборку").color(p.text_muted));
        return;
    };
    let build_id = draft_ref.id.clone();
    let current_mc = draft_ref.infer_mc_version();
    let build_loader = draft_ref.loader();
    let is_vanilla = build_loader == ModLoader::Vanilla;

    let mut mc_choices: Vec<String> = app
        .manifest
        .as_ref()
        .map(|m| {
            m.versions
                .iter()
                .filter(|v| v.kind == "release")
                .map(|v| v.id.clone())
                .collect()
        })
        .unwrap_or_default();
    if !current_mc.is_empty() && !mc_choices.contains(&current_mc) {
        mc_choices.insert(0, current_mc.clone());
    }
    if app.edit_mc_version.trim().is_empty() {
        app.edit_mc_version = current_mc.clone();
    }

    let mut do_save = false;
    let mut do_migrate: Option<(String, String, bool)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let w = ui.available_width();

                ui.label(
                    egui::RichText::new("Версия Minecraft")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("inline_edit_mc_version")
                        .width(180.0)
                        .selected_text(&app.edit_mc_version)
                        .show_ui(ui, |ui| {
                            for rv in &mc_choices {
                                ui.selectable_value(&mut app.edit_mc_version, rv.clone(), rv);
                            }
                        });
                    draw_badge(
                        ui,
                        build_loader.badge(),
                        loader_tag_colors(build_loader, p).0,
                        loader_tag_colors(build_loader, p).1,
                    );
                });

                let target_mc = app.edit_mc_version.trim().to_string();
                let version_changed = !target_mc.is_empty() && target_mc != current_mc;
                if version_changed {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.2_f32, p.accent.gamma_multiply(0.55)))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(format!(
                                    "Смена версии сборки: {} -> {}",
                                    current_mc, target_mc
                                ))
                                .font(bold_font(12.5))
                                .color(p.text),
                            );
                            if !is_vanilla {
                                ui.label(
                                    egui::RichText::new(
                                        "Моды с Modrinth и CurseForge будут автоматически обновлены под новую версию. Если мода нет на выбранной версии, в конце покажется отчёт.",
                                    )
                                    .size(11.0)
                                    .color(p.text_muted),
                                );
                            }
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if !is_vanilla {
                                    if action_button(
                                        ui,
                                        Some(Icon::Refresh),
                                        &format!("Обновить все моды под {}", target_mc),
                                        Vec2::new(260.0, 34.0),
                                        p.accent,
                                        blend(p.accent, egui::Color32::WHITE, 0.14),
                                        p.accent_text,
                                        None,
                                        !app.migrate_busy && !app.mods_tool_busy,
                                    )
                                    .clicked()
                                    {
                                        do_migrate = Some((build_id.clone(), target_mc.clone(), true));
                                    }
                                }
                                if action_button(
                                    ui,
                                    Some(Icon::Check),
                                    "Сменить только версию",
                                    Vec2::new(190.0, 34.0),
                                    p.card,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border_bright),
                                    !app.migrate_busy && !app.mods_tool_busy,
                                )
                                .clicked()
                                {
                                    do_migrate = Some((build_id.clone(), target_mc.clone(), false));
                                }
                                if app.migrate_busy {
                                    ui.spinner();
                                    ui.label(
                                        egui::RichText::new(&app.task_label)
                                            .size(11.0)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                        });
                }

                ui.add_space(12.0);
                ui.label(egui::RichText::new("Заметка").size(11.0).color(p.text_dim));
                if let Some(ref mut draft) = app.edit_draft {
                    styled_input(ui, &mut draft.notes, w, false, p);
                }
                ui.add_space(10.0);

                toggle_row(ui, &mut app.edit_use_mem, "Своё ОЗУ (-Xmx)", p);
                if app.edit_use_mem {
                    let max_ram = app.total_ram_mb.max(2048);
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        draw_badge(
                            ui,
                            &format!("{} MB", app.edit_mem_mb),
                            p.accent,
                            p.accent_soft,
                        );
                    });
                    crate::theme::styled_slider_u32(
                        ui,
                        &mut app.edit_mem_mb,
                        512..=max_ram,
                        256,
                        (w - 16.0).clamp(220.0, 520.0),
                        p,
                    );
                }
                ui.add_space(8.0);

                toggle_row(ui, &mut app.edit_use_res, "Свой размер окна", p);
                if app.edit_use_res {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut app.edit_width)
                                .range(640..=3840)
                                .suffix(" px"),
                        );
                        ui.label("×");
                        ui.add(
                            egui::DragValue::new(&mut app.edit_height)
                                .range(480..=2160)
                                .suffix(" px"),
                        );
                    });
                }
                ui.add_space(8.0);

                ui.label(egui::RichText::new("Java").size(11.0).color(p.text_dim));
                styled_input(ui, &mut app.edit_java_path, w, false, p);
                ui.add_space(8.0);

                ui.label(
                    egui::RichText::new("JVM аргументы")
                        .size(11.0)
                        .color(p.text_dim),
                );
                styled_input(ui, &mut app.edit_jvm_args, w, false, p);
                ui.add_space(8.0);

                ui.label(
                    egui::RichText::new("Папка сборки")
                        .size(11.0)
                        .color(p.text_dim),
                );
                styled_input(ui, &mut app.edit_game_dir, w, false, p);
                ui.add_space(14.0);

                if action_button(
                    ui,
                    Some(Icon::Check),
                    "Сохранить",
                    Vec2::new(136.0, 34.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    true,
                )
                .clicked()
                {
                    do_save = true;
                }
            });
        });

    if let Some((bid, target_mc, with_mods)) = do_migrate {
        app.start_migrate_build_version(bid, target_mc, with_mods);
    }
    if do_save {
        let active_id = app.cfg.selected_version.clone().unwrap_or_default();
        app.save_edit_profile();
        if !active_id.is_empty() {
            app.open_build(&active_id, ModsTab::Settings);
        }
    }
}

fn show_modrinth_browser(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    let inst_dir = app.active_instance_dir();
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let te = styled_input(ui, &mut app.mr_query, 270.0, false, p);
            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if action_button(
                ui,
                Some(Icon::Refresh),
                "Найти",
                Vec2::new(92.0, 32.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !app.mr_busy,
            )
            .clicked()
                || enter
            {
                app.run_modrinth_search();
            }

            if app.mr_busy {
                ui.spinner();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle_row(ui, &mut app.mr_filter_by_profile, "Под сборку", p);
                ui.separator();
                for (slug, lbl) in [
                    ("shader", "Шейдеры"),
                    ("resourcepack", "Ресурспаки"),
                    ("mod", "Моды"),
                ] {
                    if crate::theme::segmented_pill(ui, lbl, app.mr_project_type == slug, p)
                        .clicked()
                    {
                        app.mr_project_type = slug.to_string();
                        app.run_modrinth_search();
                    }
                }
            });
        });
    });

    ui.add_space(10.0);

    if let Some(err) = &app.mr_error {
        ui.label(egui::RichText::new(err).color(p.danger).size(12.0));
    }

    let installing_id = app.mr_installing_id.clone();
    let results = app.mr_results.clone();
    let mut to_install = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if results.is_empty() && !app.mr_busy {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Ничего не найдено").color(p.text_muted));
                        ui.add_space(10.0);
                    });
                });
                return;
            }

            for proj in &results {
                let already = crate::core::mods::installed_project_exists(
                    &inst_dir,
                    &app.installed_projects,
                    &app.mods_list,
                    &proj.project_id,
                    &proj.slug,
                    &proj.title,
                );
                let is_busy = installing_id.as_deref() == Some(proj.project_id.as_str());

                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::hover());
                            if let Some(tex) = app.mr_icons.get(&proj.project_id) {
                                ui.painter().image(
                                    tex.id(),
                                    ir,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    egui::Color32::WHITE,
                                );
                            } else {
                                ui.painter()
                                    .rect_filled(ir, CornerRadius::same(9), p.card_hover);
                                icons::draw(
                                    ui.painter(),
                                    ir.shrink(11.0),
                                    Icon::Mods,
                                    p.text_dim,
                                    1.6,
                                );
                            }

                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&proj.title)
                                            .font(bold_font(13.5))
                                            .color(p.text),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("by {}", proj.author))
                                            .size(10.5)
                                            .color(p.text_dim),
                                    );
                                    draw_badge(
                                        ui,
                                        &format_downloads(proj.downloads),
                                        p.info,
                                        p.info.gamma_multiply(0.14),
                                    );
                                    if already {
                                        draw_badge(
                                            ui,
                                            "OK",
                                            p.success,
                                            p.success.gamma_multiply(0.15),
                                        );
                                    }
                                });
                                let desc: String = proj.description.chars().take(105).collect();
                                ui.label(egui::RichText::new(desc).size(11.0).color(p.text_muted));
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if action_button(
                                        ui,
                                        Some(if is_busy {
                                            Icon::Refresh
                                        } else {
                                            Icon::Download
                                        }),
                                        if is_busy {
                                            "..."
                                        } else if already {
                                            "Обновить"
                                        } else {
                                            "Установить"
                                        },
                                        Vec2::new(108.0, 30.0),
                                        if already { p.surface } else { p.accent },
                                        if already {
                                            p.card_hover
                                        } else {
                                            blend(p.accent, egui::Color32::WHITE, 0.14)
                                        },
                                        if already { p.text } else { p.accent_text },
                                        if already { Some(p.border_bright) } else { None },
                                        installing_id.is_none(),
                                    )
                                    .clicked()
                                    {
                                        to_install = Some(proj.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(5.0);
            }
        });

    if let Some(proj) = to_install {
        app.install_modrinth_project(&proj);
    }
}

fn show_installed_mods(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            crate::ui::extras::mods_health_card(app, ui, p);
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Моды ({})", app.mods_list.len()))
                            .font(bold_font(14.5))
                            .color(p.text),
                    );
                    styled_input(ui, &mut app.mod_search, 210.0, false, p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            Icon::Folder,
                            30.0,
                            p,
                            p.text_muted,
                            p.surface,
                            p.card_hover,
                            "Открыть папку mods",
                        )
                        .clicked()
                        {
                            open_path_in_os(&app.active_instance_dir().join("mods"));
                        }
                        if icon_button(
                            ui,
                            Icon::Refresh,
                            30.0,
                            p,
                            p.text_muted,
                            p.surface,
                            p.card_hover,
                            s.refresh,
                        )
                        .clicked()
                        {
                            app.refresh_mods_cache();
                        }
                        if action_button(
                            ui,
                            Some(Icon::Plus),
                            "Modrinth",
                            Vec2::new(104.0, 30.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            true,
                        )
                        .clicked()
                        {
                            app.open_mod_site(ModsTab::Modrinth);
                        }
                    });
                });
                ui.add_space(8.0);

                if app.mods_list.is_empty() {
                    ui.label(
                        egui::RichText::new("Нет модов")
                            .size(12.0)
                            .color(p.text_dim),
                    );
                } else {
                    let q = app.mod_search.to_lowercase();
                    let mut to_toggle: Option<usize> = None;
                    let mut to_delete: Option<usize> = None;

                    for (idx, m) in app.mods_list.iter().enumerate() {
                        if !q.is_empty() && !m.display_name.to_lowercase().contains(&q) {
                            continue;
                        }
                        egui::Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if m.enabled {
                                    p.border
                                } else {
                                    p.border.gamma_multiply(0.5)
                                },
                            ))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    if toggle_switch(ui, m.enabled, p).clicked() {
                                        to_toggle = Some(idx);
                                    }
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(&m.display_name)
                                            .font(bold_font(12.5))
                                            .color(if m.enabled { p.text } else { p.text_dim }),
                                    );
                                    ui.label(
                                        egui::RichText::new(format_bytes(m.size_bytes))
                                            .size(10.5)
                                            .color(p.text_dim),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Trash,
                                                26.0,
                                                p,
                                                p.danger,
                                                p.card,
                                                p.danger.gamma_multiply(0.18),
                                                "Удалить",
                                            )
                                            .clicked()
                                            {
                                                to_delete = Some(idx);
                                            }
                                        },
                                    );
                                });
                            });
                        ui.add_space(3.0);
                    }

                    if let Some(i) = to_toggle {
                        match toggle_mod(&app.mods_list[i]) {
                            Ok(()) => app.refresh_mods_cache(),
                            Err(e) => app.toast(e, ToastKind::Error),
                        }
                    }
                    if let Some(i) = to_delete {
                        match delete_mod(&app.mods_list[i]) {
                            Ok(()) => {
                                app.toast("Мод удалён", ToastKind::Info);
                                app.refresh_mods_cache();
                            }
                            Err(e) => app.toast(e, ToastKind::Error),
                        }
                    }
                }
            });
        });
}

fn folder_tile(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    p: &Palette,
    active: bool,
) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        bold_font(11.5),
        if active { p.accent } else { p.text },
    );
    let w = (galley.size().x + 42.0).max(114.0);
    let h = 36.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if ui.is_rect_visible(rect) {
        let ht = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id, resp.hovered(), 0.18),
        );
        let at = ease_out(
            ui.ctx()
                .animate_bool_with_time(resp.id.with("a"), active, 0.20),
        );
        let draw_rect = if resp.is_pointer_button_down_on() {
            rect.shrink(1.2)
        } else {
            rect
        };
        let bg = blend(blend(p.surface, p.card_hover, ht), p.accent_deep, at);
        let border = blend(blend(p.border, p.border_bright, ht), p.accent, at);
        ui.painter()
            .rect_filled(draw_rect, CornerRadius::same(10), bg);
        ui.painter().rect_stroke(
            draw_rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32 + at * 0.3, border),
            StrokeKind::Inside,
        );
        let ir = Rect::from_center_size(
            Pos2::new(draw_rect.left() + 18.0, draw_rect.center().y),
            Vec2::splat(14.5),
        );
        icons::draw(
            ui.painter(),
            ir,
            icon,
            blend(blend(p.text_muted, p.text, ht), p.accent, at),
            1.6,
        );
        ui.painter().galley(
            Pos2::new(
                draw_rect.left() + 32.0,
                draw_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            if active { p.text } else { p.text_muted },
        );
    }
    resp
}
