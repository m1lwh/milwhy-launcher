use crate::app::{MilwhyApp, ModsTab, Page, ToastKind, VersionTab};
use crate::core::loaders::LoaderCatalogEntry;
use crate::core::storage::open_path_in_os;
use crate::i18n::Strings;
use crate::models::version::{ModLoader, VersionKind};
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, ease_out, icon_button,
    loader_tag_colors, styled_input, Palette,
};
use crate::ui::icons::Icon;
use egui::{CornerRadius, CursorIcon, Stroke, StrokeKind, Vec2};

pub fn show_builds_page(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    if app.milwhy_access_token.is_some() && !app.incoming_builds_busy {
        let due = app
            .incoming_builds_last_refresh
            .map(|t| t.elapsed().as_secs() >= 15)
            .unwrap_or(true);
        if due {
            app.refresh_incoming_builds();
        }
    }
    ui.horizontal(|ui| {
        styled_input(ui, &mut app.version_search, 280.0, false, p);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if action_button(
                ui,
                Some(Icon::Plus),
                "Новая сборка",
                Vec2::new(138.0, 34.0),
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
                "Установить версию",
                Vec2::new(152.0, 34.0),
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
            if icon_button(
                ui,
                Icon::Refresh,
                34.0,
                p,
                p.text_muted,
                p.card,
                p.card_hover,
                s.refresh,
            )
            .clicked()
            {
                app.refresh_local_versions();
            }
        });
    });

    ui.add_space(12.0);
    crate::ui::extras::builds_toolbar(app, ui, p);
    crate::ui::extras::incoming_builds_panel(app, ui, p);

    let q = app.version_search.to_lowercase();
    let installed: Vec<_> = app
        .versions
        .iter()
        .filter(|v| v.installed && (q.is_empty() || v.id.to_lowercase().contains(&q)))
        .cloned()
        .collect();

    if installed.is_empty() {
        draw_card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(22.0);
                ui.label(
                    egui::RichText::new("Нет установленных сборок")
                        .font(bold_font(15.0))
                        .color(p.text_muted),
                );
                ui.add_space(12.0);
                if action_button(
                    ui,
                    Some(Icon::Plus),
                    "Создать сборку",
                    Vec2::new(154.0, 34.0),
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
                ui.add_space(22.0);
            });
        });
        return;
    }

    let mut open_id: Option<(String, ModsTab)> = None;
    let mut play_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    let mut pick_icon_id: Option<String> = None;
    let mut reset_icon_id: Option<String> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for v in &installed {
                let is_sel = app.cfg.selected_version.as_deref() == Some(v.id.as_str());
                let ov = app.profile_for(&v.id);
                let loader = ov.map(|o| o.loader()).unwrap_or(v.loader);
                let (tfg, tbg) = loader_tag_colors(loader, p);

                let frame = egui::Frame::new()
                    .fill(if is_sel { p.card_hover } else { p.card })
                    .stroke(Stroke::new(
                        if is_sel { 1.4_f32 } else { 1.0_f32 },
                        if is_sel { p.accent } else { p.border },
                    ))
                    .corner_radius(CornerRadius::same(13))
                    .inner_margin(egui::Margin::symmetric(16, 13));

                let out = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (icon_rect, icon_resp) =
                            ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::click());
                        crate::ui::paint_build_icon(ui.painter(), icon_rect, app, &v.id, p);
                        if icon_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        let has_custom = app.build_icon_textures.contains_key(&v.id);
                        let icon_tip = if has_custom {
                            "ЛКМ: изменить иконку  |  ПКМ: сбросить на блок травы"
                        } else {
                            "Нажмите, чтобы выбрать иконку сборки"
                        };
                        let icon_resp = icon_resp.on_hover_text(icon_tip);
                        if icon_resp.clicked() {
                            pick_icon_id = Some(v.id.clone());
                        } else if icon_resp.secondary_clicked() && has_custom {
                            reset_icon_id = Some(v.id.clone());
                        }
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 4.0;
                            ui.horizontal(|ui| {
                                draw_badge(ui, loader.badge(), tfg, tbg);
                                ui.label(
                                    egui::RichText::new(&v.id)
                                        .font(bold_font(15.5))
                                        .color(p.text),
                                );
                                if is_sel {
                                    draw_badge(
                                        ui,
                                        "АКТИВНА",
                                        p.success,
                                        p.success.gamma_multiply(0.15),
                                    );
                                }
                            });
                            let mut meta = Vec::new();
                            if let Some(d) = v.release_time.get(..10) {
                                meta.push(d.to_string());
                            }
                            meta.push(crate::models::profile::format_playtime(
                                app.build_playtime_secs(&v.id),
                            ));
                            if let Some(o) = ov {
                                if let Some(m) = o.custom_memory_mb {
                                    meta.push(format!("{} MB", m));
                                }
                                if !o.notes.trim().is_empty() {
                                    meta.push(o.notes.trim().to_string());
                                }
                            }
                            if !meta.is_empty() {
                                ui.label(
                                    egui::RichText::new(meta.join("  •  "))
                                        .size(11.0)
                                        .color(p.text_dim),
                                );
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Play,
                                36.0,
                                p,
                                p.accent_text,
                                p.accent,
                                blend(p.accent, egui::Color32::WHITE, 0.22),
                                "Запустить",
                            )
                            .clicked()
                            {
                                play_id = Some(v.id.clone());
                            }
                            if icon_button(
                                ui,
                                Icon::Trash,
                                32.0,
                                p,
                                p.danger,
                                p.surface,
                                p.danger.gamma_multiply(0.18),
                                "Удалить",
                            )
                            .clicked()
                            {
                                delete_id = Some(v.id.clone());
                            }
                            if icon_button(
                                ui,
                                Icon::Folder,
                                32.0,
                                p,
                                p.text_muted,
                                p.surface,
                                p.card_hover,
                                "Открыть папку",
                            )
                            .clicked()
                            {
                                let dir = ov
                                    .and_then(|o| o.custom_game_dir.as_deref())
                                    .filter(|x| !x.trim().is_empty())
                                    .map(std::path::PathBuf::from)
                                    .unwrap_or_else(|| app.cfg.instance_dir(&v.id));
                                open_path_in_os(&dir);
                            }
                            if icon_button(
                                ui,
                                Icon::Settings,
                                32.0,
                                p,
                                p.text_muted,
                                p.surface,
                                p.card_hover,
                                "Параметры сборки",
                            )
                            .clicked()
                            {
                                open_id = Some((v.id.clone(), ModsTab::Settings));
                            }
                            if loader != ModLoader::Vanilla
                                && action_button(
                                    ui,
                                    Some(Icon::Mods),
                                    "Моды",
                                    Vec2::new(84.0, 32.0),
                                    p.accent_soft,
                                    p.accent.gamma_multiply(0.28),
                                    p.accent,
                                    None,
                                    true,
                                )
                                .clicked()
                            {
                                open_id = Some((v.id.clone(), ModsTab::Installed));
                            }
                        });
                    });
                });
                let c_resp = out.response.interact(egui::Sense::click());
                if c_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if c_resp.clicked()
                    && play_id.is_none()
                    && delete_id.is_none()
                    && open_id.is_none()
                    && pick_icon_id.is_none()
                    && reset_icon_id.is_none()
                {
                    open_id = Some((v.id.clone(), ModsTab::Installed));
                }

                ui.add_space(7.0);
            }
        });

    if let Some(id) = pick_icon_id {
        app.start_pick_build_icon(id);
    }
    if let Some(id) = reset_icon_id {
        app.clear_build_icon(&id);
    }
    if let Some((id, tab)) = open_id {
        app.open_build(&id, tab);
    }
    if let Some(id) = play_id {
        app.cfg.selected_version = Some(id);
        app.save_cfg();
        app.refresh_mods_cache();
        app.start_install_or_launch(true);
    }
    if let Some(id) = delete_id {
        app.confirm_delete_build = Some(id);
    }
}

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    ui.horizontal_wrapped(|ui| {
        let tabs = [
            (VersionTab::Vanilla, "Vanilla"),
            (VersionTab::Fabric, "Fabric"),
            (VersionTab::Forge, "Forge"),
            (VersionTab::NeoForge, "NeoForge"),
            (VersionTab::Quilt, "Quilt"),
            (VersionTab::OptiFine, "OptiFine"),
        ];
        for (tab, label) in tabs {
            let active = app.version_tab == tab;
            let galley = ui.painter().layout_no_wrap(
                label.to_owned(),
                bold_font(12.5),
                if active { p.accent } else { p.text_muted },
            );
            let (rect, resp) = ui.allocate_exact_size(
                Vec2::new(galley.size().x + 28.0, 34.0),
                egui::Sense::click(),
            );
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
                    1.0 + active_t * 0.35,
                    blend(blend(p.border, p.border_bright, ht), p.accent, active_t),
                ),
                StrokeKind::Inside,
            );
            let fg = blend(blend(p.text_muted, p.text, ht), p.text, active_t);
            ui.painter().galley(
                egui::Pos2::new(
                    rect.center().x - galley.size().x * 0.5,
                    rect.center().y - galley.size().y * 0.5,
                ),
                galley,
                fg,
            );
            if resp.clicked() {
                app.version_tab = tab;
                match tab {
                    VersionTab::Fabric => app.ensure_loader_catalog(ModLoader::Fabric),
                    VersionTab::Quilt => app.ensure_loader_catalog(ModLoader::Quilt),
                    VersionTab::Forge => app.ensure_loader_catalog(ModLoader::Forge),
                    VersionTab::NeoForge => app.ensure_loader_catalog(ModLoader::NeoForge),
                    VersionTab::OptiFine => app.ensure_loader_catalog(ModLoader::OptiFine),
                    VersionTab::Vanilla => {}
                }
            }
        }
    });

    ui.add_space(10.0);

    match app.version_tab {
        VersionTab::Vanilla => show_vanilla_tab(app, ui, p, s),
        VersionTab::Fabric => show_loader_catalog_tab(app, ui, p, s, ModLoader::Fabric),
        VersionTab::Forge => show_loader_catalog_tab(app, ui, p, s, ModLoader::Forge),
        VersionTab::NeoForge => show_loader_catalog_tab(app, ui, p, s, ModLoader::NeoForge),
        VersionTab::Quilt => show_loader_catalog_tab(app, ui, p, s, ModLoader::Quilt),
        VersionTab::OptiFine => show_loader_catalog_tab(app, ui, p, s, ModLoader::OptiFine),
    }
}

