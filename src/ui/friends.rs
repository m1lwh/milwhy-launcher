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
        let need_coop = app
            .coop_last_poll
            .map(|t| t.elapsed().as_secs() >= 12)
            .unwrap_or(true);
        if need_coop && !app.coop_busy {
            app.refresh_coop_rooms();
        }
        let need_lobbies = app
            .lobbies_last_poll
            .map(|t| t.elapsed().as_secs() >= 12)
            .unwrap_or(true);
        if need_lobbies && !app.lobbies_busy {
            app.refresh_lobbies();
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
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&m_user.username)
                                        .font(bold_font(15.0))
                                        .color(p.text),
                                );
                                if m_user.is_owner || m_user.has_plus {
                                    crate::ui::draw_plus_badge(ui);
                                }
                            });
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

                draw_coop_card(app, ui, p);

                let incoming = app.milwhy_friends.incoming.clone();
                let outgoing = app.milwhy_friends.outgoing.clone();
                let friends = app.milwhy_friends.friends.clone();

                let mut accept_id: Option<i64> = None;
                let mut reject_id: Option<i64> = None;
                let mut del_friend_id: Option<i64> = None;
                let mut connect_target: Option<(String, u16, String)> = None;
                let mut open_profile_name: Option<String> = None;
                let mut open_dm_name: Option<String> = None;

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
                                        if req.is_owner || req.has_plus {
                                            crate::ui::draw_plus_badge(ui);
                                        }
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
                                        if req.is_owner || req.has_plus {
                                            crate::ui::draw_plus_badge(ui);
                                        }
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
                                        app.request_remote_avatar_url(
                                            &fr.username,
                                            fr.avatar_url.as_deref(),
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
                                                if fr.is_owner || fr.has_plus {
                                                    crate::ui::draw_plus_badge(ui);
                                                }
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
                                                    None,
                                                    "ЛС",
                                                    Vec2::new(50.0, 30.0),
                                                    p.card,
                                                    p.card_hover,
                                                    p.accent,
                                                    Some(p.accent.gamma_multiply(0.45)),
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    open_dm_name = Some(fr.username.clone());
                                                }
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Globe),
                                                    "Профиль",
                                                    Vec2::new(98.0, 30.0),
                                                    p.card,
                                                    p.card_hover,
                                                    p.text,
                                                    Some(p.border_bright),
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    open_profile_name = Some(fr.username.clone());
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
                if let Some(uname) = open_profile_name {
                    app.open_feed_profile(uname);
                }
                if let Some(uname) = open_dm_name {
                    app.open_dm_peer(uname);
                }

                draw_game_lobbies_card(app, ui, p);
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
                                egui::RichText::new("Нужен вход в аккаунт Milwhy")
                                    .font(bold_font(15.0))
                                    .color(p.text),
                            );
                            ui.label(
                                egui::RichText::new(
                                    "Вход выполняется один раз в разделе «Аккаунты» и сразу работает во вкладке «Друзья».",
                                )
                                .size(12.0)
                                .color(p.text_muted),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    if action_button(
                        ui,
                        Some(Icon::Accounts),
                        "Перейти в Аккаунты",
                        Vec2::new(196.0, 36.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        app.page = crate::app::Page::Accounts;
                    }
                });
            }

            crate::ui::extras::friends_extras(app, ui, p);

            if app.milwhy_user.is_some() {
                draw_notifications_card(app, ui, p);
            }

            ui.add_space(20.0);
        });
}

