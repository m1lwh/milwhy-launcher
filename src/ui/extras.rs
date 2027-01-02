use crate::app::{MilwhyApp, ToastKind};
use crate::core::backups::{self, BackupInfo};
use crate::core::mod_health::{self, IssueKind};
use crate::core::servers;
use crate::core::storage::format_bytes;
use crate::models::profile::BuildHistoryEntry;
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, styled_input, toggle_row,
    Palette,
};
use crate::ui::icons::Icon;
use chrono::TimeZone;
use egui::{Color32, CornerRadius, RichText, Stroke, Vec2};

fn kind_label(kind: &IssueKind) -> &'static str {
    match kind {
        IssueKind::Duplicate => "Дубликат",
        IssueKind::Incompatible => "Несовместимость",
        IssueKind::MissingDependency => "Нет зависимости",
        IssueKind::Corrupt => "Повреждён",
    }
}

fn fmt_time(ts: u64) -> String {
    chrono::Local
        .timestamp_opt(ts as i64, 0)
        .single()
        .map(|d| d.format("%d.%m.%Y %H:%M").to_string())
        .unwrap_or_default()
}

pub fn builds_toolbar(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            if action_button(
                ui,
                Some(Icon::Download),
                "Импорт .mrpack / CurseForge",
                Vec2::new(214.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.build_import_busy && !app.task_busy,
            )
            .clicked()
            {
                app.start_import_build_archive();
            }
            if action_button(
                ui,
                Some(Icon::Folder),
                "Импорт из лаунчеров",
                Vec2::new(176.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                true,
            )
            .clicked()
            {
                app.open_migration_modal();
            }
            if action_button(
                ui,
                Some(Icon::Upload),
                "Экспорт сборки",
                Vec2::new(142.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.task_busy && app.cfg.selected_version.is_some(),
            )
            .clicked()
            {
                app.start_export_build();
            }
            if action_button(
                ui,
                Some(Icon::Milwhy),
                "Поделиться",
                Vec2::new(120.0, 32.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                app.cfg.selected_version.is_some(),
            )
            .clicked()
            {
                app.open_share_modal();
            }
            if action_button(
                ui,
                Some(Icon::Refresh),
                "История и откат",
                Vec2::new(146.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                app.cfg.selected_version.is_some(),
            )
            .clicked()
            {
                app.open_history_modal();
            }
            if app.build_import_busy || app.task_busy {
                ui.spinner();
                ui.label(
                    RichText::new(&app.task_label)
                        .size(11.5)
                        .color(p.text_muted),
                );
            }
        });
        if let Some(rep) = app.migration_report.clone() {
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Отчёт миграции: {}", rep.report.source))
                        .font(bold_font(12.5))
                        .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        Some(Icon::Close),
                        "Скрыть",
                        Vec2::new(84.0, 24.0),
                        p.surface,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border),
                        true,
                    )
                    .clicked()
                    {
                        app.migration_report = None;
                    }
                });
            });
            ui.label(
                RichText::new(format!(
                    "{} | {} {} | миров {}, модов {}, ресурспаков {}, шейдеров {}, конфигов {}{}",
                    rep.build_id,
                    rep.report.mc_version,
                    rep.report.loader,
                    rep.report.worlds,
                    rep.report.mods,
                    rep.report.resourcepacks,
                    rep.report.shaderpacks,
                    rep.report.configs,
                    if rep.report.skipped > 0 {
                        format!(", пропущено {}", rep.report.skipped)
                    } else {
                        String::new()
                    }
                ))
                .size(11.5)
                .color(p.text_muted),
            );
            for w in &rep.report.warnings {
                ui.label(
                    RichText::new(format!("! {}", w))
                        .size(11.0)
                        .color(p.warning),
                );
            }
        }
    });
    ui.add_space(10.0);
}

fn modal_window<'a>(title: &str, p: &Palette) -> egui::Window<'a> {
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border_bright))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(egui::Margin::same(18)),
        )
}

pub fn incoming_builds_panel(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    if app.incoming_builds.is_empty() {
        return;
    }
    let items = app.incoming_builds.clone();
    let mut accept_id = None;
    let mut decline_id = None;
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Предложения сборок от друзей")
                    .font(bold_font(13.5))
                    .color(p.text),
            );
            ui.label(
                RichText::new(format!("{}", items.len()))
                    .size(11.0)
                    .color(p.text_dim),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Обновить",
                    Vec2::new(108.0, 26.0),
                    p.surface,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    !app.incoming_builds_busy,
                )
                .clicked()
                {
                    app.refresh_incoming_builds();
                }
            });
        });
        ui.add_space(6.0);
        for item in &items {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&item.name)
                                .font(bold_font(13.0))
                                .color(p.text),
                        );
                        if item.sender_is_owner || item.sender_has_plus {
                            crate::ui::draw_plus_badge(ui);
                        }
                        if item.sender_is_owner {
                            ui.label(RichText::new("OWNER").font(bold_font(10.0)).color(p.accent));
                        }
                    });
                    let mut meta = vec![format!("от {}", item.sender_username)];
                    if !item.mc_version.trim().is_empty() {
                        meta.push(item.mc_version.trim().to_string());
                    }
                    if !item.loader.trim().is_empty() {
                        meta.push(item.loader.trim().to_string());
                    }
                    ui.label(
                        RichText::new(meta.join("  •  "))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        Some(Icon::Close),
                        "Отклонить",
                        Vec2::new(118.0, 28.0),
                        p.surface,
                        p.danger.gamma_multiply(0.18),
                        p.danger,
                        Some(p.border),
                        !app.incoming_builds_busy,
                    )
                    .clicked()
                    {
                        decline_id = Some(item.id);
                    }
                    if action_button(
                        ui,
                        Some(Icon::Check),
                        "Принять",
                        Vec2::new(108.0, 28.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        !app.incoming_builds_busy,
                    )
                    .clicked()
                    {
                        accept_id = Some(item.id);
                    }
                });
            });
            ui.add_space(4.0);
        }
    });
    if let Some(id) = accept_id {
        app.start_accept_incoming_build(id);
    }
    if let Some(id) = decline_id {
        app.start_decline_incoming_build(id);
    }
    ui.add_space(10.0);
}