fn show_vanilla_tab(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            styled_input(ui, &mut app.version_search, 250.0, false, p);
            let mut changed = false;
            changed |= ui
                .checkbox(&mut app.cfg.filters.release, s.filter_releases)
                .changed();
            changed |= ui
                .checkbox(&mut app.cfg.filters.snapshot, s.filter_snapshots)
                .changed();
            changed |= ui
                .checkbox(&mut app.cfg.filters.old_beta, s.filter_beta)
                .changed();
            changed |= ui
                .checkbox(&mut app.cfg.filters.old_alpha, s.filter_alpha)
                .changed();
            if changed {
                app.save_cfg();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(
                    ui,
                    Icon::Refresh,
                    30.0,
                    p,
                    if app.syncing_manifest {
                        p.accent
                    } else {
                        p.text_muted
                    },
                    p.surface,
                    p.card_hover,
                    s.refresh,
                )
                .clicked()
                    && !app.syncing_manifest
                {
                    app.trigger_manifest_sync();
                }
            });
        });
    });

    ui.add_space(10.0);

    let q = app.version_search.to_lowercase();
    let filters = app.cfg.filters.clone();
    let list: Vec<_> = app
        .versions
        .iter()
        .filter(|v| {
            if v.loader != ModLoader::Vanilla {
                return false;
            }
            let ok = match v.kind {
                VersionKind::Release => filters.release,
                VersionKind::Snapshot => filters.snapshot,
                VersionKind::OldBeta => filters.old_beta,
                VersionKind::OldAlpha => filters.old_alpha,
                VersionKind::Modified => false,
            };
            if !ok {
                return false;
            }
            if !q.is_empty() && !v.id.to_lowercase().contains(&q) {
                return false;
            }
            true
        })
        .cloned()
        .collect();

    let mut do_install: Option<String> = None;
    let mut do_open: Option<String> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, 48.0, list.len(), |ui, range| {
            for idx in range {
                let v = &list[idx];
                let (tfg, tbg) = loader_tag_colors(ModLoader::Vanilla, p);
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            draw_badge(ui, "VAN", tfg, tbg);
                            ui.label(
                                egui::RichText::new(&v.id)
                                    .font(bold_font(13.5))
                                    .color(p.text),
                            );
                            if v.is_latest_release {
                                draw_badge(ui, "NEW", p.success, p.success.gamma_multiply(0.15));
                            }
                            if let Some(d) = v.release_time.get(..10) {
                                ui.label(egui::RichText::new(d).size(11.0).color(p.text_dim));
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if v.installed {
                                        if action_button(
                                            ui,
                                            Some(Icon::Check),
                                            "Открыть",
                                            Vec2::new(96.0, 28.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.28),
                                            p.accent,
                                            None,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            do_open = Some(v.id.clone());
                                        }
                                    } else if action_button(
                                        ui,
                                        Some(Icon::Download),
                                        "Скачать",
                                        Vec2::new(96.0, 28.0),
                                        p.surface,
                                        p.card_hover,
                                        p.text,
                                        Some(p.border_bright),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        do_install = Some(v.id.clone());
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        });

    if let Some(id) = do_install {
        app.cfg.selected_version = Some(id);
        app.save_cfg();
        app.start_install_or_launch(false);
    }
    if let Some(id) = do_open {
        app.open_build(&id, ModsTab::Installed);
    }
}

fn show_loader_catalog_tab(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    s: &Strings,
    loader: ModLoader,
) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            styled_input(ui, &mut app.version_search, 250.0, false, p);
            ui.checkbox(&mut app.loader_only_stable, "Стабильные");
            if app.catalog_loading == Some(loader) || app.installing_loader_busy {
                ui.spinner();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                    app.force_refresh_loader_catalog(loader);
                }
            });
        });
    });

    ui.add_space(10.0);

    if let Some(err) = &app.catalog_error {
        ui.label(egui::RichText::new(err).color(p.danger).size(12.0));
    }

    let source: &[LoaderCatalogEntry] = match loader {
        ModLoader::Fabric => &app.fabric_catalog,
        ModLoader::Quilt => &app.quilt_catalog,
        ModLoader::Forge => &app.forge_catalog,
        ModLoader::NeoForge => &app.neoforge_catalog,
        ModLoader::OptiFine => &app.optifine_catalog,
        _ => &[],
    };

    if source.is_empty() && app.catalog_loading != Some(loader) {
        draw_card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(14.0);
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Загрузить список",
                    Vec2::new(156.0, 34.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    true,
                )
                .clicked()
                {
                    app.force_refresh_loader_catalog(loader);
                }
                ui.add_space(14.0);
            });
        });
        return;
    }

    let q = app.version_search.to_lowercase();
    let only_stable = app.loader_only_stable;
    let items: Vec<LoaderCatalogEntry> = source
        .iter()
        .filter(|e| {
            if only_stable && !e.stable {
                return false;
            }
            if !q.is_empty() {
                let hay =
                    format!("{} {} {}", e.mc_version, e.loader_version, e.extra).to_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            true
        })
        .cloned()
        .collect();

    let (tfg, tbg) = loader_tag_colors(loader, p);
    let mut trigger_fabric_quilt: Option<String> = None;
    let mut trigger_forge: Option<(String, String)> = None;
    let mut trigger_neoforge: Option<(String, String)> = None;
    let mut trigger_optifine_install: Option<(String, String)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, 48.0, items.len(), |ui, range| {
            for idx in range {
                let e = &items[idx];
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(11))
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            draw_badge(ui, loader.badge(), tfg, tbg);
                            ui.label(
                                egui::RichText::new(&e.mc_version)
                                    .font(bold_font(13.5))
                                    .color(p.text),
                            );
                            if !e.loader_version.is_empty() {
                                ui.label(
                                    egui::RichText::new(&e.loader_version)
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                            }
                            let bcol = if e.stable { p.success } else { p.warning };
                            draw_badge(ui, &e.badge, bcol, bcol.gamma_multiply(0.14));

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| match loader {
                                    ModLoader::Fabric | ModLoader::Quilt => {
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Установить",
                                            Vec2::new(108.0, 28.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.28),
                                            p.accent,
                                            None,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            trigger_fabric_quilt = Some(e.mc_version.clone());
                                        }
                                    }
                                    ModLoader::Forge => {
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Установить",
                                            Vec2::new(108.0, 28.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.28),
                                            p.accent,
                                            None,
                                            !app.installing_loader_busy,
                                        )
                                        .clicked()
                                        {
                                            trigger_forge = Some((
                                                e.mc_version.clone(),
                                                e.loader_version.clone(),
                                            ));
                                        }
                                    }
                                    ModLoader::NeoForge => {
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Установить",
                                            Vec2::new(108.0, 28.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.28),
                                            p.accent,
                                            None,
                                            !app.installing_loader_busy,
                                        )
                                        .clicked()
                                        {
                                            trigger_neoforge = Some((
                                                e.mc_version.clone(),
                                                e.loader_version.clone(),
                                            ));
                                        }
                                    }
                                    ModLoader::OptiFine => {
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Установить",
                                            Vec2::new(108.0, 28.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.28),
                                            p.accent,
                                            None,
                                            true,
                                        )
                                        .clicked()
                                        {
                                            trigger_optifine_install = Some((
                                                e.mc_version.clone(),
                                                e.loader_version.clone(),
                                            ));
                                        }
                                    }
                                    _ => {}
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
        });

    if let Some(mc) = trigger_fabric_quilt {
        app.open_loader_modal(loader, mc);
    }
    if let Some((mc, fv)) = trigger_forge {
        app.start_forge_install(mc, fv);
    }
    if let Some((mc, nf)) = trigger_neoforge {
        app.start_neoforge_install(mc, nf);
    }
    if let Some((mc, lv)) = trigger_optifine_install {
        let mut parts = lv.split_whitespace();
        let of_type = parts.next().unwrap_or("HD_U").to_string();
        let patch = parts.next().unwrap_or("").to_string();
        let game_dir = app.cfg.game_dir_path();
        let java_bin = crate::core::java::pick_best_java(
            &app.java_installs,
            &app.cfg.java_mode,
            if mc.starts_with("1.12") || mc.starts_with("1.8") || mc.starts_with("1.7") {
                8
            } else {
                21
            },
        )
        .unwrap_or_else(|| std::path::PathBuf::from("java"));
        let tx = app.tx.clone();
        app.toast(format!("Загрузка OptiFine {}...", mc), ToastKind::Info);
        std::thread::spawn(move || {
            let res = crate::core::loaders::install_optifine_via_bmcl(
                &game_dir, &java_bin, &mc, &of_type, &patch,
            )
            .map(|id| (id, mc, ModLoader::OptiFine));
            let _ = tx.send(crate::app::BgEvent::ProfileCreated(res));
        });
    }
}