fn draw_coop_card(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(14.0);
    let installed_ids: Vec<String> = app
        .versions
        .iter()
        .filter(|v| v.installed)
        .map(|v| v.id.clone())
        .collect();
    if app.coop_build_id.is_empty() {
        if let Some(sel) = app.cfg.selected_version.clone() {
            app.coop_build_id = sel;
        } else if let Some(first) = installed_ids.first() {
            app.coop_build_id = first.clone();
        }
    }

    let mut do_refresh = false;
    let mut do_create = false;
    let mut do_install_e4mc: Option<String> = None;
    let mut close_code: Option<String> = None;
    let mut save_addr: Option<(String, String)> = None;
    let mut join_code: Option<String> = None;
    let mut copy_code: Option<String> = None;

    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("Кооп-сервер в 1 клик (e4mc)")
                    .font(bold_font(14.5))
                    .color(p.text),
            );
            if let Some(ref q) = app.coop_quota {
                crate::theme::draw_badge(
                    ui,
                    &format!("Активно: {} / {}", q.used, q.limit),
                    p.accent,
                    p.accent_soft,
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Обновить",
                    Vec2::new(102.0, 28.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    !app.coop_busy,
                )
                .clicked()
                {
                    do_refresh = true;
                }
            });
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(
                "Хостинг идёт на вашем ПК через бесплатный туннель e4mc (без Hamachi и проброса портов). Лимит одновременных комнат: 1 (Free), 2 (PLUS мес.), 5 (PLUS год), 15 (PLUS навсегда).",
            )
            .size(11.2)
            .color(p.text_dim),
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("coop_build_sel")
                .width(190.0)
                .selected_text(if app.coop_build_id.is_empty() {
                    "Выберите сборку"
                } else {
                    &app.coop_build_id
                })
                .show_ui(ui, |ui| {
                    for id in &installed_ids {
                        ui.selectable_value(&mut app.coop_build_id, id.clone(), id);
                    }
                });
            if action_button(
                ui,
                Some(Icon::Download),
                if app.coop_install_busy {
                    "Установка..."
                } else {
                    "Установить e4mc"
                },
                Vec2::new(146.0, 32.0),
                p.surface,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                !app.coop_install_busy && !app.coop_build_id.is_empty(),
            )
            .clicked()
            {
                do_install_e4mc = Some(app.coop_build_id.clone());
            }
            let can_create = app
                .coop_quota
                .as_ref()
                .map(|q| q.can_create)
                .unwrap_or(true);
            if action_button(
                ui,
                Some(Icon::Plus),
                "Создать комнату",
                Vec2::new(150.0, 32.0),
                if can_create { p.accent } else { p.card },
                blend(p.accent, egui::Color32::WHITE, 0.14),
                if can_create { p.accent_text } else { p.text_dim },
                if can_create { None } else { Some(p.border) },
                can_create,
            )
            .clicked()
            {
                do_create = true;
            }
        });
        ui.add_space(4.0);
        toggle_row(
            ui,
            &mut app.coop_friends_only,
            "Доступ только для моих друзей Milwhy",
            p,
        );

        let my_rooms = app.coop_my_rooms.clone();
        if !my_rooms.is_empty() {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("Ваши комнаты ({})", my_rooms.len()))
                    .font(bold_font(12.5))
                    .color(p.text),
            );
            ui.add_space(4.0);
            for room in my_rooms {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if room.ready { p.success.gamma_multiply(0.5) } else { p.border },
                    ))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            crate::theme::draw_badge(
                                ui,
                                &format!("КОД: {}", room.code),
                                p.accent,
                                p.accent_soft,
                            );
                            if room.ready {
                                crate::theme::draw_badge(ui, "ОНЛАЙН", p.success, p.success.gamma_multiply(0.16));
                                ui.label(
                                    egui::RichText::new(&room.address)
                                        .size(11.5)
                                        .color(p.text),
                                );
                            } else {
                                crate::theme::draw_badge(
                                    ui,
                                    "Ожидание Open to LAN",
                                    p.warning,
                                    p.warning.gamma_multiply(0.16),
                                );
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if action_button(
                                    ui,
                                    Some(Icon::Close),
                                    "Закрыть",
                                    Vec2::new(86.0, 26.0),
                                    p.card,
                                    p.danger.gamma_multiply(0.2),
                                    p.danger,
                                    Some(p.border),
                                    true,
                                )
                                .clicked()
                                {
                                    close_code = Some(room.code.clone());
                                }
                                if action_button(
                                    ui,
                                    Some(Icon::Copy),
                                    "Код",
                                    Vec2::new(66.0, 26.0),
                                    p.card,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border),
                                    true,
                                )
                                .clicked()
                                {
                                    copy_code = Some(room.code.clone());
                                }
                            });
                        });
                        if !room.ready {
                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                let buf = app
                                    .coop_addr_inputs
                                    .entry(room.code.clone())
                                    .or_default();
                                let iw = (ui.available_width() - 108.0).max(140.0);
                                styled_input(ui, buf, iw, false, p);
                                if action_button(
                                    ui,
                                    Some(Icon::Check),
                                    "Привязать",
                                    Vec2::new(96.0, 30.0),
                                    p.card,
                                    p.card_hover,
                                    p.accent,
                                    Some(p.border_bright),
                                    !buf.trim().is_empty(),
                                )
                                .clicked()
                                {
                                    save_addr = Some((room.code.clone(), buf.trim().to_string()));
                                }
                            });
                            ui.label(
                                egui::RichText::new(
                                    "Адрес *.e4mc.link подхватится сам из лога игры после «Открыть для сети», либо вставьте вручную.",
                                )
                                .size(10.5)
                                .color(p.text_dim),
                            );
                        }
                    });
                ui.add_space(5.0);
            }
        }

        let friend_rooms = app.coop_friend_rooms.clone();
        if !friend_rooms.is_empty() {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("Комнаты друзей ({})", friend_rooms.len()))
                    .font(bold_font(12.5))
                    .color(p.success),
            );
            ui.add_space(4.0);
            for room in friend_rooms {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, p.success.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(&room.owner_name)
                                            .font(bold_font(13.0))
                                            .color(p.text),
                                    );
                                    if room.owner_is_owner || room.owner_has_plus {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                    crate::theme::draw_badge(
                                        ui,
                                        &room.code,
                                        p.accent,
                                        p.accent_soft,
                                    );
                                });
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · MC {}",
                                        if room.build_name.is_empty() {
                                            "Кооп-мир"
                                        } else {
                                            &room.build_name
                                        },
                                        room.mc_version
                                    ))
                                    .size(11.0)
                                    .color(p.text_muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if action_button(
                                    ui,
                                    Some(Icon::Play),
                                    "Подключиться",
                                    Vec2::new(130.0, 30.0),
                                    p.accent,
                                    blend(p.accent, egui::Color32::WHITE, 0.14),
                                    p.accent_text,
                                    None,
                                    true,
                                )
                                .clicked()
                                {
                                    join_code = Some(room.code.clone());
                                }
                            });
                        });
                    });
                ui.add_space(5.0);
            }
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Войти по коду:")
                    .size(11.5)
                    .color(p.text_muted),
            );
            let iw = (ui.available_width() - 108.0).max(120.0);
            styled_input(ui, &mut app.coop_join_code, iw, false, p);
            if action_button(
                ui,
                Some(Icon::Play),
                "Войти",
                Vec2::new(92.0, 32.0),
                p.surface,
                p.card_hover,
                p.accent,
                Some(p.accent.gamma_multiply(0.45)),
                !app.coop_join_code.trim().is_empty(),
            )
            .clicked()
            {
                join_code = Some(app.coop_join_code.clone());
            }
        });
    });

    if do_refresh {
        app.refresh_coop_rooms();
    }
    if do_create {
        app.start_create_coop_room();
    }
    if let Some(bid) = do_install_e4mc {
        app.install_e4mc_for_build(bid);
    }
    if let Some(c) = close_code {
        app.start_close_coop_room(c);
    }
    if let Some((c, a)) = save_addr {
        app.start_update_coop_address(c, a);
    }
    if let Some(c) = join_code {
        app.start_join_coop_room(c);
    }
    if let Some(c) = copy_code {
        ui.ctx().copy_text(c.clone());
        app.toast(format!("Код комнаты {} скопирован", c), crate::app::ToastKind::Success);
    }
}