pub fn show_share_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.share_modal_open {
        return;
    }
    let mut open = app.share_modal_open;
    modal_window("Обмен сборками", p)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Короткий код или отправка другу передают список модов и конфиги (без миров). Получатель скачает актуальные версии модов.")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(10.0);
            ui.label(RichText::new("Код другой сборки").size(11.5).color(p.text_dim));
            ui.horizontal(|ui| {
                styled_input(ui, &mut app.share_code_input, 190.0, false, p);
                if action_button(
                    ui,
                    Some(Icon::Download),
                    "Установить по коду",
                    Vec2::new(176.0, 32.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.share_busy,
                )
                .clicked()
                {
                    app.start_share_current_build(true);
                }
            });
            ui.add_space(10.0);
            if action_button(
                ui,
                Some(Icon::Milwhy),
                "Создать код для текущей сборки",
                Vec2::new(270.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.share_busy && app.milwhy_access_token.is_some(),
            )
            .clicked()
            {
                app.start_share_current_build(false);
            }
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                RichText::new("Отправить сборку другу")
                    .size(11.5)
                    .color(p.text_dim),
            );
            let friends = app.milwhy_friends.friends.clone();
            if app.milwhy_access_token.is_none() {
                ui.label(
                    RichText::new("Для обмена сборками войдите в аккаунт Milwhy")
                        .size(11.5)
                        .color(p.warning),
                );
            } else if friends.is_empty() {
                ui.label(
                    RichText::new("Нет друзей. Добавьте друга во вкладке «Друзья», чтобы отправлять сборки напрямую.")
                        .size(11.5)
                        .color(p.text_muted),
                );
            } else {
                let can_send = !app.share_busy
                    && app.milwhy_access_token.is_some()
                    && app.cfg.selected_version.is_some();
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for friend in &friends {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&friend.username)
                                        .size(12.5)
                                        .color(p.text),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if action_button(
                                            ui,
                                            Some(Icon::Upload),
                                            "Отправить",
                                            Vec2::new(118.0, 28.0),
                                            p.card,
                                            p.card_hover,
                                            p.text,
                                            Some(p.border_bright),
                                            can_send,
                                        )
                                        .clicked()
                                        {
                                            app.start_send_current_build_to_friend(
                                                friend.user_id,
                                            );
                                        }
                                    },
                                );
                            });
                        }
                    });
            }
            if app.share_busy {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("Обмен данными с сервером...").size(11.5).color(p.text_muted));
                });
            }
            if let Some(res) = app.share_result.clone() {
                ui.add_space(8.0);
                ui.label(RichText::new(res).size(12.0).color(p.text));
            }
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    None,
                    "Закрыть",
                    Vec2::new(92.0, 28.0),
                    p.surface,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    open = false;
                }
            });
        });
    app.share_modal_open = open;
}

pub fn show_history_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.history_modal_open {
        return;
    }
    let mut open = app.history_modal_open;
    let items: Vec<BuildHistoryEntry> = app.history_list.clone();
    modal_window("История сборки и откат", p)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Plus),
                    "Создать снимок",
                    Vec2::new(160.0, 30.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.history_busy,
                )
                .clicked()
                {
                    app.start_create_snapshot();
                }
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Обновить",
                    Vec2::new(108.0, 30.0),
                    p.card,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    !app.history_busy,
                )
                .clicked()
                {
                    app.start_load_history();
                }
                if app.history_busy {
                    ui.spinner();
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Снимок сохраняет моды, конфиги, ресурспаки и шейдеры. Перед откатом автоматически создаётся бэкап миров.")
                    .size(11.0)
                    .color(p.text_muted),
            );
            ui.add_space(8.0);
            if items.is_empty() {
                ui.label(RichText::new("Снимков пока нет").size(12.0).color(p.text_dim));
            }
            let mut rollback: Option<BuildHistoryEntry> = None;
            for item in &items {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&item.label).font(bold_font(12.0)).color(p.text));
                                ui.label(
                                    RichText::new(format!("{} | {}", fmt_time(item.created_at), item.summary))
                                        .size(10.5)
                                        .color(p.text_dim),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if action_button(
                                    ui,
                                    Some(Icon::Refresh),
                                    "Откатить",
                                    Vec2::new(104.0, 28.0),
                                    p.card,
                                    p.danger.gamma_multiply(0.22),
                                    p.danger,
                                    Some(p.danger.gamma_multiply(0.45)),
                                    !app.history_busy,
                                )
                                .clicked()
                                {
                                    rollback = Some(item.clone());
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            if let Some(item) = rollback {
                app.start_rollback_snapshot(item);
            }
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    None,
                    "Закрыть",
                    Vec2::new(92.0, 28.0),
                    p.surface,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    open = false;
                }
            });
        });
    app.history_modal_open = open;
}