pub fn show_fabric_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    let title = match app.fabric_modal_loader {
        ModLoader::Quilt => "Quilt Loader",
        _ => "Fabric Loader",
    };
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!("Minecraft {}", app.fabric_game_version))
                    .font(bold_font(14.0))
                    .color(p.text),
            );
            ui.add_space(8.0);

            ui.label(
                egui::RichText::new("Название сборки")
                    .size(11.0)
                    .color(p.text_dim),
            );
            let w = ui.available_width();
            styled_input(ui, &mut app.fabric_custom_name, w, false, p);
            ui.add_space(8.0);

            if app.fabric_busy {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Загрузка...");
                });
            } else if let Some(err) = &app.fabric_error {
                ui.label(egui::RichText::new(err).color(p.danger).size(11.5));
            } else if !app.fabric_loaders.is_empty() {
                ui.label(
                    egui::RichText::new("Версия загрузчика")
                        .size(11.0)
                        .color(p.text_dim),
                );
                egui::ComboBox::from_id_salt("fabric_loader_combo")
                    .selected_text(&app.fabric_selected_loader)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for lv in &app.fabric_loaders {
                            ui.selectable_value(&mut app.fabric_selected_loader, lv.clone(), lv);
                        }
                    });
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Download),
                    "Установить",
                    Vec2::new(130.0, 32.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.fabric_busy && !app.fabric_selected_loader.is_empty(),
                )
                .clicked()
                {
                    app.run_fabric_install();
                }
                if action_button(
                    ui,
                    Some(Icon::Close),
                    "Закрыть",
                    Vec2::new(100.0, 32.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    true,
                )
                .clicked()
                {
                    app.fabric_modal_open = false;
                }
            });
        });
}