fn draw_game_lobbies_card(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(14.0);
    let mut do_refresh = false;
    let mut do_create = false;
    let mut invite_action: Option<(i64, String)> = None;
    let mut ready_action: Option<(i64, bool)> = None;
    let mut add_srv_action: Option<(i64, String, String)> = None;
    let mut vote_action: Option<(i64, i64)> = None;
    let mut status_action: Option<(i64, &'static str)> = None;
    let mut leave_action: Option<i64> = None;
    let mut connect_action: Option<(String, u16, String)> = None;

    let friend_names: Vec<String> = app
        .milwhy_friends
        .friends
        .iter()
        .map(|f| f.username.clone())
        .collect();

    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("Комнаты для игры ({})", app.lobbies.len()))
                    .font(bold_font(14.5))
                    .color(p.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if action_button(
                    ui,
                    Some(Icon::Refresh),
                    "Обновить",
                    Vec2::new(102.0, 28.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    !app.lobbies_busy,
                )
                .clicked()
                {
                    do_refresh = true;
                }
            });
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(
                "Собирайте друзей, голосуйте за сервер, отмечайте готовность и следите за общим статусом команды.",
            )
            .size(11.2)
            .color(p.text_dim),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let iw = (ui.available_width() - 156.0).max(150.0);
            styled_input(ui, &mut app.lobby_new_name, iw, false, p);
            if action_button(
                ui,
                Some(Icon::Plus),
                "Создать комнату",
                Vec2::new(144.0, 32.0),
                p.accent,
                blend(p.accent, egui::Color32::WHITE, 0.14),
                p.accent_text,
                None,
                !app.lobbies_busy,
            )
            .clicked()
            {
                do_create = true;
            }
        });

        let lobbies = app.lobbies.clone();
        if lobbies.is_empty() {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Комнат пока нет. Введите название и создайте первую!")
                    .size(12.0)
                    .color(p.text_dim),
            );
        } else {
            ui.add_space(10.0);
            for lobby in lobbies {
                let (st_label, st_col) = match lobby.status.as_str() {
                    "voting" => ("Голосование", p.warning),
                    "ready" => ("Готово", p.success),
                    "in_game" => ("В игре", p.accent),
                    _ => ("Сбор", p.info),
                };
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0_f32, st_col.gamma_multiply(0.45)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(&lobby.name)
                                    .font(bold_font(13.5))
                                    .color(p.text),
                            );
                            crate::theme::draw_badge(
                                ui,
                                st_label,
                                st_col,
                                st_col.gamma_multiply(0.16),
                            );
                            crate::theme::draw_badge(
                                ui,
                                &format!("Готовы: {}/{}", lobby.ready_count, lobby.members_count),
                                if lobby.ready_count > 0 && lobby.ready_count == lobby.members_count
                                {
                                    p.success
                                } else {
                                    p.text_muted
                                },
                                p.card,
                            );
                            if !lobby.mc_version.is_empty() {
                                crate::theme::draw_badge(
                                    ui,
                                    &format!(
                                        "{} {}",
                                        lobby.loader.to_uppercase(),
                                        lobby.mc_version
                                    ),
                                    p.text_muted,
                                    p.card,
                                );
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if action_button(
                                        ui,
                                        Some(Icon::Close),
                                        if lobby.is_owner { "Удалить" } else { "Выйти" },
                                        Vec2::new(82.0, 26.0),
                                        p.card,
                                        p.danger.gamma_multiply(0.2),
                                        p.danger,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        leave_action = Some(lobby.id);
                                    }
                                    if action_button(
                                        ui,
                                        Some(Icon::Check),
                                        if lobby.my_ready { "Не готов" } else { "Готов" },
                                        Vec2::new(96.0, 26.0),
                                        if lobby.my_ready {
                                            p.success.gamma_multiply(0.22)
                                        } else {
                                            p.accent
                                        },
                                        blend(p.accent, egui::Color32::WHITE, 0.14),
                                        if lobby.my_ready { p.success } else { p.accent_text },
                                        if lobby.my_ready {
                                            Some(p.success)
                                        } else {
                                            None
                                        },
                                        true,
                                    )
                                    .clicked()
                                    {
                                        ready_action = Some((lobby.id, !lobby.my_ready));
                                    }
                                },
                            );
                        });

                        if lobby.is_owner {
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    egui::RichText::new("Статус:")
                                        .size(11.0)
                                        .color(p.text_dim),
                                );
                                for (slug, lbl) in [
                                    ("gathering", "Сбор"),
                                    ("voting", "Голосование"),
                                    ("ready", "Готово"),
                                    ("in_game", "В игре"),
                                ] {
                                    let active = lobby.status == slug;
                                    if crate::theme::segmented_pill(ui, lbl, active, p).clicked()
                                        && !active
                                    {
                                        status_action = Some((lobby.id, slug));
                                    }
                                }
                            });
                        }

                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Участники:")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                            for m in &lobby.members {
                                egui::Frame::new()
                                    .fill(p.card)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if m.ready {
                                            p.success.gamma_multiply(0.55)
                                        } else {
                                            p.border
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(8, 4))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let dot_col = if m.ready { p.success } else { p.text_dim };
                                            let (dr, _) = ui.allocate_exact_size(
                                                Vec2::splat(8.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                                            ui.label(
                                                egui::RichText::new(&m.username)
                                                    .size(11.5)
                                                    .color(p.text),
                                            );
                                            if m.is_owner || m.has_plus {
                                                crate::ui::draw_plus_badge(ui);
                                            }
                                            ui.label(
                                                egui::RichText::new(if m.ready {
                                                    "готов"
                                                } else {
                                                    "ждёт"
                                                })
                                                .size(10.0)
                                                .color(if m.ready { p.success } else { p.text_dim }),
                                            );
                                        });
                                    });
                            }
                        });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            let inv_buf = app.lobby_invite_inputs.entry(lobby.id).or_default();
                            styled_input(ui, inv_buf, 150.0, false, p);
                            if action_button(
                                ui,
                                Some(Icon::Plus),
                                "Пригласить",
                                Vec2::new(106.0, 28.0),
                                p.card,
                                p.card_hover,
                                p.accent,
                                Some(p.accent.gamma_multiply(0.45)),
                                !inv_buf.trim().is_empty(),
                            )
                            .clicked()
                            {
                                invite_action = Some((lobby.id, inv_buf.trim().to_string()));
                            }
                            if !friend_names.is_empty() {
                                let cur = inv_buf.clone();
                                egui::ComboBox::from_id_salt(("lobby_inv_pick", lobby.id))
                                    .width(120.0)
                                    .selected_text(if cur.is_empty() { "Из друзей" } else { &cur })
                                    .show_ui(ui, |ui| {
                                        for fnm in &friend_names {
                                            ui.selectable_value(inv_buf, fnm.clone(), fnm);
                                        }
                                    });
                            }
                        });

                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Голосование за сервер:")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                        ui.add_space(3.0);
                        if lobby.servers.is_empty() {
                            ui.label(
                                egui::RichText::new("Варианты серверов пока не добавлены.")
                                    .size(11.0)
                                    .color(p.text_dim),
                            );
                        } else {
                            for srv in &lobby.servers {
                                egui::Frame::new()
                                    .fill(p.card)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if srv.voted_by_me {
                                            p.accent.gamma_multiply(0.6)
                                        } else {
                                            p.border
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(8))
                                    .inner_margin(egui::Margin::symmetric(10, 6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                egui::RichText::new(&srv.name)
                                                    .font(bold_font(12.0))
                                                    .color(p.text),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{}:{}",
                                                    srv.host, srv.port
                                                ))
                                                .size(11.0)
                                                .color(p.text_muted),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "(от {})",
                                                    srv.proposed_by
                                                ))
                                                .size(10.5)
                                                .color(p.text_dim),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if action_button(
                                                        ui,
                                                        Some(Icon::Play),
                                                        "Зайти",
                                                        Vec2::new(74.0, 26.0),
                                                        p.accent,
                                                        blend(p.accent, egui::Color32::WHITE, 0.14),
                                                        p.accent_text,
                                                        None,
                                                        true,
                                                    )
                                                    .clicked()
                                                    {
                                                        connect_action = Some((
                                                            srv.host.clone(),
                                                            srv.port,
                                                            lobby.mc_version.clone(),
                                                        ));
                                                    }
                                                    if action_button(
                                                        ui,
                                                        None,
                                                        &format!("Голос ({})", srv.votes),
                                                        Vec2::new(92.0, 26.0),
                                                        if srv.voted_by_me {
                                                            p.accent_deep
                                                        } else {
                                                            p.surface
                                                        },
                                                        p.card_hover,
                                                        if srv.voted_by_me {
                                                            p.accent
                                                        } else {
                                                            p.text
                                                        },
                                                        Some(if srv.voted_by_me {
                                                            p.accent
                                                        } else {
                                                            p.border
                                                        }),
                                                        true,
                                                    )
                                                    .clicked()
                                                    {
                                                        vote_action = Some((lobby.id, srv.id));
                                                    }
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(4.0);
                            }
                        }

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let sname = app.lobby_srv_name_inputs.entry(lobby.id).or_default();
                            let shost = app.lobby_srv_host_inputs.entry(lobby.id).or_default();
                            ui.label(
                                egui::RichText::new("Название:")
                                    .size(11.0)
                                    .color(p.text_dim),
                            );
                            styled_input(ui, sname, 130.0, false, p);
                            ui.label(
                                egui::RichText::new("Адрес:")
                                    .size(11.0)
                                    .color(p.text_dim),
                            );
                            styled_input(ui, shost, 165.0, false, p);
                            if action_button(
                                ui,
                                Some(Icon::Plus),
                                "Добавить сервер",
                                Vec2::new(132.0, 28.0),
                                p.card,
                                p.card_hover,
                                p.text,
                                Some(p.border_bright),
                                !shost.trim().is_empty(),
                            )
                            .clicked()
                            {
                                add_srv_action = Some((
                                    lobby.id,
                                    sname.trim().to_string(),
                                    shost.trim().to_string(),
                                ));
                            }
                        });
                    });
                ui.add_space(8.0);
            }
        }
    });

    if do_refresh {
        app.refresh_lobbies();
    }
    if do_create {
        app.start_create_lobby();
    }
    if let Some((lid, nick)) = invite_action {
        app.start_invite_lobby(lid, nick);
    }
    if let Some((lid, rdy)) = ready_action {
        app.start_lobby_ready(lid, rdy);
    }
    if let Some((lid, name, host)) = add_srv_action {
        app.start_add_lobby_server(lid, name, host);
    }
    if let Some((lid, sid)) = vote_action {
        app.start_vote_lobby_server(lid, sid);
    }
    if let Some((lid, st)) = status_action {
        app.start_lobby_status(lid, st);
    }
    if let Some(lid) = leave_action {
        app.start_leave_lobby(lid);
    }
    if let Some((host, port, mc)) = connect_action {
        app.connect_to_friend(host, port, mc);
    }
}

fn draw_notifications_card(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    ui.add_space(14.0);
    let mut changed = false;
    draw_card_frame(p).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            egui::RichText::new("Уведомления")
                .font(bold_font(14.5))
                .color(p.text),
        );
        ui.add_space(6.0);
        if toggle_row(
            ui,
            &mut app.cfg.notify_friend_in_game,
            "Друг зашёл в игру",
            p,
        ) {
            changed = true;
        }
        ui.add_space(4.0);
        if toggle_row(
            ui,
            &mut app.cfg.notify_server_invite,
            "Пришло приглашение на сервер",
            p,
        ) {
            changed = true;
        }
        ui.add_space(4.0);
        if toggle_row(
            ui,
            &mut app.cfg.notify_build_updated,
            "Сборка обновилась",
            p,
        ) {
            changed = true;
        }
        ui.add_space(4.0);
        if toggle_row(
            ui,
            &mut app.cfg.notify_friend_coop_started,
            "Сервер друга запустился",
            p,
        ) {
            changed = true;
        }
    });
    if changed {
        app.save_cfg();
    }
}