pub fn show_migration_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.migration_modal_open {
        return;
    }
    let mut open = app.migration_modal_open;
    let list = app.migration_list.clone();
    modal_window("Миграция из других лаунчеров", p)
        .default_width(620.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Найти сборки",
                    Vec2::new(140.0, 30.0),
                    p.card,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    !app.migration_busy && !app.task_busy,
                )
                .clicked()
                {
                    app.open_migration_modal();
                }
                if app.migration_busy {
                    ui.spinner();
                    ui.label(RichText::new("Поиск или импорт...").size(11.5).color(p.text_muted));
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Переносятся миры, моды, конфиги, ресурспаки, шейдеры и настройки. Исходные сборки не изменяются.")
                    .size(11.0)
                    .color(p.text_muted),
            );
            ui.add_space(8.0);
            if list.is_empty() && !app.migration_busy {
                ui.label(
                    RichText::new("Prism Launcher, MultiMC, CurseForge и Modrinth App не найдены")
                        .size(12.0)
                        .color(p.text_dim),
                );
            }
            let mut chosen: Option<crate::core::migration::MigrationInstance> = None;
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for inst in &list {
                        egui::Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(format!("{} ({})", inst.name, inst.source_label))
                                                .font(bold_font(12.5))
                                                .color(p.text),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "MC {} | {} {} | миров {}, модов {}, ресурспаков {}, шейдеров {}",
                                                inst.mc_version,
                                                crate::core::builds::loader_id(inst.loader),
                                                inst.loader_version,
                                                inst.worlds,
                                                inst.mods,
                                                inst.resourcepacks,
                                                inst.shaderpacks
                                            ))
                                            .size(10.8)
                                            .color(p.text_muted),
                                        );
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Импортировать",
                                            Vec2::new(132.0, 28.0),
                                            p.accent,
                                            blend(p.accent, egui::Color32::WHITE, 0.14),
                                            p.accent_text,
                                            None,
                                            !app.migration_busy && !app.task_busy,
                                        )
                                        .clicked()
                                        {
                                            chosen = Some(inst.clone());
                                        }
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
            if let Some(inst) = chosen {
                app.start_import_migration(inst);
            }
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    None,
                    "Закрыть",
                    Vec2::new(92.0, 28.0),
                    p.surface,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    open = false;
                }
            });
        });
    app.migration_modal_open = open;
}

pub fn settings_cards(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    // Optimization card
    ui.add_space(14.0);
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Оптимизация в один клик")
                .font(bold_font(14.0))
                .color(p.text),
        );
        ui.label(
            RichText::new(format!(
                "Система: ОЗУ {} МБ | Java найдено: {} | GameMode: {}",
                app.total_ram_mb,
                app.java_installs.len(),
                if app.gamemode_ok {
                    "доступен"
                } else {
                    "нет"
                }
            ))
            .size(11.5)
            .color(p.text_muted),
        );
        if app.total_ram_mb > 0 && app.total_ram_mb < 8192 {
            ui.label(
                RichText::new(
                    "Внимание: на слабом ПК или при малом объёме ОЗУ возможны просадки FPS",
                )
                .size(11.5)
                .color(p.warning),
            );
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if action_button(
                ui,
                Some(Icon::Bolt),
                "Оптимизировать",
                Vec2::new(150.0, 32.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                true,
            )
            .clicked()
            {
                app.run_one_click_optimize();
            }
            if action_button(
                ui,
                Some(Icon::Cpu),
                "Тест производительности",
                Vec2::new(192.0, 32.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                true,
            )
            .clicked()
            {
                app.run_performance_test();
            }
        });
        if let Some(status) = app.opt_status.clone() {
            ui.add_space(6.0);
            ui.label(RichText::new(status).size(11.5).color(p.text_muted));
        }
        if let Some(report) = app.perf_test_report.clone() {
            if report.has_issues() {
                ui.add_space(4.0);
                for r in &report.reasons {
                    ui.label(
                        RichText::new(format!("! {}", r))
                            .size(11.0)
                            .color(p.warning),
                    );
                }
            } else {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Рекомендаций нет: конфигурация оптимальна")
                        .size(11.0)
                        .color(p.success),
                );
            }
        }
    });

    // Backups card
    ui.add_space(14.0);
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Бэкапы и восстановление").font(bold_font(14.0)).color(p.text));
        let toggle_changed = toggle_row(ui, &mut app.cfg.backup_before_updates, "Бекапы перед обновлением лаунчера", p);
        ui.label(
            RichText::new("Автоматические копии миров и конфигов перед обновлениями лаунчера, модов и откатом")
                .size(11.0)
                .color(p.text_dim),
        );
        if toggle_changed {
            app.save_cfg();
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if action_button(
                ui,
                Some(Icon::Plus),
                "Создать бэкап",
                Vec2::new(142.0, 30.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !app.backup_busy && app.cfg.selected_version.is_some(),
            )
            .clicked()
            {
                app.start_create_backup("Вручную");
            }
            if action_button(
                ui,
                Some(Icon::Refresh),
                "Обновить список",
                Vec2::new(150.0, 30.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.backup_busy,
            )
            .clicked()
            {
                app.refresh_backups_list();
            }
            if app.backup_busy {
                ui.spinner();
            }
        });
        ui.add_space(6.0);
        let backups_list: Vec<BackupInfo> = app.backups_list.clone();
        if backups_list.is_empty() {
            ui.label(RichText::new("Для выбранной сборки бэкапов пока нет").size(11.5).color(p.text_dim));
        } else {
            let mut restore: Option<BackupInfo> = None;
            for b in &backups_list {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!("{} | {}", b.reason.trim(), fmt_time(b.created_at)))
                                        .font(bold_font(12.0))
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "миров {}, {} | {}",
                                        b.worlds,
                                        if b.has_config { "конфиги есть" } else { "без конфигов" },
                                        format_bytes(b.size_bytes)
                                    ))
                                    .size(10.5)
                                    .color(p.text_dim),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if action_button(
                                    ui,
                                    Some(Icon::Refresh),
                                    "Восстановить",
                                    Vec2::new(132.0, 28.0),
                                    p.card,
                                    p.danger.gamma_multiply(0.22),
                                    p.danger,
                                    Some(p.danger.gamma_multiply(0.45)),
                                    !app.backup_busy,
                                )
                                .clicked()
                                {
                                    restore = Some(b.clone());
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            if let Some(b) = restore {
                app.start_restore_backup(b);
            }
        }
        ui.add_space(8.0);
        let worlds: Vec<String> = app.backup_worlds.clone();
        if !worlds.is_empty() {
            ui.label(RichText::new("Экспорт миров").font(bold_font(12.5)).color(p.text));
            for w in &worlds {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(w).size(12.0).color(p.text_muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(
                            ui,
                            Some(Icon::Upload),
                            "Скачать ZIP",
                            Vec2::new(118.0, 26.0),
                            p.card,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.backup_busy,
                        )
                        .clicked()
                        {
                            app.start_export_world(w.clone());
                        }
                    });
                });
            }
        }
    });

    // Cloud sync card
    ui.add_space(14.0);
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Синхронизация темы и настроек").font(bold_font(14.0)).color(p.text));
        let mut sync_changed = toggle_row(ui, &mut app.cfg.cloud_sync_enabled, "Синхронизировать тему и настройки через аккаунт", p);
        ui.label(
            RichText::new("В облако попадают только тема и настройки. Сборки, моды и миры не синхронизируются.")
                .size(11.0)
                .color(p.text_dim),
        );
        if sync_changed {
            app.save_cfg();
            if app.cfg.cloud_sync_enabled {
                app.start_pull_cloud_sync();
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if action_button(
                ui,
                Some(Icon::Download),
                "Скачать из облака",
                Vec2::new(158.0, 30.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.sync_busy && app.milwhy_access_token.is_some(),
            )
            .clicked()
            {
                app.start_pull_cloud_sync();
            }
            if action_button(
                ui,
                Some(Icon::Upload),
                "Сохранить в облако",
                Vec2::new(158.0, 30.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !app.sync_busy && app.milwhy_access_token.is_some(),
            )
            .clicked()
            {
                app.start_push_cloud_sync();
            }
            if app.sync_busy {
                ui.spinner();
            }
        });
        if app.milwhy_access_token.is_none() {
            ui.label(RichText::new("Войдите в аккаунт Milwhy во вкладке «Друзья»").size(11.5).color(p.warning));
        }
        if let Some(status) = app.sync_status.clone() {
            ui.add_space(6.0);
            ui.label(RichText::new(status).size(11.5).color(p.text_muted));
        }
        if app.cfg.last_cloud_sync_at > 0 {
            ui.label(
                RichText::new(format!("Последняя синхронизация: {}", fmt_time(app.cfg.last_cloud_sync_at)))
                    .size(10.8)
                    .color(p.text_dim),
            );
        }
    });
}