pub fn show_create_profile_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    egui::Window::new("Новая сборка")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(470.0)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Название").size(11.0).color(p.text_dim));
            let w = ui.available_width();
            styled_input(ui, &mut app.create_name, w, false, p);
            ui.add_space(10.0);

            ui.label(
                egui::RichText::new("Загрузчик")
                    .size(11.0)
                    .color(p.text_dim),
            );
            ui.add_space(2.0);
            let mut switched_loader = false;
            ui.horizontal_wrapped(|ui| {
                for (ld, lbl) in [
                    (ModLoader::Vanilla, "Vanilla"),
                    (ModLoader::Fabric, "Fabric"),
                    (ModLoader::Forge, "Forge"),
                    (ModLoader::NeoForge, "NeoForge"),
                    (ModLoader::Quilt, "Quilt"),
                    (ModLoader::OptiFine, "OptiFine"),
                ] {
                    if crate::theme::segmented_pill(ui, lbl, app.create_loader == ld, p).clicked() {
                        app.create_loader = ld;
                        switched_loader = true;
                        if ld != ModLoader::Vanilla {
                            app.ensure_loader_catalog(ld);
                        }
                    }
                }
            });
            ui.add_space(10.0);

            let versions_for_loader: Vec<String> = match app.create_loader {
                ModLoader::Vanilla => {
                    let mut v: Vec<String> = app
                        .versions
                        .iter()
                        .filter(|ver| {
                            ver.loader == ModLoader::Vanilla
                                && (app.create_show_all_vanilla || ver.kind == VersionKind::Release)
                        })
                        .map(|ver| ver.id.clone())
                        .collect();
                    v.dedup();
                    v
                }
                ModLoader::Fabric => {
                    let mut v: Vec<String> = app
                        .fabric_catalog
                        .iter()
                        .filter(|e| e.stable)
                        .map(|e| e.mc_version.clone())
                        .collect();
                    if v.is_empty() {
                        v = app
                            .versions
                            .iter()
                            .filter(|ver| {
                                ver.loader == ModLoader::Vanilla
                                    && ver.kind == VersionKind::Release
                                    && !ver.id.starts_with("1.13")
                                    && !ver.id.starts_with("1.12")
                                    && !ver.id.starts_with("1.11")
                                    && !ver.id.starts_with("1.10")
                                    && !ver.id.starts_with("1.9")
                                    && !ver.id.starts_with("1.8")
                                    && !ver.id.starts_with("1.7")
                                    && !ver.id.starts_with("1.6")
                                    && !ver.id.starts_with("1.5")
                                    && !ver.id.starts_with("1.4")
                                    && !ver.id.starts_with("1.3")
                                    && !ver.id.starts_with("1.2")
                                    && !ver.id.starts_with("1.1")
                                    && !ver.id.starts_with("1.0")
                            })
                            .map(|ver| ver.id.clone())
                            .collect();
                    }
                    v
                }
                ModLoader::Quilt => {
                    let v: Vec<String> = app
                        .quilt_catalog
                        .iter()
                        .filter(|e| e.stable)
                        .map(|e| e.mc_version.clone())
                        .collect();
                    if v.is_empty() {
                        vec![
                            "1.21.4".to_string(),
                            "1.21.1".to_string(),
                            "1.20.1".to_string(),
                        ]
                    } else {
                        v
                    }
                }
                ModLoader::Forge => app
                    .forge_catalog
                    .iter()
                    .map(|e| e.mc_version.clone())
                    .collect(),
                ModLoader::NeoForge => {
                    let mut out = Vec::new();
                    for e in &app.neoforge_catalog {
                        if !out.contains(&e.mc_version) {
                            out.push(e.mc_version.clone());
                        }
                    }
                    out
                }
                ModLoader::OptiFine => {
                    let mut out = Vec::new();
                    for e in &app.optifine_catalog {
                        if !out.contains(&e.mc_version) {
                            out.push(e.mc_version.clone());
                        }
                    }
                    out
                }
            };

            if (switched_loader || !versions_for_loader.contains(&app.create_mc_version))
                && !versions_for_loader.is_empty()
            {
                app.create_mc_version = versions_for_loader[0].clone();
            }

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Версия Minecraft ({})",
                        versions_for_loader.len()
                    ))
                    .size(11.0)
                    .color(p.text_dim),
                );
                if app.catalog_loading == Some(app.create_loader) {
                    ui.spinner();
                }
            });

            if app.create_loader == ModLoader::Vanilla {
                crate::theme::toggle_row(
                    ui,
                    &mut app.create_show_all_vanilla,
                    "Снапшоты, Beta и Alpha",
                    p,
                );
                ui.add_space(4.0);
            }

            egui::ComboBox::from_id_salt("create_mc_ver_combo")
                .selected_text(&app.create_mc_version)
                .width(260.0)
                .height(300.0)
                .show_ui(ui, |ui| {
                    for rv in &versions_for_loader {
                        ui.selectable_value(&mut app.create_mc_version, rv.clone(), rv);
                    }
                });
            ui.add_space(10.0);

            crate::theme::toggle_row(ui, &mut app.create_memory_override, "Своё ОЗУ", p);
            if app.create_memory_override {
                let max_ram = app.total_ram_mb.max(2048);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    draw_badge(
                        ui,
                        &format!("{} MB", app.create_memory_mb),
                        p.accent,
                        p.accent_soft,
                    );
                });
                crate::theme::styled_slider_u32(
                    ui,
                    &mut app.create_memory_mb,
                    512..=max_ram,
                    256,
                    (w - 16.0).clamp(220.0, 420.0),
                    p,
                );
            }

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Plus),
                    if app.create_busy {
                        "Создание..."
                    } else {
                        "Создать"
                    },
                    Vec2::new(128.0, 34.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.create_busy && !versions_for_loader.is_empty(),
                )
                .clicked()
                {
                    app.submit_create_profile();
                }
                if action_button(
                    ui,
                    Some(Icon::Close),
                    "Отмена",
                    Vec2::new(98.0, 34.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    true,
                )
                .clicked()
                {
                    app.create_modal_open = false;
                }
            });
        });
}

