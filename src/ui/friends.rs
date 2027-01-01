use crate::app::MilwhyApp;
use crate::i18n::Strings;
use crate::models::account::AccountType;
use crate::theme::{
    action_button, blend, bold_font, draw_card_frame, icon_button, styled_input, toggle_row,
    Palette,
};
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, _s: &Strings) {
    if app.milwhy_access_token.is_some() {
        let need_poll = app
            .milwhy_friends_last_poll
            .map(|t| t.elapsed().as_secs() >= 12)
            .unwrap_or(true);
        if need_poll && !app.milwhy_friends_busy {
            app.refresh_milwhy_friends();
        }
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(4.0);

            if let Some(m_user) = app.milwhy_user.clone() {
                app.request_skin_with_url(&m_user.username, m_user.skin_url.clone());
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        crate::ui::draw_account_avatar(
                            ui,
                            app,
                            &m_user.username,
                            AccountType::Milwhy,
                            40.0,
                            p,
                        );
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new(&m_user.username)
                                    .font(bold_font(15.0))
                                    .color(p.text),
                            );
                            ui.label(
                                egui::RichText::new(&m_user.uuid)
                                    .size(10.0)
                                    .color(p.text_dim),
                            );
                        });
                        ui.add_space(12.0);
                        if action_button(
                            ui,
                            Some(Icon::Refresh),
                            "Обновить",
                            Vec2::new(108.0, 32.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.milwhy_friends_busy,
                        )
                        .clicked()
                        {
                            app.refresh_milwhy_friends();
                        }
                        if action_button(
                            ui,
                            Some(Icon::Close),
                            "Выйти",
                            Vec2::new(88.0, 32.0),
                            p.surface,
                            p.danger.gamma_multiply(0.22),
                            p.danger,
                            Some(p.danger.gamma_multiply(0.4)),
                            true,
                        )
                        .clicked()
                        {
                            app.start_milwhy_logout();
                        }
                    });

                    ui.add_space(12.0);
                    if toggle_row(
                        ui,
                        &mut app.cfg.milwhy_share_server,
                        "Показывать друзьям сервер, на котором вы играете",
                        p,
                    ) {
                        app.save_cfg();
                        app.push_milwhy_presence();
                    }
                    if app.cfg.milwhy_share_server {
                        if let Some((ref host, port)) = app.active_server {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(format!("Текущий сервер: {}:{}", host, port))
                                    .size(11.5)
                                    .color(p.success),
                            );
                        }
                    }
                });

                ui.add_space(14.0);

                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new("Добавить друга")
                            .font(bold_font(14.0))
                            .color(p.text),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let iw = (ui.available_width() - 142.0).max(160.0);
                        styled_input(ui, &mut app.milwhy_friend_input, iw, false, p);
                        if action_button(
                            ui,
                            Some(Icon::Plus),
                            "Добавить",
                            Vec2::new(126.0, 36.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            true,
                        )
                        .clicked()
                        {
                            let nick = app.milwhy_friend_input.clone();
                            app.start_milwhy_friend_request(nick);
                        }
                    });
                });

                let incoming = app.milwhy_friends.incoming.clone();
                let outgoing = app.milwhy_friends.outgoing.clone();
                let friends = app.milwhy_friends.friends.clone();

                let mut accept_id: Option<i64> = None;
                let mut reject_id: Option<i64> = None;
                let mut del_friend_id: Option<i64> = None;
                let mut connect_target: Option<(String, u16, String)> = None;

                if !incoming.is_empty() {
                    ui.add_space(14.0);
                    draw_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(format!("Входящие заявки ({})", incoming.len()))
                                .font(bold_font(13.5))
                                .color(p.warning),
                        );
                        ui.add_space(8.0);
                        for req in incoming {
                            egui::Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(egui::Margin::symmetric(12, 9))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&req.username)
                                                .font(bold_font(13.0))
                                                .color(p.text),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Close),
                                                    "Отклонить",
                                                    Vec2::new(102.0, 28.0),
                                                    p.card,
                                                    p.danger.gamma_multiply(0.18),
                                                    p.danger,
                                                    Some(p.border),
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    reject_id = Some(req.id);
                                                }
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Check),
                                                    "Принять",
                                                    Vec2::new(92.0, 28.0),
                                                    p.accent,
                                                    blend(p.accent, egui::Color32::WHITE, 0.14),
                                                    p.accent_text,
                                                    None,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    accept_id = Some(req.id);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
                }

                if !outgoing.is_empty() {
                    ui.add_space(14.0);
                    draw_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            egui::RichText::new(format!("Исходящие заявки ({})", outgoing.len()))
                                .font(bold_font(13.5))
                                .color(p.text_muted),
                        );
                        ui.add_space(8.0);
                        for req in outgoing {
                            egui::Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&req.username)
                                                .size(12.5)
                                                .color(p.text_muted),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    Icon::Close,
                                                    26.0,
                                                    p,
                                                    p.danger,
                                                    p.card,
                                                    p.danger.gamma_multiply(0.18),
                                                    "Отменить заявку",
                                                )
                                                .clicked()
                                                {
                                                    reject_id = Some(req.id);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(5.0);
                        }
                    });
                }

                ui.add_space(14.0);
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(format!("Друзья ({})", friends.len()))
                            .font(bold_font(14.5))
                            .color(p.text),
                    );
                    ui.add_space(8.0);

                    if friends.is_empty() {
                        ui.label(
                            egui::RichText::new("Список друзей пока пуст")
                                .size(12.5)
                                .color(p.text_dim),
                        );
                    } else {
                        for fr in friends {
                            let st = fr.presence.status.as_str();
                            let (status_txt, status_col) = match st {
                                "in_game" => ("Играет", p.success),
                                "online" => ("В сети", p.info),
                                _ => ("Не в сети", p.text_dim),
                            };
                            let can_join = st == "in_game"
                                && fr.presence.is_public_server
                                && fr
                                    .presence
                                    .server_host
                                    .as_deref()
                                    .map(|h| !h.is_empty())
                                    .unwrap_or(false);
                            egui::Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.border))
                                .corner_radius(CornerRadius::same(10))
                                .inner_margin(egui::Margin::symmetric(14, 11))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (dr, _) = ui.allocate_exact_size(
                                            Vec2::splat(12.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().circle_filled(dr.center(), 4.5, status_col);
                                        app.request_skin_with_url(
                                            &fr.username,
                                            fr.skin_url.clone(),
                                        );
                                        crate::ui::draw_account_avatar(
                                            ui,
                                            app,
                                            &fr.username,
                                            AccountType::Milwhy,
                                            30.0,
                                            p,
                                        );
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&fr.username)
                                                        .font(bold_font(13.5))
                                                        .color(p.text),
                                                );
                                                ui.label(
                                                    egui::RichText::new(status_txt)
                                                        .size(11.5)
                                                        .color(status_col),
                                                );
                                            });
                                            if can_join {
                                                let host =
                                                    fr.presence.server_host.as_deref().unwrap_or("");
                                                let port = fr.presence.server_port.unwrap_or(25565);
                                                let sname = fr
                                                    .presence
                                                    .server_name
                                                    .as_deref()
                                                    .unwrap_or(host);
                                                let mc = fr
                                                    .presence
                                                    .mc_version
                                                    .as_deref()
                                                    .unwrap_or("?");
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "{} ({}:{})  |  MC {}",
                                                        sname, host, port, mc
                                                    ))
                                                    .size(11.5)
                                                    .color(p.text_muted),
                                                );
                                            } else if st == "in_game" {
                                                if let Some(mc) = fr
                                                    .presence
                                                    .mc_version
                                                    .as_deref()
                                                    .filter(|m| !m.is_empty())
                                                {
                                                    ui.label(
                                                        egui::RichText::new(format!("Версия: {}", mc))
                                                            .size(11.5)
                                                            .color(p.text_muted),
                                                    );
                                                }
                                            }
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if icon_button(
                                                    ui,
                                                    Icon::Trash,
                                                    30.0,
                                                    p,
                                                    p.danger,
                                                    p.card,
                                                    p.danger.gamma_multiply(0.18),
                                                    "Удалить друга",
                                                )
                                                .clicked()
                                                {
                                                    del_friend_id = Some(fr.id);
                                                }
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Play),
                                                    "Подключиться",
                                                    Vec2::new(132.0, 30.0),
                                                    if can_join { p.accent } else { p.card },
                                                    blend(p.accent, egui::Color32::WHITE, 0.14),
                                                    if can_join {
                                                        p.accent_text
                                                    } else {
                                                        p.text_dim
                                                    },
                                                    if can_join {
                                                        None
                                                    } else {
                                                        Some(p.border)
                                                    },
                                                    can_join,
                                                )
                                                .clicked()
                                                {
                                                    if let Some(host) =
                                                        fr.presence.server_host.clone()
                                                    {
                                                        connect_target = Some((
                                                            host,
                                                            fr.presence
                                                                .server_port
                                                                .unwrap_or(25565),
                                                            fr.presence
                                                                .mc_version
                                                                .clone()
                                                                .unwrap_or_default(),
                                                        ));
                                                    }
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    }
                });

                if let Some(rid) = accept_id {
                    app.start_milwhy_friend_accept(rid);
                }
                if let Some(rid) = reject_id {
                    app.start_milwhy_friend_reject(rid);
                }
                if let Some(fid) = del_friend_id {
                    app.start_milwhy_friend_delete(fid);
                }
                if let Some((host, port, mc)) = connect_target {
                    app.connect_to_friend(host, port, mc);
                }
            } else if app.milwhy_session_restoring {
                let acc_name = app
                    .accounts
                    .accounts
                    .iter()
                    .find(|a| a.account_type == AccountType::Milwhy)
                    .map(|a| a.username.as_str())
                    .unwrap_or("Milwhy Launcher");
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("Подключение к аккаунту {}...", acc_name))
                                .font(bold_font(14.0))
                                .color(p.text),
                        );
                    });
                });
            } else {
                if app.milwhy_username_input.is_empty() {
                    if let Some(name) = app
                        .accounts
                        .accounts
                        .iter()
                        .find(|a| a.account_type == AccountType::Milwhy)
                        .map(|a| a.username.clone())
                    {
                        app.milwhy_username_input = name;
                    }
                }
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            ir,
                            CornerRadius::same(9),
                            p.accent.gamma_multiply(0.18),
                        );
                        icons::draw(ui.painter(), ir.shrink(6.0), Icon::Milwhy, p.accent, 1.75);
                        ui.vertical(|ui| {
                            ui.label(
                                egui::RichText::new("Аккаунт Milwhy Launcher")
                                    .font(bold_font(15.5))
                                    .color(p.text),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Войдите или создайте аккаунт, чтобы добавлять друзей и подключаться к их серверам",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        });
                    });

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            None,
                            "Вход",
                            Vec2::new(96.0, 30.0),
                            if !app.milwhy_register_mode {
                                p.accent
                            } else {
                                p.surface
                            },
                            p.card_hover,
                            if !app.milwhy_register_mode {
                                p.accent_text
                            } else {
                                p.text_muted
                            },
                            if !app.milwhy_register_mode {
                                None
                            } else {
                                Some(p.border)
                            },
                            true,
                        )
                        .clicked()
                        {
                            app.milwhy_register_mode = false;
                        }
                        if action_button(
                            ui,
                            None,
                            "Регистрация",
                            Vec2::new(124.0, 30.0),
                            if app.milwhy_register_mode {
                                p.accent
                            } else {
                                p.surface
                            },
                            p.card_hover,
                            if app.milwhy_register_mode {
                                p.accent_text
                            } else {
                                p.text_muted
                            },
                            if app.milwhy_register_mode {
                                None
                            } else {
                                Some(p.border)
                            },
                            true,
                        )
                        .clicked()
                        {
                            app.milwhy_register_mode = true;
                        }
                    });
                    ui.add_space(12.0);
                    let w = ui.available_width().min(380.0);
                    ui.label(egui::RichText::new("Логин").size(11.5).color(p.text_dim));
                    styled_input(ui, &mut app.milwhy_username_input, w, false, p);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Пароль").size(11.5).color(p.text_dim));
                    styled_input(ui, &mut app.milwhy_password_input, w, true, p);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            Some(Icon::Milwhy),
                            if app.milwhy_register_mode {
                                "Создать аккаунт"
                            } else {
                                "Войти"
                            },
                            Vec2::new(176.0, 38.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            !app.milwhy_busy,
                        )
                        .clicked()
                        {
                            let u = app.milwhy_username_input.clone();
                            let pw = app.milwhy_password_input.clone();
                            let is_reg = app.milwhy_register_mode;
                            app.start_milwhy_auth(u, pw, is_reg);
                        }
                        if app.milwhy_busy {
                            ui.spinner();
                        }
                    });
                });
            }

            crate::ui::extras::friends_extras(app, ui, p);

            ui.add_space(20.0);
        });
}
