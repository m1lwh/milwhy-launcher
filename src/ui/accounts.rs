use crate::app::{MilwhyApp, Page, ToastKind};
use crate::core::ely::open_browser_url;
use crate::core::milwhy_api::MILWHY_SITE_URL;
use crate::i18n::Strings;
use crate::models::account::{Account, AccountType};
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, icon_button, styled_input,
    toggle_row, Palette,
};
use crate::ui::draw_account_avatar;
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    let cfg_changed = false;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                draw_card_frame(p).show(&mut cols[0], |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            ir,
                            CornerRadius::same(8),
                            egui::Color32::from_rgba_unmultiplied(26, 179, 148, 38),
                        );
                        icons::draw(
                            ui.painter(),
                            ir.shrink(5.0),
                            Icon::ElyBy,
                            egui::Color32::from_rgb(26, 179, 148),
                            1.7,
                        );
                        ui.label(
                            egui::RichText::new("Ely.by")
                                .font(bold_font(14.5))
                                .color(p.text),
                        );
                    });
                    ui.add_space(12.0);

                    let oauth_ready = !app.cfg.ely_oauth_client_id.trim().is_empty();

                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            Some(Icon::ElyBy),
                            if app.ely_busy {
                                "Ожидание браузера..."
                            } else {
                                "Войти через Ely.by"
                            },
                            Vec2::new(204.0, 38.0),
                            egui::Color32::from_rgb(22, 176, 134),
                            egui::Color32::from_rgb(30, 200, 154),
                            egui::Color32::from_rgb(6, 20, 16),
                            None,
                            !app.ely_busy,
                        )
                        .clicked()
                        {
                            app.start_ely_browser_login();
                        }
                        if app.ely_busy {
                            ui.spinner();
                        }
                    });

                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let _ = oauth_ready;
                        if action_button(
                            ui,
                            Some(Icon::Key),
                            "По паролю",
                            Vec2::new(102.0, 28.0),
                            p.surface,
                            p.card_hover,
                            p.text_muted,
                            Some(p.border),
                            true,
                        )
                        .clicked()
                        {
                            app.ely_show_password_form = !app.ely_show_password_form;
                        }
                    });

                    if app.ely_show_oauth_setup {
                        app.ely_show_oauth_setup = false;
                    }

                    if app.ely_show_password_form {
                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(8.0);
                        let w = ui.available_width();
                        ui.label(
                            egui::RichText::new("Email / логин")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                        styled_input(ui, &mut app.ely_login_input, w, false, p);
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Пароль").size(11.0).color(p.text_dim));
                        styled_input(ui, &mut app.ely_password_input, w, true, p);
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("2FA (опционально)")
                                .size(11.0)
                                .color(p.text_dim),
                        );
                        styled_input(ui, &mut app.ely_totp_input, w, false, p);
                        ui.add_space(8.0);
                        if action_button(
                            ui,
                            Some(Icon::Key),
                            "Войти",
                            Vec2::new(118.0, 32.0),
                            p.card_hover,
                            blend(p.card_hover, p.accent, 0.25),
                            p.text,
                            Some(p.border_bright),
                            !app.ely_busy,
                        )
                        .clicked()
                        {
                            let login = app.ely_login_input.clone();
                            let pass = app.ely_password_input.clone();
                            let totp = app.ely_totp_input.clone();
                            app.start_ely_login(login, pass, totp);
                        }
                    }
                });

                cols[1].vertical(|ui| {
                    draw_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                ir,
                                CornerRadius::same(8),
                                p.info.gamma_multiply(0.18),
                            );
                            icons::draw(ui.painter(), ir.shrink(5.5), Icon::Offline, p.info, 1.65);
                            ui.label(
                                egui::RichText::new(s.add_offline)
                                    .font(bold_font(14.5))
                                    .color(p.text),
                            );
                        });
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new("Никнейм").size(11.0).color(p.text_dim));
                        let w = ui.available_width();
                        styled_input(ui, &mut app.offline_nick_input, w, false, p);
                        ui.add_space(8.0);
                        toggle_row(
                            ui,
                            &mut app.offline_use_ely_skin,
                            "Использовать скины Ely.by",
                            p,
                        );
                        ui.add_space(10.0);
                        if action_button(
                            ui,
                            Some(Icon::Offline),
                            "Добавить",
                            Vec2::new(136.0, 34.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            true,
                        )
                        .clicked()
                        {
                            let nick = app.offline_nick_input.trim().to_string();
                            if nick.len() < 2 {
                                app.toast("Минимум 2 символа", ToastKind::Error);
                            } else {
                                let use_ely = app.offline_use_ely_skin;
                                let acc = Account::new_offline(nick.clone(), use_ely);
                                app.accounts.accounts.retain(|a| a.id != acc.id);
                                app.accounts.selected_id = Some(acc.id.clone());
                                app.accounts.accounts.push(acc);
                                app.save_accs();
                                if use_ely {
                                    app.request_skin(&nick);
                                }
                                app.offline_nick_input.clear();
                                app.toast(format!("Добавлен: {}", nick), ToastKind::Success);
                            }
                        }
                    });

                    ui.add_space(12.0);

                    draw_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ir, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(ir, CornerRadius::same(8), p.surface);
                            icons::draw(ui.painter(), ir.shrink(6.0), Icon::Microsoft, p.text, 1.6);
                            ui.label(
                                egui::RichText::new("Microsoft")
                                    .font(bold_font(14.0))
                                    .color(p.text),
                            );
                        });
                        ui.add_space(10.0);

                        let _ms_ready = !app.cfg.ms_client_id.trim().is_empty();
                        ui.horizontal(|ui| {
                            if action_button(
                                ui,
                                Some(Icon::Microsoft),
                                if app.ms_busy {
                                    "Ожидание входа..."
                                } else {
                                    "Войти через браузер"
                                },
                                Vec2::new(196.0, 36.0),
                                p.info,
                                blend(p.info, egui::Color32::WHITE, 0.14),
                                egui::Color32::from_rgb(8, 18, 30),
                                None,
                                false,
                            )
                            .on_hover_text("Вход через Microsoft временно недоступен")
                            .clicked()
                            {
                                app.start_microsoft_browser_login();
                            }
                            if app.ms_busy {
                                ui.spinner();
                            }
                        });

                        if let Some(dc) = app.ms_device_code.clone() {
                            let mut copied = false;
                            ui.add_space(8.0);
                            egui::Frame::new()
                                .fill(p.surface)
                                .stroke(Stroke::new(1.0_f32, p.info))
                                .corner_radius(CornerRadius::same(9))
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&dc.user_code)
                                                .font(bold_font(16.0))
                                                .color(p.info),
                                        );
                                        if icon_button(
                                            ui,
                                            Icon::Copy,
                                            26.0,
                                            p,
                                            p.text,
                                            p.card,
                                            p.card_hover,
                                            "Копировать код",
                                        )
                                        .clicked()
                                        {
                                            ui.ctx().copy_text(dc.user_code.clone());
                                            copied = true;
                                        }
                                        if action_button(
                                            ui,
                                            Some(Icon::Globe),
                                            "Открыть",
                                            Vec2::new(82.0, 26.0),
                                            p.card,
                                            p.card_hover,
                                            p.info,
                                            Some(p.border_bright),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            open_browser_url(&dc.verification_uri);
                                        }
                                    });
                                });
                            if copied {
                                app.toast("Код скопирован", ToastKind::Success);
                            }
                        }

                        let _ = _ms_ready;
                    });
                });

                let top = cols[0].min_rect().bottom() + 12.0;
                let side = cols[1].min_rect().bottom() - top;
                if side >= 80.0 {
                    let tex = app
                        .kitten_tex
                        .get_or_insert_with(|| load_kitten(cols[0].ctx()));
                    let rect = egui::Rect::from_center_size(
                        egui::pos2(cols[0].min_rect().center().x, top + side / 2.0),
                        Vec2::splat(side),
                    );
                    egui::Image::new(&*tex)
                        .corner_radius(CornerRadius::same(12))
                        .paint_at(&cols[0], rect);
                }
            });

            ui.add_space(18.0);

            if app.milwhy_access_token.is_some() {
                let need_poll = app
                    .milwhy_friends_last_poll
                    .map(|t| t.elapsed().as_secs() >= 12)
                    .unwrap_or(true);
                if need_poll && !app.milwhy_friends_busy {
                    app.refresh_milwhy_friends();
                }
            }

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        ir,
                        CornerRadius::same(8),
                        p.accent.gamma_multiply(0.18),
                    );
                    icons::draw(ui.painter(), ir.shrink(5.0), Icon::Milwhy, p.accent, 1.75);
                    ui.label(
                        egui::RichText::new("Milwhy Launcher")
                            .font(bold_font(14.5))
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let fr_label = if !app.milwhy_friends.incoming.is_empty() {
                            format!("Друзья (+{})", app.milwhy_friends.incoming.len())
                        } else {
                            "Друзья".to_string()
                        };
                        if action_button(
                            ui,
                            Some(Icon::Milwhy),
                            &fr_label,
                            Vec2::new(118.0, 28.0),
                            p.surface,
                            p.card_hover,
                            p.accent,
                            Some(p.accent.gamma_multiply(0.45)),
                            true,
                        )
                        .clicked()
                        {
                            app.page = Page::Friends;
                        }
                    });
                });

                ui.add_space(12.0);

                if let Some(m_user) = app.milwhy_user.clone() {
                    ui.horizontal_wrapped(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(&m_user.username)
                                        .font(bold_font(14.0))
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
                            Some(Icon::Globe),
                            "Изменить скин",
                            Vec2::new(146.0, 32.0),
                            p.accent,
                            blend(p.accent, egui::Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            true,
                        )
                        .clicked()
                        {
                            let _ = open_browser_url(MILWHY_SITE_URL);
                        }
                        if action_button(
                            ui,
                            Some(Icon::Milwhy),
                            "Открыть «Друзья»",
                            Vec2::new(148.0, 32.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            true,
                        )
                        .clicked()
                        {
                            app.page = Page::Friends;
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
                } else {
                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            None,
                            "Вход",
                            Vec2::new(90.0, 28.0),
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
                            Vec2::new(118.0, 28.0),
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
                    ui.add_space(10.0);
                    let w = ui.available_width().min(360.0);
                    ui.label(egui::RichText::new("Логин").size(11.0).color(p.text_dim));
                    styled_input(ui, &mut app.milwhy_username_input, w, false, p);
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Пароль").size(11.0).color(p.text_dim));
                    styled_input(ui, &mut app.milwhy_password_input, w, true, p);
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            Some(Icon::Milwhy),
                            if app.milwhy_register_mode {
                                "Создать аккаунт"
                            } else {
                                "Войти"
                            },
                            Vec2::new(168.0, 36.0),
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
                }
            });

            ui.add_space(18.0);

            ui.label(
                egui::RichText::new(format!("Аккаунты ({})", app.accounts.accounts.len()))
                    .font(bold_font(15.0))
                    .color(p.text),
            );
            ui.add_space(8.0);

            if app.accounts.accounts.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new("Пусто")
                                .font(bold_font(13.0))
                                .color(p.text_dim),
                        );
                        ui.add_space(6.0);
                    });
                });
            } else {
                let mut select_id: Option<String> = None;
                let mut delete_id: Option<String> = None;
                let mut refresh_acc: Option<Account> = None;
                let mut toggle_ely_skin_id: Option<String> = None;
                let mut pick_photo_acc: Option<(String, String)> = None;
                let mut clear_photo_id: Option<(String, String)> = None;

                let list = app.accounts.accounts.clone();
                let selected_id = app.accounts.selected_id.clone();

                for acc in list {
                    let is_sel = selected_id.as_deref() == Some(acc.id.as_str());
                    egui::Frame::new()
                        .fill(if is_sel { p.card_hover } else { p.card })
                        .stroke(Stroke::new(
                            if is_sel { 1.4_f32 } else { 1.0_f32 },
                            if is_sel { p.accent } else { p.border },
                        ))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                draw_account_avatar(
                                    ui,
                                    app,
                                    &acc.username,
                                    acc.account_type,
                                    44.0,
                                    p,
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal(|ui| {
                                        let (br, _) = ui.allocate_exact_size(
                                            Vec2::splat(16.0),
                                            egui::Sense::hover(),
                                        );
                                        let brand_ic = match acc.account_type {
                                            AccountType::ElyBy => Icon::ElyBy,
                                            AccountType::Microsoft => Icon::Microsoft,
                                            AccountType::Milwhy => Icon::Milwhy,
                                            AccountType::Offline => Icon::Offline,
                                        };
                                        let brand_col = match acc.account_type {
                                            AccountType::ElyBy => {
                                                egui::Color32::from_rgb(26, 179, 148)
                                            }
                                            AccountType::Microsoft => p.info,
                                            AccountType::Milwhy => p.accent,
                                            AccountType::Offline => p.text_muted,
                                        };
                                        icons::draw(ui.painter(), br, brand_ic, brand_col, 1.5);
                                        ui.label(
                                            egui::RichText::new(&acc.username)
                                                .font(bold_font(14.5))
                                                .color(p.text),
                                        );
                                        if acc.account_type == AccountType::Milwhy
                                            && app.milwhy_user.as_ref().is_some_and(|u| {
                                                u.username.eq_ignore_ascii_case(&acc.username)
                                                    && (u.is_owner || u.has_plus)
                                            })
                                        {
                                            crate::ui::draw_plus_badge(ui);
                                        }
                                        if acc.account_type == AccountType::Offline
                                            && acc.use_ely_skin
                                        {
                                            let (er, _) = ui.allocate_exact_size(
                                                Vec2::splat(14.0),
                                                egui::Sense::hover(),
                                            );
                                            icons::draw(
                                                ui.painter(),
                                                er,
                                                Icon::ElyBy,
                                                egui::Color32::from_rgb(26, 179, 148),
                                                1.45,
                                            );
                                        }
                                        if is_sel {
                                            draw_badge(
                                                ui,
                                                "ON",
                                                p.success,
                                                p.success.gamma_multiply(0.16),
                                            );
                                        }
                                    });
                                    ui.label(
                                        egui::RichText::new(&acc.uuid).size(10.5).color(p.text_dim),
                                    );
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
                                            p.surface,
                                            p.danger.gamma_multiply(0.18),
                                            "Удалить",
                                        )
                                        .clicked()
                                        {
                                            delete_id = Some(acc.id.clone());
                                        }
                                        if acc.account_type == AccountType::Offline {
                                            if acc.custom_avatar_path.is_some()
                                                && icon_button(
                                                    ui,
                                                    Icon::Close,
                                                    30.0,
                                                    p,
                                                    p.text_muted,
                                                    p.surface,
                                                    p.card_hover,
                                                    "Сбросить фото",
                                                )
                                                .clicked()
                                            {
                                                clear_photo_id =
                                                    Some((acc.id.clone(), acc.username.clone()));
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::Upload,
                                                30.0,
                                                p,
                                                p.accent,
                                                p.surface,
                                                p.card_hover,
                                                "Загрузить своё фото",
                                            )
                                            .clicked()
                                            {
                                                pick_photo_acc =
                                                    Some((acc.id.clone(), acc.username.clone()));
                                            }
                                            if icon_button(
                                                ui,
                                                Icon::ElyBy,
                                                30.0,
                                                p,
                                                if acc.use_ely_skin {
                                                    egui::Color32::from_rgb(26, 179, 148)
                                                } else {
                                                    p.text_dim
                                                },
                                                p.surface,
                                                p.card_hover,
                                                "Скины Ely.by (вкл/выкл)",
                                            )
                                            .clicked()
                                            {
                                                toggle_ely_skin_id = Some(acc.id.clone());
                                            }
                                        }
                                        if acc.account_type == AccountType::ElyBy
                                            && icon_button(
                                                ui,
                                                Icon::Refresh,
                                                30.0,
                                                p,
                                                p.text_muted,
                                                p.surface,
                                                p.card_hover,
                                                "Обновить токен",
                                            )
                                            .clicked()
                                        {
                                            refresh_acc = Some(acc.clone());
                                        }
                                        if !is_sel
                                            && action_button(
                                                ui,
                                                Some(Icon::Check),
                                                "Выбрать",
                                                Vec2::new(96.0, 30.0),
                                                p.accent,
                                                blend(p.accent, egui::Color32::WHITE, 0.14),
                                                p.accent_text,
                                                None,
                                                true,
                                            )
                                            .clicked()
                                        {
                                            select_id = Some(acc.id.clone());
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }

                if let Some(id) = select_id {
                    app.accounts.selected_id = Some(id);
                    app.save_accs();
                }
                if let Some(id) = delete_id {
                    app.accounts.accounts.retain(|a| a.id != id);
                    if app.accounts.selected_id.as_deref() == Some(id.as_str()) {
                        app.accounts.selected_id =
                            app.accounts.accounts.first().map(|a| a.id.clone());
                    }
                    app.save_accs();
                    app.toast("Аккаунт удалён", ToastKind::Info);
                }
                if let Some(acc) = refresh_acc {
                    app.start_ely_refresh(acc);
                }
                if let Some(id) = toggle_ely_skin_id {
                    let mut fetch_name = None;
                    if let Some(acc) = app.accounts.accounts.iter_mut().find(|a| a.id == id) {
                        acc.use_ely_skin = !acc.use_ely_skin;
                        if acc.use_ely_skin {
                            fetch_name = Some(acc.username.clone());
                        }
                    }
                    app.save_accs();
                    if let Some(n) = fetch_name {
                        app.request_skin_force(&n);
                    }
                }
                if let Some((id, name)) = pick_photo_acc {
                    app.start_pick_custom_avatar(id, name);
                }
                if let Some((id, name)) = clear_photo_id {
                    if let Some(acc) = app.accounts.accounts.iter_mut().find(|a| a.id == id) {
                        acc.custom_avatar_path = None;
                    }
                    app.custom_avatar_textures
                        .remove(&format!("avatar:{}", name.to_lowercase()));
                    app.save_accs();
                    app.toast("Фото сброшено", ToastKind::Info);
                }
            }

            ui.add_space(18.0);
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let (ir, _) =
                        ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        ir,
                        CornerRadius::same(7),
                        p.accent.gamma_multiply(0.18),
                    );
                    icons::draw(ui.painter(), ir.shrink(5.0), Icon::Milwhy, p.accent, 1.7);
                    ui.label(
                        egui::RichText::new("Скин и плащ")
                            .font(bold_font(14.5))
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let toggle_lbl = if app.skin_panel_open {
                            "Свернуть"
                        } else {
                            "Открыть"
                        };
                        if action_button(
                            ui,
                            if app.skin_panel_open {
                                Some(Icon::Close)
                            } else {
                                Some(Icon::Plus)
                            },
                            toggle_lbl,
                            Vec2::new(112.0, 28.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            true,
                        )
                        .clicked()
                        {
                            app.skin_panel_open = !app.skin_panel_open;
                        }
                    });
                });
                if app.skin_panel_open {
                    ui.add_space(12.0);
                    crate::ui::skin_preview::show_panel(app, ui, p);
                }
            });
        });

    if cfg_changed {
        app.save_cfg();
    }
}

fn load_kitten(ctx: &egui::Context) -> egui::TextureHandle {
    let img = image::load_from_memory(include_bytes!("../../assets/images/kitten.jpg"))
        .expect("embedded image")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(
        "kitten",
        egui::ColorImage::from_rgba_unmultiplied(size, &img),
        egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)),
    )
}