pub fn show_edit_profile_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    let Some(ref mut draft) = app.edit_draft else {
        app.edit_modal_open = false;
        return;
    };
    let id = draft.id.clone();
    let mut open_modrinth = false;
    let mut do_save = false;
    let mut do_close = false;

    egui::Window::new(format!("Параметры: {}", id))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(440.0)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new("Заметка").size(11.0).color(p.text_dim));
            let w = ui.available_width();
            styled_input(ui, &mut draft.notes, w, false, p);
            ui.add_space(8.0);

            ui.checkbox(&mut app.edit_use_mem, "Своё ОЗУ (-Xmx)");
            if app.edit_use_mem {
                let max_ram = app.total_ram_mb.max(2048);
                ui.add(
                    egui::Slider::new(&mut app.edit_mem_mb, 512..=max_ram)
                        .step_by(256.0)
                        .suffix(" MB"),
                );
            }
            ui.add_space(6.0);

            ui.checkbox(&mut app.edit_use_res, "Свой размер окна");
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
            ui.add_space(6.0);

            ui.label(egui::RichText::new("Java").size(11.0).color(p.text_dim));
            styled_input(ui, &mut app.edit_java_path, w, false, p);
            ui.add_space(6.0);

            ui.label(
                egui::RichText::new("JVM аргументы")
                    .size(11.0)
                    .color(p.text_dim),
            );
            styled_input(ui, &mut app.edit_jvm_args, w, false, p);
            ui.add_space(6.0);

            ui.label(
                egui::RichText::new("Папка сборки")
                    .size(11.0)
                    .color(p.text_dim),
            );
            styled_input(ui, &mut app.edit_game_dir, w, false, p);

            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    "Сохранить",
                    Vec2::new(118.0, 32.0),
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
                if action_button(
                    ui,
                    Some(Icon::Mods),
                    "Modrinth",
                    Vec2::new(108.0, 32.0),
                    p.accent_soft,
                    p.accent.gamma_multiply(0.28),
                    p.accent,
                    None,
                    true,
                )
                .clicked()
                {
                    open_modrinth = true;
                }
                if action_button(
                    ui,
                    Some(Icon::Close),
                    "Закрыть",
                    Vec2::new(92.0, 32.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    true,
                )
                .clicked()
                {
                    do_close = true;
                }
            });
        });

    if do_save {
        app.save_edit_profile();
    } else if open_modrinth {
        app.save_edit_profile();
        app.open_modrinth_for_profile(&id);
    } else if do_close {
        app.edit_modal_open = false;
        app.edit_draft = None;
    }
}