pub fn show_recovery_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.recovery_offer {
        return;
    }
    let mut dismiss = false;
    let mut safe_launch = false;
    let mut analyze = false;
    modal_window("Игра завершилась с ошибкой", p)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Можно запустить сборку без модов или посмотреть разбор краша с вероятным виновником.")
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Play),
                    "Безопасный запуск",
                    Vec2::new(178.0, 32.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.task_busy && app.running_child.is_none(),
                )
                .clicked()
                {
                    safe_launch = true;
                }
                if action_button(
                    ui,
                    Some(Icon::Alert),
                    "Анализ краша",
                    Vec2::new(146.0, 32.0),
                    p.card,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    true,
                )
                .clicked()
                {
                    analyze = true;
                }
                if action_button(
                    ui,
                    None,
                    "Закрыть",
                    Vec2::new(96.0, 32.0),
                    p.surface,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    dismiss = true;
                }
            });
        });
    if safe_launch {
        app.recovery_offer = false;
        app.start_safe_mode(true);
    } else if analyze {
        app.recovery_offer = false;
        app.page = crate::app::Page::Mods;
        app.start_analyze_crash();
    } else if dismiss {
        app.recovery_offer = false;
    }
}

pub fn show_migrate_report_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    let Some(report) = app.migrate_report.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("migrate_report_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_black_alpha(170),
            );
        });

    let mut close = false;
    let mut open_history = false;
    egui::Window::new("migrate_report_win")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 440.0))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.2_f32, p.border_bright))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Отчёт обновления: {}", report.build_id))
                        .font(bold_font(16.0))
                        .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_badge(
                        ui,
                        &format!("{} -> {}", report.from_mc, report.to_mc),
                        p.accent,
                        p.accent_soft,
                    );
                });
            });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                draw_badge(
                    ui,
                    &format!("Обновлено: {}", report.updated.len()),
                    p.success,
                    p.success.gamma_multiply(0.16),
                );
                draw_badge(
                    ui,
                    &format!("Не найдено: {}", report.missing.len()),
                    if report.missing.is_empty() {
                        p.text_dim
                    } else {
                        p.danger
                    },
                    if report.missing.is_empty() {
                        p.card
                    } else {
                        p.danger.gamma_multiply(0.16)
                    },
                );
                if !report.untracked.is_empty() {
                    draw_badge(
                        ui,
                        &format!("Вручную: {}", report.untracked.len()),
                        p.warning,
                        p.warning.gamma_multiply(0.16),
                    );
                }
                if report.snapshot_created {
                    draw_badge(
                        ui,
                        "Создан снэпшот",
                        p.info,
                        p.info.gamma_multiply(0.15),
                    );
                }
            });
            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .max_height(300.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !report.missing.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "Не удалось скачать под {} ({}):",
                                report.to_mc,
                                report.missing.len()
                            ))
                            .font(bold_font(12.5))
                            .color(p.danger),
                        );
                        ui.add_space(4.0);
                        for item in &report.missing {
                            egui::Frame::new()
                                .fill(p.card)
                                .stroke(Stroke::new(1.0_f32, p.danger.gamma_multiply(0.35)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&item.title)
                                                .font(bold_font(12.0))
                                                .color(p.text),
                                        );
                                        if !item.source.is_empty() {
                                            draw_badge(ui, &item.source, p.text_muted, p.surface);
                                        }
                                    });
                                    ui.label(
                                        RichText::new(&item.reason)
                                            .size(11.0)
                                            .color(p.text_muted),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                        ui.add_space(8.0);
                    }

                    if !report.updated.is_empty() {
                        ui.label(
                            RichText::new(format!("Обновлённые моды ({}):", report.updated.len()))
                                .font(bold_font(12.5))
                                .color(p.success),
                        );
                        ui.add_space(4.0);
                        for item in &report.updated {
                            egui::Frame::new()
                                .fill(p.card)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&item.title)
                                                .font(bold_font(12.0))
                                                .color(p.text),
                                        );
                                        if !item.source.is_empty() {
                                            draw_badge(ui, &item.source, p.accent, p.accent_soft);
                                        }
                                    });
                                    ui.label(
                                        RichText::new(format!(
                                            "{} -> {}",
                                            item.old_version, item.new_version
                                        ))
                                        .size(10.5)
                                        .color(p.text_dim),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                        ui.add_space(8.0);
                    }

                    if !report.untracked.is_empty() {
                        ui.label(
                            RichText::new(format!(
                                "Добавлены вручную, не обновлялись ({}):",
                                report.untracked.len()
                            ))
                            .font(bold_font(12.5))
                            .color(p.warning),
                        );
                        ui.add_space(4.0);
                        for fname in &report.untracked {
                            ui.label(
                                RichText::new(format!("• {}", fname))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                        }
                    }

                    if report.missing.is_empty()
                        && report.updated.is_empty()
                        && report.untracked.is_empty()
                    {
                        ui.label(
                            RichText::new(format!(
                                "Версия сборки успешно изменена на {}.",
                                report.to_mc
                            ))
                            .size(12.5)
                            .color(p.text_muted),
                        );
                    }
                });

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    "Закрыть",
                    Vec2::new(112.0, 34.0),
                    p.accent,
                    blend(p.accent, Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    true,
                )
                .clicked()
                {
                    close = true;
                }
                if report.snapshot_created
                    && action_button(
                        ui,
                        Some(Icon::Refresh),
                        "История сборок",
                        Vec2::new(146.0, 34.0),
                        p.card,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        true,
                    )
                    .clicked()
                {
                    open_history = true;
                }
            });
        });

    if close {
        app.migrate_report = None;
    } else if open_history {
        app.migrate_report = None;
        app.open_history_modal();
    }
}

