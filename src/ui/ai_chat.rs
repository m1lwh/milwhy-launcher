use crate::app::MilwhyApp;
use crate::i18n::Strings;
use crate::theme::{action_button, blend, bold_font, draw_badge, draw_card_frame, styled_input, Palette};
use crate::ui::icons::Icon;
use egui::{CornerRadius, RichText, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, _s: &Strings) {
    if !app.has_ai_chat_access() {
        draw_card_frame(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Чат с ИИ (Milwhy AI)")
                    .font(bold_font(16.0))
                    .color(p.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Эта вкладка доступна только с подпиской Plus.")
                    .size(12.5)
                    .color(p.text_muted),
            );
            ui.add_space(12.0);
            if action_button(
                ui,
                Some(Icon::Globe),
                "Открыть сайт",
                Vec2::new(146.0, 34.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                true,
            )
            .clicked()
            {
                crate::core::ely::open_browser_url("https://milwhy.lol/");
            }
        });
        return;
    }

    let mut select_id: Option<String> = None;
    let mut create_new = false;
    let mut delete_id: Option<String> = None;
    let mut send_msg: Option<String> = None;
    let mut run_action: Option<(crate::core::milwhy_api::MonitorAction, String)> = None;

    let total_w = ui.available_width();
    let list_w = 240.0_f32.min(total_w * 0.34);

    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(list_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if action_button(
                        ui,
                        Some(Icon::Plus),
                        "Новый чат",
                        Vec2::new(ui.available_width(), 34.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        create_new = true;
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!("Чаты ({})", app.ai_chats.len()))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical()
                        .id_salt("ai_chat_threads")
                        .max_height(460.0)
                        .show(ui, |ui| {
                            if app.ai_chats.is_empty() {
                                ui.label(
                                    RichText::new("Пока нет сохранённых чатов")
                                        .size(11.5)
                                        .color(p.text_dim),
                                );
                            }
                            for th in &app.ai_chats {
                                let is_active = app.ai_active_chat_id.as_deref() == Some(th.id.as_str());
                                egui::Frame::new()
                                    .fill(if is_active { p.accent_deep } else { p.surface })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_active { p.accent } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let title_btn = ui.add(
                                                egui::Label::new(
                                                    RichText::new(&th.title)
                                                        .font(bold_font(12.0))
                                                        .color(if is_active { p.text } else { p.text_muted }),
                                                )
                                                .truncate()
                                                .sense(egui::Sense::click()),
                                            );
                                            if title_btn.clicked() {
                                                select_id = Some(th.id.clone());
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Label::new(
                                                                RichText::new("×")
                                                                    .size(13.0)
                                                                    .color(p.text_dim),
                                                            )
                                                            .sense(egui::Sense::click()),
                                                        )
                                                        .on_hover_text("Удалить чат")
                                                        .clicked()
                                                    {
                                                        delete_id = Some(th.id.clone());
                                                    }
                                                },
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            if th.kind == "monitor" {
                                                draw_badge(ui, "МОНИТОРИНГ", p.info, p.info.gamma_multiply(0.15));
                                            } else {
                                                draw_badge(ui, "ЧАТ", p.text_dim, p.card);
                                            }
                                            if !th.mc_version.is_empty() {
                                                ui.label(
                                                    RichText::new(&th.mc_version)
                                                        .size(10.0)
                                                        .color(p.text_dim),
                                                );
                                            }
                                        });
                                    });
                                ui.add_space(5.0);
                            }
                        });
                });
            },
        );

        ui.add_space(10.0);

        ui.allocate_ui_with_layout(
            Vec2::new((ui.available_width()).max(260.0), ui.available_height()),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let active_thread = app
                        .ai_active_chat_id
                        .as_deref()
                        .and_then(|id| app.ai_chats.iter().find(|c| c.id == id))
                        .cloned();

                    ui.horizontal(|ui| {
                        let header_title = active_thread
                            .as_ref()
                            .map(|t| t.title.as_str())
                            .unwrap_or("Новый чат с Milwhy AI");
                        ui.label(
                            RichText::new(header_title)
                                .font(bold_font(14.5))
                                .color(p.text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            draw_badge(ui, "Milwhy AI", p.accent, p.accent_soft);
                            if let Some(ref u) = app.milwhy_user {
                                if u.is_owner {
                                    draw_badge(ui, "OWNER ∞", p.success, p.success.gamma_multiply(0.15));
                                } else if u.plus_lifetime || u.plus_ai_unlimited {
                                    draw_badge(ui, "∞ безлимит", p.success, p.success.gamma_multiply(0.15));
                                } else {
                                    let lim = if u.plus_ai_limit > 0 {
                                        u.plus_ai_limit
                                    } else if u.plus_tier == "year" {
                                        500
                                    } else {
                                        100
                                    };
                                    draw_badge(
                                        ui,
                                        &format!("{}/{} в нед.", u.plus_ai_used, lim),
                                        p.info,
                                        p.info.gamma_multiply(0.15),
                                    );
                                }
                            }
                        });
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let msg_h = (ui.available_height() - 62.0).max(200.0);
                    egui::ScrollArea::vertical()
                        .id_salt("ai_chat_messages")
                        .stick_to_bottom(true)
                        .max_height(msg_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let msgs = active_thread
                                .as_ref()
                                .map(|t| t.messages.as_slice())
                                .unwrap_or(&[]);
                            if msgs.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "Задайте вопрос о Minecraft, сборке, модах, FPS или крашах. Если ничего не писать, этот чат не сохранится.",
                                    )
                                    .size(12.0)
                                    .color(p.text_dim),
                                );
                            }
                            for m in msgs {
                                let is_user = m.role == "user";
                                egui::Frame::new()
                                    .fill(if is_user { p.accent_deep } else { p.surface })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if is_user {
                                            p.accent.gamma_multiply(0.45)
                                        } else {
                                            p.border
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(12, 9))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(if is_user { "Вы" } else { "Milwhy AI" })
                                                .font(bold_font(10.5))
                                                .color(if is_user { p.accent } else { p.text_muted }),
                                        );
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(&m.text)
                                                .size(12.0)
                                                .color(p.text),
                                        );
                                    });
                                ui.add_space(6.0);
                            }
                            if app.ai_chat_busy {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new("Milwhy AI думает...")
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                });
                            }
                            if let Some(ref th) = active_thread {
                                if !th.actions.is_empty() {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new("Действия от Milwhy AI:")
                                            .font(bold_font(11.0))
                                            .color(p.text_muted),
                                    );
                                    ui.add_space(3.0);
                                    ui.horizontal_wrapped(|ui| {
                                        for act in &th.actions {
                                            let w = (act.label.chars().count() as f32 * 7.2 + 44.0)
                                                .clamp(118.0, 280.0);
                                            let resp = action_button(
                                                ui,
                                                Some(Icon::Bolt),
                                                &act.label,
                                                Vec2::new(w, 30.0),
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
                                                run_action = Some((act.clone(), th.build_id.clone()));
                                            }
                                        }
                                    });
                                }
                            }
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let iw = (ui.available_width() - 122.0).max(160.0);
                        let resp = styled_input(ui, &mut app.ai_chat_input, iw, false, p);
                        let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let clicked = action_button(
                            ui,
                            Some(Icon::Play),
                            "Отправить",
                            Vec2::new(108.0, 34.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            !app.ai_chat_busy && !app.ai_chat_input.trim().is_empty(),
                        )
                        .clicked();
                        if (clicked || enter) && !app.ai_chat_busy && !app.ai_chat_input.trim().is_empty() {
                            send_msg = Some(app.ai_chat_input.trim().to_string());
                        }
                    });
                });
            },
        );
    });

    if create_new {
        app.ai_active_chat_id = None;
        app.ai_chat_input.clear();
    }
    if let Some(id) = select_id {
        app.ai_active_chat_id = Some(id);
    }
    if let Some(id) = delete_id {
        app.delete_ai_chat(&id);
    }
    if let Some((act, bid)) = run_action {
        app.apply_monitor_action(&act, &bid);
    }
    if let Some(text) = send_msg {
        app.send_ai_chat(text);
    }
}
