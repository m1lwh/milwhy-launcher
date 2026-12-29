use crate::app::{MilwhyApp, ModsTab, Page};
use crate::core::storage::open_path_in_os;
use crate::i18n::Strings;
use crate::models::profile::BuildFolder;
use crate::models::version::VersionSummary;
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, draw_hero_banner, icon_button,
    loader_tag_colors, Palette,
};
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Pos2, Rect, Stroke, Vec2};
use std::collections::HashSet;

const DRAG_HOLD_SECS: f64 = 0.32;

#[derive(Clone)]
struct BuildDrag {
    build_id: String,
    since: f64,
    active: bool,
}

#[derive(Clone)]
enum DragTarget {
    Folder(String),
    Build(String),
}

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
                            let is_vanilla =
                                ver.loader == crate::models::version::ModLoader::Vanilla;
                            if action_button(
                                ui,
                                Some(if is_vanilla {
                                    Icon::Sliders
                                } else {
                                    Icon::Mods
                                }),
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
                let _ = stat_card(
                    &mut cols[0],
                    p,
                    Icon::Play,
                    "Всего в игре",
                    &total_pt,
                    p.accent,
                );
                let _ = stat_card(
                    &mut cols[1],
                    p,
                    Icon::Mods,
                    "Сборок",
                    &format!("{}", installed_cnt),
                    p.info,
                );
                let _ = stat_card(
                    &mut cols[2],
                    p,
                    Icon::Memory,
                    "ОЗУ игры",
                    &format!("{} MB", ram_mb),
                    p.warning,
                );
                let _ = stat_card(
                    &mut cols[3],
                    p,
                    Icon::Sparkles,
                    "Модов",
                    &format!("{}", active_mods),
                    p.success,
                );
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

            let all_installed: Vec<VersionSummary> = app
                .versions
                .iter()
                .filter(|v| v.installed)
                .cloned()
                .collect();

            if all_installed.is_empty() {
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
                let drag_id = egui::Id::new("milwhy_home_build_drag");
                let mut drag: Option<BuildDrag> = ui
                    .ctx()
                    .data(|d| d.get_temp::<Option<BuildDrag>>(drag_id))
                    .flatten();
                let pointer_down = ui.input(|i| i.pointer.primary_down());
                if let Some(d) = drag.as_mut() {
                    if !d.active && pointer_down && time - d.since >= DRAG_HOLD_SECS {
                        d.active = true;
                    }
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    drag = None;
                }

                let mut targets: Vec<(DragTarget, Rect)> = Vec::new();
                let mut open_id: Option<String> = None;
                let mut play_id: Option<String> = None;
                let mut remove_from: Option<(String, String)> = None;
                let mut delete_folder: Option<String> = None;

                let folded: HashSet<String> = app
                    .profiles
                    .folders
                    .iter()
                    .flat_map(|f| f.builds.iter().cloned())
                    .collect();
                let folders_data: Vec<(BuildFolder, Vec<VersionSummary>)> = app
                    .profiles
                    .folders
                    .iter()
                    .map(|f| {
                        let builds = f
                            .builds
                            .iter()
                            .filter_map(|id| all_installed.iter().find(|v| &v.id == id).cloned())
                            .collect::<Vec<_>>();
                        (f.clone(), builds)
                    })
                    .collect();

                if !folders_data.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Папки сборок")
                                .font(bold_font(14.5))
                                .color(p.text),
                        );
                        ui.label(
                            egui::RichText::new("перетащите сборку на папку, чтобы добавить")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                    });
                    ui.add_space(6.0);
                    for chunk in folders_data.chunks(2) {
                        ui.columns(2, |cols| {
                            for (i, (folder, builds)) in chunk.iter().enumerate() {
                                let col = &mut cols[i];
                                let mut folder_delete = false;
                                let frame_out = egui::Frame::new()
                                    .fill(p.card)
                                    .stroke(Stroke::new(1.0_f32, p.border))
                                    .corner_radius(CornerRadius::same(p.radius.min(18)))
                                    .inner_margin(egui::Margin::symmetric(14, 12))
                                    .show(col, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let (ir, _) = ui.allocate_exact_size(
                                                Vec2::splat(40.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                ir,
                                                CornerRadius::same(10),
                                                p.surface,
                                            );
                                            if let Some(tex) =
                                                app.folder_icon_textures.get(&folder.id)
                                            {
                                                ui.painter().image(
                                                    tex.id(),
                                                    ir.shrink(2.0),
                                                    Rect::from_min_max(
                                                        Pos2::ZERO,
                                                        Pos2::new(1.0, 1.0),
                                                    ),
                                                    egui::Color32::WHITE,
                                                );
                                            } else {
                                                icons::draw(
                                                    ui.painter(),
                                                    ir.shrink(10.0),
                                                    Icon::Folder,
                                                    p.accent,
                                                    1.7,
                                                );
                                            }
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 2.0;
                                                ui.label(
                                                    egui::RichText::new(&folder.name)
                                                        .font(bold_font(14.0))
                                                        .color(p.text),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "{} сборок",
                                                        builds.len()
                                                    ))
                                                    .size(11.0)
                                                    .color(p.text_dim),
                                                );
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Icon::Trash,
                                                        28.0,
                                                        p,
                                                        p.text_muted,
                                                        p.surface,
                                                        p.card_hover,
                                                        "Удалить папку (сборки останутся)",
                                                    )
                                                    .clicked()
                                                    {
                                                        folder_delete = true;
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(8.0);
                                        if builds.is_empty() {
                                            ui.label(
                                                egui::RichText::new(
                                                    "Пусто. Перетащите сборку сюда.",
                                                )
                                                .size(11.5)
                                                .color(p.text_dim),
                                            );
                                        } else {
                                            let cols_n = 4usize;
                                            for row in builds.chunks(cols_n) {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing =
                                                        Vec2::new(6.0, 6.0);
                                                    let cell_w = ((ui.available_width()
                                                        - 6.0 * (cols_n as f32 - 1.0))
                                                        / cols_n as f32)
                                                        .max(48.0);
                                                    for ver in row {
                                                        let (rect, resp) = ui.allocate_exact_size(
                                                            Vec2::new(cell_w, 78.0),
                                                            egui::Sense::click_and_drag(),
                                                        );
                                                        if resp.hovered() {
                                                            ui.ctx().set_cursor_icon(
                                                                CursorIcon::PointingHand,
                                                            );
                                                        }
                                                        if resp.is_pointer_button_down_on()
                                                            && drag.is_none()
                                                        {
                                                            drag = Some(BuildDrag {
                                                                build_id: ver.id.clone(),
                                                                since: time,
                                                                active: false,
                                                            });
                                                        }
                                                        let ic_rect = Rect::from_center_size(
                                                            Pos2::new(
                                                                rect.center().x,
                                                                rect.top() + 29.0,
                                                            ),
                                                            Vec2::splat(52.0),
                                                        );
                                                        crate::ui::paint_build_icon(
                                                            ui.painter(),
                                                            ic_rect,
                                                            app,
                                                            &ver.id,
                                                            p,
                                                        );
                                                        let mut short: String =
                                                            ver.id.chars().take(10).collect();
                                                        if ver.id.chars().count() > 10 {
                                                            short.push('…');
                                                        }
                                                        ui.painter().text(
                                                            Pos2::new(
                                                                rect.center().x,
                                                                rect.top() + 67.0,
                                                            ),
                                                            egui::Align2::CENTER_CENTER,
                                                            short,
                                                            egui::FontId::proportional(10.5),
                                                            p.text_muted,
                                                        );
                                                        if resp.clicked()
                                                            && !drag.as_ref().is_some_and(|d| {
                                                                d.active && d.build_id == ver.id
                                                            })
                                                        {
                                                            open_id = Some(ver.id.clone());
                                                        }
                                                        resp.context_menu(|ui| {
                                                            if ui.button("Открыть сборку").clicked()
                                                            {
                                                                open_id = Some(ver.id.clone());
                                                                ui.close_menu();
                                                            }
                                                            if ui
                                                                .button("Убрать из папки")
                                                                .clicked()
                                                            {
                                                                remove_from = Some((
                                                                    folder.id.clone(),
                                                                    ver.id.clone(),
                                                                ));
                                                                ui.close_menu();
                                                            }
                                                        });
                                                    }
                                                });
                                            }
                                        }
                                    });
                                let frect = frame_out.response.rect;
                                if drag.as_ref().is_some_and(|d| d.active)
                                    && col
                                        .ctx()
                                        .input(|i| i.pointer.interact_pos())
                                        .is_some_and(|pos| frect.contains(pos))
                                {
                                    col.painter().rect_filled(
                                        frect,
                                        CornerRadius::same(p.radius.min(18)),
                                        p.accent.gamma_multiply(0.08),
                                    );
                                    col.painter().rect_stroke(
                                        frect,
                                        CornerRadius::same(p.radius.min(18)),
                                        Stroke::new(2.0_f32, p.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                targets.push((DragTarget::Folder(folder.id.clone()), frect));
                                if folder_delete {
                                    delete_folder = Some(folder.id.clone());
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                }

                let loose: Vec<VersionSummary> = all_installed
                    .iter()
                    .filter(|v| !folded.contains(&v.id))
                    .take(8)
                    .cloned()
                    .collect();

                if loose.len() >= 2 && folders_data.is_empty() {
                    ui.label(
                        egui::RichText::new(
                            "Зажмите сборку и перетащите на другую, чтобы создать папку",
                        )
                        .size(11.0)
                        .color(p.text_dim),
                    );
                    ui.add_space(6.0);
                }

                let cols_n = 2;
                for chunk in loose.chunks(cols_n) {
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
                                .corner_radius(CornerRadius::same(p.radius.min(18)))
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
                                            egui::RichText::new(sub).size(11.0).color(p.text_dim),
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
                            let c_resp = card_out.response.interact(egui::Sense::click_and_drag());
                            let crect = card_out.response.rect;
                            if c_resp.is_pointer_button_down_on() && drag.is_none() {
                                drag = Some(BuildDrag {
                                    build_id: ver.id.clone(),
                                    since: time,
                                    active: false,
                                });
                            }
                            if c_resp.hovered() {
                                cols[i].ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            let active_self = drag
                                .as_ref()
                                .is_some_and(|d| d.active && d.build_id == ver.id);
                            if c_resp.clicked() && play_id.is_none() && !active_self {
                                open_id = Some(ver.id.clone());
                            }
                            if drag.as_ref().is_some_and(|d| d.active)
                                && cols[i]
                                    .input(|inp| inp.pointer.interact_pos())
                                    .is_some_and(|pos| crect.contains(pos))
                            {
                                cols[i].painter().rect_stroke(
                                    crect,
                                    CornerRadius::same(p.radius.min(18)),
                                    Stroke::new(2.0_f32, p.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            targets.push((DragTarget::Build(ver.id.clone()), crect));
                        }
                    });
                    ui.add_space(6.0);
                }

                let mut drop_action: Option<(String, DragTarget)> = None;
                let pointer_pos = ui.input(|i| i.pointer.interact_pos());
                if let Some(d) = drag.as_ref() {
                    if d.active {
                        if let Some(pos) = pointer_pos {
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                            let hover_target = targets.iter().rev().find(|(t, r)| {
                                r.contains(pos)
                                    && !matches!(
                                        (t, &d.build_id),
                                        (DragTarget::Build(tid), bid) if tid == bid
                                    )
                            });
                            if let Some((target, rect)) = hover_target {
                                ui.painter().rect_stroke(
                                    rect.expand(2.0),
                                    CornerRadius::same(p.radius.min(18)),
                                    Stroke::new(2.2_f32, p.accent),
                                    egui::StrokeKind::Outside,
                                );
                                if !pointer_down {
                                    drop_action = Some((d.build_id.clone(), target.clone()));
                                }
                            }
                            let ghost_painter = ui.ctx().layer_painter(egui::LayerId::new(
                                egui::Order::Tooltip,
                                egui::Id::new("milwhy_home_drag_ghost"),
                            ));
                            let galley = ghost_painter.layout_no_wrap(
                                format!("Сборка: {}", d.build_id),
                                bold_font(12.0),
                                p.text,
                            );
                            let gsize = Vec2::new(galley.size().x + 26.0, 32.0);
                            let grect =
                                Rect::from_min_size(Pos2::new(pos.x + 16.0, pos.y + 14.0), gsize);
                            ghost_painter.rect_filled(grect, CornerRadius::same(10), p.surface);
                            ghost_painter.rect_stroke(
                                grect,
                                CornerRadius::same(10),
                                Stroke::new(1.4_f32, p.accent),
                                egui::StrokeKind::Inside,
                            );
                            ghost_painter.galley(
                                Pos2::new(
                                    grect.left() + 13.0,
                                    grect.center().y - galley.size().y * 0.5,
                                ),
                                galley,
                                p.text,
                            );
                        }
                    }
                    if !pointer_down {
                        drag = None;
                    }
                }
                ui.ctx()
                    .data_mut(|d| d.insert_temp::<Option<BuildDrag>>(drag_id, drag.clone()));
                if drag.is_some() {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(16));
                }

                if let Some((folder_id, build_id)) = remove_from {
                    app.remove_build_from_folder(&folder_id, &build_id);
                }
                if let Some(folder_id) = delete_folder {
                    app.delete_folder(&folder_id);
                }
                if let Some((src, DragTarget::Folder(fid))) = drop_action.clone() {
                    app.add_build_to_folder(&fid, &src);
                } else if let Some((src, DragTarget::Build(tid))) = drop_action.clone() {
                    app.drop_build_on_build(&src, &tid);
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
) -> Rect {
    draw_card_frame(p)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(ir, CornerRadius::same(9), accent.gamma_multiply(0.14));
                icons::draw(ui.painter(), ir.shrink(7.0), icon, accent, 1.65);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = -1.0;
                    ui.label(
                        egui::RichText::new(value)
                            .font(bold_font(17.0))
                            .color(p.text),
                    );
                    ui.label(egui::RichText::new(label).size(11.0).color(p.text_dim));
                });
            });
        })
        .response
        .rect
}