fn draw_sparkline(
    ui: &mut egui::Ui,
    title: &str,
    value_text: &str,
    values: &[f32],
    color: Color32,
    p: &Palette,
) {
    egui::Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(9))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).font(bold_font(11.5)).color(p.text_muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(value_text).font(bold_font(11.5)).color(color));
                });
            });
            ui.add_space(4.0);
            let h = 44.0;
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), h), egui::Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(5), p.surface);
            if values.len() >= 2 {
                let max_v = values
                    .iter()
                    .copied()
                    .fold(1.0_f32, f32::max)
                    .max(1.0);
                let step_x = rect.width() / (values.len() - 1) as f32;
                let pts: Vec<egui::Pos2> = values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| {
                        let x = rect.left() + i as f32 * step_x;
                        let norm = (*v / max_v).clamp(0.0, 1.0);
                        let y = rect.bottom() - 4.0 - norm * (rect.height() - 8.0);
                        egui::Pos2::new(x, y)
                    })
                    .collect();
                ui.painter().add(egui::Shape::line(pts, Stroke::new(1.8_f32, color)));
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Нет данных",
                    egui::FontId::proportional(10.5),
                    p.text_dim,
                );
            }
        });
}

pub fn show_monitor_report_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    let Some(report) = app.monitor_report.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("monitor_report_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter().rect_filled(
                screen,
                CornerRadius::ZERO,
                Color32::from_black_alpha(175),
            );
        });

    let mut close = false;
    let mut triggered_action: Option<(crate::core::milwhy_api::MonitorAction, String)> = None;
    egui::Window::new("monitor_report_win")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(640.0, 560.0))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.2_f32, p.border_bright))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Мониторинг: {}", report.build_id))
                        .font(bold_font(16.0))
                        .color(p.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    draw_badge(
                        ui,
                        &format!("{} сек", report.duration_secs),
                        p.accent,
                        p.accent_soft,
                    );
                    draw_badge(ui, &report.mc_version, p.text_muted, p.card);
                });
            });
            ui.add_space(10.0);

            let cpu_vals: Vec<f32> = report.samples.iter().map(|s| s.cpu_pct).collect();
            let ram_vals: Vec<f32> = report.samples.iter().map(|s| s.ram_mb).collect();
            let fps_vals: Vec<f32> = report.samples.iter().filter_map(|s| s.fps).collect();

            ui.columns(3, |cols| {
                draw_sparkline(
                    &mut cols[0],
                    "CPU",
                    &format!("ср {:.0}% / пик {:.0}%", report.avg_cpu, report.peak_cpu),
                    &cpu_vals,
                    p.warning,
                    p,
                );
                draw_sparkline(
                    &mut cols[1],
                    "RAM",
                    &format!("ср {:.0} / пик {:.0} MB", report.avg_ram_mb, report.peak_ram_mb),
                    &ram_vals,
                    p.info,
                    p,
                );
                let fps_txt = match (report.avg_fps, report.min_fps) {
                    (Some(a), Some(m)) => format!("ср {:.0} / мин {:.0}", a, m),
                    _ => "нет в логе".to_string(),
                };
                draw_sparkline(&mut cols[2], "FPS", &fps_txt, &fps_vals, p.success, p);
            });

            ui.add_space(8.0);
            if report.lag_warnings > 0 {
                draw_badge(
                    ui,
                    &format!("Предупреждений о лагах: {}", report.lag_warnings),
                    p.warning,
                    p.warning.gamma_multiply(0.16),
                );
                ui.add_space(6.0);
            }

            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Анализ ИИ (Milwhy AI)")
                            .font(bold_font(13.0))
                            .color(p.accent),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(240.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if report.ai_loading {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("ИИ сканирует логи и метрики сессии...")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                });
                            } else if let Some(err) = &report.ai_error {
                                ui.label(
                                    RichText::new(err)
                                        .size(12.0)
                                        .color(p.danger),
                                );
                            } else {
                                ui.label(
                                    RichText::new(&report.ai_text)
                                        .size(12.0)
                                        .color(p.text),
                                );
                            }
                        });
                });

            if !report.ai_loading && report.ai_error.is_none() && !report.ai_actions.is_empty() {
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Умные действия (Milwhy AI):")
                        .font(bold_font(12.0))
                        .color(p.text_muted),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for act in &report.ai_actions {
                        let w = (act.label.chars().count() as f32 * 7.2 + 46.0).clamp(120.0, 290.0);
                        let ic = match act.kind.as_str() {
                            "disable_mod" | "safe_mode" => Icon::Close,
                            "set_java" | "set_memory" | "set_jvm_preset" => Icon::Sliders,
                            "fix_conflicts" | "audit_mods" => Icon::Refresh,
                            "open_mods_folder" => Icon::Folder,
                            _ => Icon::Bolt,
                        };
                        let resp = action_button(
                            ui,
                            Some(ic),
                            &act.label,
                            Vec2::new(w, 32.0),
                            p.card,
                            p.accent_deep,
                            p.accent,
                            Some(p.accent.gamma_multiply(0.5)),
                            true,
                        );
                        let resp = if !act.reason.trim().is_empty() {
                            resp.on_hover_text(&act.reason)
                        } else {
                            resp
                        };
                        if resp.clicked() {
                            triggered_action = Some((act.clone(), report.build_id.clone()));
                        }
                    }
                });
            }

            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    "Закрыть",
                    Vec2::new(118.0, 34.0),
                    p.accent,
                    blend(p.accent, Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    true,
                )
                .clicked()
                {
                    close = true;
                }
                if app.has_ai_chat_access()
                    && !report.ai_loading
                    && report.ai_error.is_none()
                    && action_button(
                        ui,
                        Some(Icon::Sparkles),
                        "Открыть в чате ИИ",
                        Vec2::new(172.0, 34.0),
                        p.card,
                        p.card_hover,
                        p.accent,
                        Some(p.accent.gamma_multiply(0.55)),
                        true,
                    )
                    .clicked()
                {
                    close = true;
                    app.page = crate::app::Page::AiChat;
                }
            });
        });

    if let Some((act, bid)) = triggered_action {
        app.apply_monitor_action(&act, &bid);
    }
    if close {
        app.monitor_report = None;
    }
}

pub fn mods_health_card(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Здоровье модов").font(bold_font(14.0)).color(p.text));
            if action_button(
                ui,
                Some(Icon::Check),
                "Проверить",
                Vec2::new(104.0, 28.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.mods_tool_busy,
            )
            .clicked()
            {
                app.start_mod_audit();
            }
            if action_button(
                ui,
                Some(Icon::Refresh),
                "Проверить обновления",
                Vec2::new(178.0, 28.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.mods_tool_busy,
            )
            .clicked()
            {
                app.start_check_mod_updates();
            }
            if action_button(
                ui,
                Some(Icon::Download),
                "Обновить всё",
                Vec2::new(124.0, 28.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !app.mods_tool_busy,
            )
            .clicked()
            {
                app.start_update_all_mods();
            }
            if action_button(
                ui,
                Some(Icon::Alert),
                "Анализ краша",
                Vec2::new(122.0, 28.0),
                p.card,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                true,
            )
            .clicked()
            {
                app.start_analyze_crash();
            }
            if app.safe_mode_active {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Вернуть моды",
                    Vec2::new(126.0, 28.0),
                    p.card,
                    p.card_hover,
                    p.success,
                    Some(p.success.gamma_multiply(0.5)),
                    true,
                )
                .clicked()
                {
                    app.restore_safe_mode();
                }
            } else if action_button(
                ui,
                Some(Icon::Play),
                "Безопасный запуск",
                Vec2::new(162.0, 28.0),
                p.card,
                p.card_hover,
                p.warning,
                Some(p.warning.gamma_multiply(0.5)),
                app.running_child.is_none() && !app.task_busy,
            )
            .clicked()
            {
                app.start_safe_mode(true);
            }
            if app.mods_tool_busy {
                ui.spinner();
            }
        });
        if app.safe_mode_active {
            ui.label(
                RichText::new("Активен безопасный режим: все моды временно отключены")
                    .size(11.5)
                    .color(p.warning),
            );
        }
        if let Some(report) = app.mod_audit.clone() {
            ui.add_space(6.0);
            if report.is_clean() {
                ui.label(
                    RichText::new(format!(
                        "Проверено модов: {}. Всё исправлено, проблем не найдено",
                        report.checked
                    ))
                    .size(11.5)
                    .color(p.success),
                );
            } else {
                ui.label(
                    RichText::new(format!(
                        "Проверено модов: {} | дубликатов: {}, несовместимых: {}, без зависимостей: {}, повреждённых: {}",
                        report.checked,
                        report.duplicates,
                        report.incompatible,
                        report.missing_dependencies,
                        report.corrupt
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            }
            if report.missing_dependencies > 0 {
                if action_button(
                    ui,
                    Some(Icon::Download),
                    "Установить зависимости",
                    Vec2::new(186.0, 28.0),
                    p.accent,
                    blend(p.accent, egui::Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.mods_tool_busy,
                )
                .clicked()
                {
                    app.start_install_missing_deps();
                }
            }
            for issue in report.issues.iter().take(8) {
                ui.label(
                    RichText::new(format!(
                        "[{}] {}: {}",
                        kind_label(&issue.kind),
                        issue.title,
                        issue.detail
                    ))
                    .size(11.0)
                    .color(if issue.severity == "error" { p.danger } else { p.warning }),
                );
            }
            if report.issues.len() > 8 {
                ui.label(
                    RichText::new(format!("... и ещё {} проблем", report.issues.len() - 8))
                        .size(11.0)
                        .color(p.text_dim),
                );
            }
        }
        if let Some(check) = app.mod_update_check.clone() {
            ui.add_space(6.0);
            if check.updates.is_empty() {
                let text = if check.checked == 0 {
                    "Нет модов, установленных через лаунчер: проверять обновления нечего"
                        .to_string()
                } else {
                    format!("Проверено модов: {}, обновлений нет", check.checked)
                };
                ui.label(RichText::new(text).size(11.5).color(p.success));
            } else {
                ui.label(
                    RichText::new(format!("Доступно обновлений: {}", check.updates.len()))
                        .font(bold_font(12.5))
                        .color(p.text),
                );
                for u in &check.updates {
                    ui.label(
                        RichText::new(format!(
                            "{}: {} -> {}",
                            u.entry.title, u.entry.filename, u.latest_version_number
                        ))
                        .size(11.0)
                        .color(p.text_muted),
                    );
                }
            }
            for e in check.errors.iter().take(4) {
                ui.label(RichText::new(format!("! {}", e)).size(11.0).color(p.warning));
            }
        }
        if let Some(crash) = app.mod_crash.clone() {
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!(
                    "Анализ краша{}: {}",
                    crash
                        .report_file
                        .as_ref()
                        .map(|f| format!(" ({})", f))
                        .unwrap_or_default(),
                    crash.summary
                ))
                .size(12.0)
                .color(if crash.culprit.is_some() || crash.out_of_memory { p.warning } else { p.text_muted }),
            );
            for r in crash.reasons.iter().take(5) {
                ui.label(RichText::new(format!("- {}", r)).size(11.0).color(p.text_muted));
            }
            ui.label(RichText::new(format!("Рекомендация: {}", crash.recommendation)).size(11.5).color(p.text));
            if let Some(file) = crash.culprit_file.clone() {
                if action_button(
                    ui,
                    Some(Icon::Close),
                    "Отключить виновника",
                    Vec2::new(176.0, 28.0),
                    p.card,
                    p.danger.gamma_multiply(0.22),
                    p.danger,
                    Some(p.danger.gamma_multiply(0.45)),
                    true,
                )
                .clicked()
                {
                    match mod_health::disable_culprit_mod(&app.active_instance_dir(), &file) {
                        Ok(()) => {
                            app.toast("Подозрительный мод отключён", ToastKind::Info);
                            app.refresh_mods_cache();
                            app.start_analyze_crash();
                        }
                        Err(e) => app.toast(e, ToastKind::Error),
                    }
                }
            }
        }
    });
    ui.add_space(10.0);
}

pub fn friends_extras(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    // Favorites (available without an account)
    ui.add_space(14.0);
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Избранные серверы")
                    .font(bold_font(14.0))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Проверить пинг",
                    Vec2::new(134.0, 28.0),
                    p.card,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    !app.server_ping_busy && !app.cfg.favorite_servers.is_empty(),
                )
                .clicked()
                {
                    app.start_ping_favorites();
                }
                if app.server_ping_busy {
                    ui.spinner();
                }
            });
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            styled_input(ui, &mut app.fav_name, 140.0, false, p);
            styled_input(ui, &mut app.fav_host, 230.0, false, p);
            let mc = app.active_mc_version();
            styled_input(ui, &mut app.fav_mc, 94.0, false, p);
            let _ = mc;
            if action_button(
                ui,
                Some(Icon::Plus),
                "Добавить",
                Vec2::new(112.0, 30.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                true,
            )
            .clicked()
            {
                let (clean_host, port) = match app.fav_host.trim().rsplit_once(':') {
                    Some((h, ps)) if !h.trim().is_empty() => {
                        (h.trim().to_string(), ps.trim().parse::<u16>().unwrap_or(25565))
                    }
                    _ => (app.fav_host.trim().to_string(), 25565),
                };
                let mc_val = if app.fav_mc.trim().is_empty() {
                    app.active_mc_version()
                } else {
                    app.fav_mc.trim().to_string()
                };
                match servers::add_favorite(
                    &mut app.cfg,
                    &app.fav_name,
                    &clean_host,
                    port,
                    &mc_val,
                ) {
                    Ok(()) => {
                        app.save_cfg();
                        app.fav_name.clear();
                        app.fav_host.clear();
                        app.fav_mc.clear();
                        app.toast("Сервер добавлен в избранное", ToastKind::Success);
                        app.start_ping_favorites();
                    }
                    Err(e) => app.toast(e, ToastKind::Error),
                }
            }
        });
        ui.label(
            RichText::new("Название, адрес, версия MC")
                .size(10.5)
                .color(p.text_dim),
        );
        let favs = app.cfg.favorite_servers.clone();
        if favs.is_empty() {
            ui.add_space(4.0);
            ui.label(
                RichText::new(
                    "Добавьте любимые серверы, чтобы видеть онлайн и подключаться в один клик",
                )
                .size(11.5)
                .color(p.text_dim),
            );
        } else {
            ui.add_space(6.0);
            let friends = app.milwhy_friends.friends.clone();
            if !friends.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Пригласить друга:")
                            .size(11.0)
                            .color(p.text_dim),
                    );
                    let selected_name = app
                        .invite_friend_id
                        .and_then(|id| {
                            friends
                                .iter()
                                .find(|f| f.id == id)
                                .map(|f| f.username.clone())
                        })
                        .unwrap_or_else(|| "выберите друга".to_string());
                    egui::ComboBox::from_id_salt("fav_invite_friend")
                        .selected_text(selected_name)
                        .show_ui(ui, |ui| {
                            for f in &friends {
                                ui.selectable_value(
                                    &mut app.invite_friend_id,
                                    Some(f.id),
                                    &f.username,
                                );
                            }
                        });
                });
            }
            let mut to_remove: Option<(String, u16)> = None;
            let mut to_connect: Option<(String, u16, String)> = None;
            let mut to_invite: Option<(i64, String, u16, String, String)> = None;
            for fav in &favs {
                let status = app
                    .server_statuses
                    .iter()
                    .find(|s| s.host.eq_ignore_ascii_case(&fav.host) && s.port == fav.port);
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        fav.display_name(),
                                        fav.address()
                                    ))
                                    .font(bold_font(12.5))
                                    .color(p.text),
                                );
                                let detail = match status {
                                    Some(st) if st.online => format!(
                                        "Онлайн: {}/{} | {} | {} мс{}",
                                        st.players_online,
                                        st.players_max,
                                        if st.version.is_empty() {
                                            "?"
                                        } else {
                                            &st.version
                                        },
                                        st.ping_ms,
                                        if st.motd.is_empty() {
                                            String::new()
                                        } else {
                                            format!(" | {}", st.motd)
                                        }
                                    ),
                                    Some(_) => "Не отвечает".to_string(),
                                    None => format!(
                                        "MC {}",
                                        if fav.mc_version.is_empty() {
                                            "?"
                                        } else {
                                            &fav.mc_version
                                        }
                                    ),
                                };
                                ui.label(RichText::new(detail).size(10.8).color(match status {
                                    Some(st) if st.online => p.success,
                                    Some(_) => p.text_dim,
                                    None => p.text_muted,
                                }));
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if action_button(
                                        ui,
                                        Some(Icon::Trash),
                                        "",
                                        Vec2::new(34.0, 28.0),
                                        p.card,
                                        p.danger.gamma_multiply(0.22),
                                        p.danger,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        to_remove = Some((fav.host.clone(), fav.port));
                                    }
                                    if let Some(fid) = app.invite_friend_id {
                                        if action_button(
                                            ui,
                                            Some(Icon::Milwhy),
                                            "Пригласить",
                                            Vec2::new(108.0, 28.0),
                                            p.card,
                                            p.card_hover,
                                            p.text,
                                            Some(p.border_bright),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            let mc = if fav.mc_version.is_empty() {
                                                app.active_mc_version()
                                            } else {
                                                fav.mc_version.clone()
                                            };
                                            to_invite = Some((
                                                fid,
                                                fav.host.clone(),
                                                fav.port,
                                                fav.name.clone(),
                                                mc,
                                            ));
                                        }
                                    }
                                    if action_button(
                                        ui,
                                        Some(Icon::Play),
                                        "Подключиться",
                                        Vec2::new(130.0, 28.0),
                                        p.accent,
                                        blend(p.accent, egui::Color32::WHITE, 0.14),
                                        p.accent_text,
                                        None,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        let mc = if fav.mc_version.is_empty() {
                                            app.active_mc_version()
                                        } else {
                                            fav.mc_version.clone()
                                        };
                                        to_connect = Some((fav.host.clone(), fav.port, mc));
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
            if let Some((h, port)) = to_remove {
                if servers::remove_favorite(&mut app.cfg, &h, port) {
                    app.save_cfg();
                    app.server_statuses
                        .retain(|s| !(s.host.eq_ignore_ascii_case(&h) && s.port == port));
                }
            }
            if let Some((fid, host, port, name, mc)) = to_invite {
                app.start_send_server_invite(fid, host, port, name, mc);
            }
            if let Some((host, port, mc)) = to_connect {
                app.connect_to_friend(host, port, mc);
            }
        }
    });

    if app.milwhy_access_token.is_some() {
        // Server invites
        ui.add_space(14.0);
        draw_card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let incoming = app.server_invites.incoming.len();
                let outgoing = app.server_invites.outgoing.len();
                ui.label(
                    RichText::new(format!("Приглашения на серверы ({})", incoming))
                        .font(bold_font(14.0))
                        .color(p.text),
                );
                if outgoing > 0 {
                    ui.label(
                        RichText::new(format!("отправлено: {}", outgoing))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        Some(Icon::Refresh),
                        "Обновить",
                        Vec2::new(108.0, 28.0),
                        p.card,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        !app.invites_busy,
                    )
                    .clicked()
                    {
                        app.refresh_server_invites();
                    }
                });
            });
            let incoming = app.server_invites.incoming.clone();
            let outgoing = app.server_invites.outgoing.clone();
            let mut connect: Option<(String, u16, String)> = None;
            let mut delete_id: Option<i64> = None;
            if incoming.is_empty() && outgoing.is_empty() && !app.invites_busy {
                ui.label(
                    RichText::new("Приглашений пока нет")
                        .size(11.5)
                        .color(p.text_dim),
                );
            }
            for inv in &incoming {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(&inv.sender_username)
                                            .font(bold_font(12.2))
                                            .color(p.text),
                                    );
                                    if inv.sender_is_owner || inv.sender_has_plus {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "зовёт на {} ({}:{})",
                                            if inv.name.trim().is_empty() {
                                                "сервер"
                                            } else {
                                                inv.name.trim()
                                            },
                                            inv.host,
                                            inv.port
                                        ))
                                        .font(bold_font(12.2))
                                        .color(p.text),
                                    );
                                });
                                ui.label(
                                    RichText::new(format!("MC {}", inv.mc_version))
                                        .size(10.8)
                                        .color(p.text_dim),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if action_button(
                                        ui,
                                        Some(Icon::Close),
                                        "Удалить",
                                        Vec2::new(94.0, 28.0),
                                        p.card,
                                        p.danger.gamma_multiply(0.22),
                                        p.danger,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        delete_id = Some(inv.id);
                                    }
                                    if action_button(
                                        ui,
                                        Some(Icon::Play),
                                        "Подключиться",
                                        Vec2::new(130.0, 28.0),
                                        p.accent,
                                        blend(p.accent, egui::Color32::WHITE, 0.14),
                                        p.accent_text,
                                        None,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        connect = Some((
                                            inv.host.clone(),
                                            inv.port,
                                            inv.mc_version.clone(),
                                        ));
                                    }
                                },
                            );
                        });
                    });
                ui.add_space(4.0);
            }
            for inv in &outgoing {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Вы пригласили {}", inv.target_username))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                    if inv.target_is_owner || inv.target_has_plus {
                        crate::ui::draw_plus_badge(ui);
                    }
                    ui.label(
                        RichText::new(format!("на {}:{}", inv.host, inv.port))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(
                            ui,
                            Some(Icon::Close),
                            "Отменить",
                            Vec2::new(96.0, 24.0),
                            p.card,
                            p.danger.gamma_multiply(0.22),
                            p.danger,
                            Some(p.border),
                            true,
                        )
                        .clicked()
                        {
                            delete_id = Some(inv.id);
                        }
                    });
                });
            }
            if let Some(id) = delete_id {
                app.start_delete_server_invite(id);
            }
            if let Some((host, port, mc)) = connect {
                app.connect_to_friend(host, port, mc);
            }
        });
    }
}
