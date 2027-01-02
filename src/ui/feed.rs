use crate::app::{
    FeedTab, MilwhyApp, Page, ShowcaseEditDraft, ShowcasePublishDraft, ThemePublishDraft, ToastKind,
};
use crate::core::ely::open_browser_url;
use crate::core::milwhy_api::{MILWHY_PROFILE_URL, MILWHY_SITE_URL};
use crate::core::storage::pick_image_file;
use crate::i18n::Strings;
use crate::models::account::AccountType;
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, icon_button, styled_input,
    Palette,
};
use crate::ui::icons::{self, Icon};
use egui::{Color32, CornerRadius, Pos2, Rect, RichText, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    let Some(me) = app.milwhy_user.clone() else {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (ir, _) =
                            ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            ir,
                            CornerRadius::same(10),
                            p.accent.gamma_multiply(0.18),
                        );
                        icons::draw(ui.painter(), ir.shrink(7.0), Icon::Globe, p.accent, 1.7);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new("Лента доступна для аккаунтов Milwhy")
                                    .font(bold_font(15.0))
                                    .color(p.text),
                            );
                            ui.label(
                                RichText::new(
                                    "Зарегистрируйтесь или войдите в аккаунт Milwhy, чтобы открывать витрину сборок, лайкать, подписываться, просматривать профили и достижения.",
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
                        blend(p.accent, Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        app.page = Page::Accounts;
                    }
                });
            });
        return;
    };

    // Top tab switcher
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        let is_builds = app.feed_tab == FeedTab::Builds;
        if action_button(
            ui,
            Some(Icon::Mods),
            "Витрина сборок",
            Vec2::new(152.0, 34.0),
            if is_builds { p.accent_deep } else { p.surface },
            p.card_hover,
            if is_builds { p.accent } else { p.text_muted },
            Some(if is_builds { p.accent } else { p.border }),
            true,
        )
        .clicked()
        {
            app.feed_tab = FeedTab::Builds;
            if app.showcase_list.is_empty() && !app.showcase_busy {
                app.refresh_showcase();
            }
        }
        let is_activity = app.feed_tab == FeedTab::Activity;
        if action_button(
            ui,
            Some(Icon::Sparkles),
            "Лента активности",
            Vec2::new(166.0, 34.0),
            if is_activity { p.accent_deep } else { p.surface },
            p.card_hover,
            if is_activity { p.accent } else { p.text_muted },
            Some(if is_activity { p.accent } else { p.border }),
            true,
        )
        .clicked()
        {
            app.feed_tab = FeedTab::Activity;
            if !app.activity_loaded_once && !app.activity_busy {
                app.refresh_activity_feed();
            }
        }
        let is_profiles = app.feed_tab == FeedTab::Profiles;
        if action_button(
            ui,
            Some(Icon::Accounts),
            "Профили",
            Vec2::new(118.0, 34.0),
            if is_profiles { p.accent_deep } else { p.surface },
            p.card_hover,
            if is_profiles { p.accent } else { p.text_muted },
            Some(if is_profiles { p.accent } else { p.border }),
            true,
        )
        .clicked()
        {
            app.feed_tab = FeedTab::Profiles;
        }
        let is_messages = app.feed_tab == FeedTab::Messages;
        let msg_lbl = if app.dm_unread_total > 0 {
            format!("Сообщения ({})", app.dm_unread_total.min(99))
        } else {
            "Сообщения".to_string()
        };
        if action_button(
            ui,
            Some(Icon::Milwhy),
            &msg_lbl,
            Vec2::new(if app.dm_unread_total > 0 { 154.0 } else { 128.0 }, 34.0),
            if is_messages { p.accent_deep } else { p.surface },
            p.card_hover,
            if is_messages { p.accent } else { p.text_muted },
            Some(if is_messages { p.accent } else { p.border }),
            true,
        )
        .clicked()
        {
            app.feed_tab = FeedTab::Messages;
            app.refresh_dm_conversations();
            if !app.dm_active_peer.is_empty() {
                let peer = app.dm_active_peer.clone();
                app.open_dm_peer(peer);
            }
        }
        let is_themes = app.feed_tab == FeedTab::Themes;
        if action_button(
            ui,
            Some(Icon::Palette),
            "Темы сообщества",
            Vec2::new(164.0, 34.0),
            if is_themes { p.accent_deep } else { p.surface },
            p.card_hover,
            if is_themes { p.accent } else { p.text_muted },
            Some(if is_themes { p.accent } else { p.border }),
            true,
        )
        .clicked()
        {
            app.feed_tab = FeedTab::Themes;
            if app.themes_list.is_empty() && !app.themes_busy {
                app.refresh_themes();
            }
        }
    });
    ui.add_space(10.0);

    match app.feed_tab {
        FeedTab::Builds => show_showcase_tab(app, ui, p, &me),
        FeedTab::Activity => show_activity_tab(app, ui, p),
        FeedTab::Profiles => show_profiles_tab(app, ui, p, s, &me),
        FeedTab::Messages => show_messages_tab(app, ui, p),
        FeedTab::Themes => show_themes_tab(app, ui, p),
    }

    show_publish_modal(app, ui.ctx(), p);
    show_edit_modal(app, ui.ctx(), p);
    show_delete_confirm_modal(app, ui.ctx(), p);
    show_theme_publish_modal(app, ui.ctx(), p);
}

fn show_showcase_tab(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    _me: &crate::core::milwhy_api::ApiUser,
) {
    if app.milwhy_access_token.is_some()
        && app.showcase_list.is_empty()
        && !app.showcase_busy
        && app.showcase_error.is_none()
        && app.showcase_quota.is_none()
    {
        app.refresh_showcase();
    }

    if let Some(detail) = app.showcase_detail.clone() {
        show_showcase_detail(app, ui, p, detail);
        return;
    }

    let mut do_refresh = false;
    let mut new_sort: Option<String> = None;
    let mut open_code: Option<String> = None;
    let mut like_code: Option<String> = None;
    let mut follow_user: Option<String> = None;
    let mut install_code: Option<String> = None;
    let mut copy_url: Option<String> = None;
    let mut open_author: Option<String> = None;
    let mut open_publish = false;
    let mut delete_code: Option<String> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Публичная витрина сборок")
                            .font(bold_font(15.0))
                            .color(p.text),
                    );
                    if let Some(ref q) = app.showcase_quota {
                        let q_txt = if q.unlimited {
                            format!("Выложено: {} / ∞", q.used)
                        } else {
                            format!("Выложено: {} / {}", q.used, q.limit.unwrap_or(1))
                        };
                        draw_badge(ui, &q_txt, p.accent, p.accent_soft);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_pub = app
                            .showcase_quota
                            .as_ref()
                            .map(|q| q.can_publish)
                            .unwrap_or(true);
                        if action_button(
                            ui,
                            Some(Icon::Plus),
                            "Выложить сборку",
                            Vec2::new(158.0, 32.0),
                            if can_pub { p.accent } else { p.card },
                            blend(p.accent, Color32::WHITE, 0.14),
                            if can_pub { p.accent_text } else { p.text_dim },
                            if can_pub { None } else { Some(p.border) },
                            can_pub,
                        )
                        .clicked()
                        {
                            open_publish = true;
                        }
                        if action_button(
                            ui,
                            Some(Icon::Refresh),
                            "Обновить",
                            Vec2::new(104.0, 32.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.showcase_busy,
                        )
                        .clicked()
                        {
                            do_refresh = true;
                        }
                    });
                });

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (slug, lbl) in [
                        ("popular", "Популярные"),
                        ("new", "Новые"),
                        ("following", "Подписки"),
                    ] {
                        let active = app.showcase_sort == slug;
                        if action_button(
                            ui,
                            None,
                            lbl,
                            Vec2::new(108.0, 28.0),
                            if active { p.accent_deep } else { p.surface },
                            p.card_hover,
                            if active { p.accent } else { p.text_muted },
                            Some(if active { p.accent } else { p.border }),
                            true,
                        )
                        .clicked()
                            && !active
                        {
                            new_sort = Some(slug.to_string());
                        }
                    }

                    let search_w = (ui.available_width() - 102.0).max(150.0);
                    let resp = styled_input(ui, &mut app.showcase_search, search_w, false, p);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if action_button(
                        ui,
                        None,
                        "Найти",
                        Vec2::new(84.0, 32.0),
                        p.surface,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        !app.showcase_busy,
                    )
                    .clicked()
                        || enter
                    {
                        do_refresh = true;
                    }
                });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("По ссылке/коду:")
                            .size(11.5)
                            .color(p.text_muted),
                    );
                    let cw = (ui.available_width() - 140.0).max(140.0);
                    styled_input(ui, &mut app.showcase_install_code, cw, false, p);
                    if action_button(
                        ui,
                        Some(Icon::Download),
                        "Установить",
                        Vec2::new(122.0, 32.0),
                        p.surface,
                        p.card_hover,
                        p.accent,
                        Some(p.accent.gamma_multiply(0.45)),
                        !app.share_busy && !app.showcase_install_code.trim().is_empty(),
                    )
                    .clicked()
                    {
                        install_code = Some(app.showcase_install_code.clone());
                    }
                });
            });

            ui.add_space(12.0);

            if app.showcase_busy && app.showcase_list.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Загрузка витрины сборок...")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                    });
                });
            } else if let Some(err) = app.showcase_error.clone() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(err).size(12.5).color(p.danger));
                });
            } else if app.showcase_list.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(if app.showcase_sort == "following" {
                            "Нет сборок от авторов, на которых вы подписаны."
                        } else {
                            "Сборок пока нет. Нажмите «Выложить сборку», чтобы стать первым!"
                        })
                        .size(12.5)
                        .color(p.text_muted),
                    );
                });
            } else {
                let list = app.showcase_list.clone();
                for b in &list {
                    let av_tex = b
                        .avatar_url
                        .as_deref()
                        .and_then(|u| app.showcase_textures.get(u))
                        .cloned();
                    let bn_tex = b
                        .banner_url
                        .as_deref()
                        .and_then(|u| app.showcase_textures.get(u))
                        .cloned();

                    egui::Frame::new()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            let w = ui.available_width();
                            if let Some(tex) = bn_tex {
                                let (br, _) =
                                    ui.allocate_exact_size(Vec2::new(w, 84.0), egui::Sense::hover());
                                ui.painter().image(
                                    tex.id(),
                                    br,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            egui::Frame::new()
                                .inner_margin(egui::Margin::symmetric(14, 12))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let (ar, _) = ui.allocate_exact_size(
                                            Vec2::splat(52.0),
                                            egui::Sense::hover(),
                                        );
                                        if let Some(tex) = av_tex {
                                            ui.painter().image(
                                                tex.id(),
                                                ar,
                                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                                Color32::WHITE,
                                            );
                                        } else {
                                            crate::ui::paint_build_icon(
                                                ui.painter(),
                                                ar,
                                                app,
                                                "",
                                                p,
                                            );
                                        }
                                        ui.add_space(6.0);
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                let title_resp = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(&b.name)
                                                            .font(bold_font(15.0))
                                                            .color(p.text),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                );
                                                if title_resp.hovered() {
                                                    ui.ctx().set_cursor_icon(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                }
                                                if title_resp.clicked() {
                                                    open_code = Some(b.code.clone());
                                                }
                                                draw_badge(
                                                    ui,
                                                    &format!(
                                                        "{} {}",
                                                        b.loader.to_uppercase(),
                                                        b.mc_version
                                                    ),
                                                    p.accent,
                                                    p.accent_soft,
                                                );
                                                draw_badge(
                                                    ui,
                                                    &format!("{} модов", b.mod_count),
                                                    p.text_muted,
                                                    p.surface,
                                                );
                                            });
                                            ui.horizontal_wrapped(|ui| {
                                                let author_resp = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!("от {}", b.owner_name))
                                                            .size(11.5)
                                                            .color(p.text_muted),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                );
                                                if author_resp.clicked() {
                                                    open_author = Some(b.owner_name.clone());
                                                }
                                                if b.owner_is_owner || b.owner_has_plus {
                                                    crate::ui::draw_plus_badge(ui);
                                                }
                                                ui.label(
                                                    RichText::new(format!(
                                                        "· Лайки: {} · Комменты: {} · Установки: {}",
                                                        b.likes_count,
                                                        b.comments_count,
                                                        b.installs_count
                                                    ))
                                                    .size(11.0)
                                                    .color(p.text_dim),
                                                );
                                            });
                                            if !b.summary.trim().is_empty() {
                                                ui.label(
                                                    RichText::new(&b.summary)
                                                        .size(12.0)
                                                        .color(p.text_muted),
                                                );
                                            }
                                        });
                                    });

                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                                        if action_button(
                                            ui,
                                            Some(Icon::Download),
                                            "Установить",
                                            Vec2::new(118.0, 30.0),
                                            p.accent,
                                            blend(p.accent, Color32::WHITE, 0.14),
                                            p.accent_text,
                                            None,
                                            !app.share_busy,
                                        )
                                        .clicked()
                                        {
                                            install_code = Some(b.code.clone());
                                        }
                                        if action_button(
                                            ui,
                                            None,
                                            &format!("♥ {}", b.likes_count),
                                            Vec2::new(68.0, 30.0),
                                            if b.liked_by_me {
                                                p.danger.gamma_multiply(0.22)
                                            } else {
                                                p.surface
                                            },
                                            p.danger.gamma_multiply(0.28),
                                            if b.liked_by_me { p.danger } else { p.text_muted },
                                            Some(if b.liked_by_me { p.danger } else { p.border }),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            like_code = Some(b.code.clone());
                                        }
                                        if !b.is_mine
                                            && action_button(
                                                ui,
                                                None,
                                                if b.author_followed {
                                                    "Вы подписаны"
                                                } else {
                                                    "Подписаться"
                                                },
                                                Vec2::new(118.0, 30.0),
                                                if b.author_followed {
                                                    p.accent_deep
                                                } else {
                                                    p.surface
                                                },
                                                p.card_hover,
                                                if b.author_followed {
                                                    p.accent
                                                } else {
                                                    p.text
                                                },
                                                Some(p.border),
                                                true,
                                            )
                                            .clicked()
                                        {
                                            follow_user = Some(b.owner_name.clone());
                                        }
                                        if action_button(
                                            ui,
                                            None,
                                            "Открыть",
                                            Vec2::new(88.0, 30.0),
                                            p.surface,
                                            p.card_hover,
                                            p.text,
                                            Some(p.border_bright),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            open_code = Some(b.code.clone());
                                        }
                                        if action_button(
                                            ui,
                                            Some(Icon::Copy),
                                            "Ссылка",
                                            Vec2::new(86.0, 30.0),
                                            p.surface,
                                            p.card_hover,
                                            p.text_muted,
                                            Some(p.border),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            copy_url = Some(b.url.clone());
                                        }
                                        if b.can_manage
                                            && icon_button(
                                                ui,
                                                Icon::Trash,
                                                30.0,
                                                p,
                                                p.danger,
                                                p.surface,
                                                p.danger.gamma_multiply(0.18),
                                                "Удалить сборку",
                                            )
                                            .clicked()
                                        {
                                            delete_code = Some(b.code.clone());
                                        }
                                    });
                                });
                        });
                    ui.add_space(10.0);
                }
            }
            ui.add_space(18.0);
        });

    if let Some(s) = new_sort {
        app.showcase_sort = s;
        app.refresh_showcase();
    } else if do_refresh {
        app.refresh_showcase();
    }
    if open_publish {
        let first_id = app
            .versions
            .iter()
            .find(|v| v.installed)
            .map(|v| v.id.clone())
            .unwrap_or_default();
        app.showcase_publish = ShowcasePublishDraft {
            open: true,
            source_build_id: first_id.clone(),
            name: first_id,
            ..Default::default()
        };
    }
    if let Some(c) = open_code {
        app.open_showcase_detail(c);
    }
    if let Some(c) = like_code {
        app.start_showcase_like(c);
    }
    if let Some(u) = follow_user {
        app.start_showcase_follow(u);
    }
    if let Some(c) = install_code {
        app.start_showcase_install(c);
    }
    if let Some(url) = copy_url {
        ui.ctx().copy_text(url);
        app.toast("Ссылка на сборку скопирована", ToastKind::Success);
    }
    if let Some(u) = open_author {
        app.open_feed_profile(u);
    }
    if let Some(c) = delete_code {
        app.showcase_confirm_delete = Some(c);
    }
}

fn show_showcase_detail(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    b: crate::core::milwhy_api::ShowcaseBuild,
) {
    let mut go_back = false;
    let mut like = false;
    let mut follow = false;
    let mut install = false;
    let mut open_author = false;
    let mut open_edit = false;
    let mut open_delete = false;
    let mut upload_kind: Option<&'static str> = None;
    let mut del_img_id: Option<i64> = None;
    let mut send_comment = false;
    let mut del_cmt_id: Option<i64> = None;
    let mut mod_cmt: Option<(i64, &'static str)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    None,
                    "← Назад к витрине",
                    Vec2::new(148.0, 30.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border_bright),
                    true,
                )
                .clicked()
                {
                    go_back = true;
                }
                if app.showcase_detail_busy {
                    ui.spinner();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        Some(Icon::Copy),
                        "Копировать ссылку",
                        Vec2::new(152.0, 30.0),
                        p.surface,
                        p.card_hover,
                        p.text,
                        Some(p.border),
                        true,
                    )
                    .clicked()
                    {
                        ui.ctx().copy_text(b.url.clone());
                        app.toast("Ссылка скопирована", ToastKind::Success);
                    }
                });
            });
            ui.add_space(10.0);

            let bn_tex = b
                .banner_url
                .as_deref()
                .and_then(|u| app.showcase_textures.get(u))
                .cloned();
            let av_tex = b
                .avatar_url
                .as_deref()
                .and_then(|u| app.showcase_textures.get(u))
                .cloned();

            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.0_f32, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(egui::Margin::ZERO)
                .show(ui, |ui| {
                    let w = ui.available_width();
                    let (br, _) = ui.allocate_exact_size(Vec2::new(w, 130.0), egui::Sense::hover());
                    if let Some(tex) = bn_tex {
                        ui.painter().image(
                            tex.id(),
                            br,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            br,
                            CornerRadius {
                                nw: 12,
                                ne: 12,
                                sw: 0,
                                se: 0,
                            },
                            blend(p.surface, p.accent_deep, 0.5),
                        );
                    }

                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                let (ar, _) =
                                    ui.allocate_exact_size(Vec2::splat(64.0), egui::Sense::hover());
                                if let Some(tex) = av_tex {
                                    ui.painter().image(
                                        tex.id(),
                                        ar,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    crate::ui::paint_build_icon(ui.painter(), ar, app, "", p);
                                }
                                ui.add_space(10.0);
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&b.name)
                                                .font(bold_font(19.0))
                                                .color(p.text),
                                        );
                                        draw_badge(
                                            ui,
                                            &format!("{} {}", b.loader.to_uppercase(), b.mc_version),
                                            p.accent,
                                            p.accent_soft,
                                        );
                                        draw_badge(ui, &format!("Код: {}", b.code), p.info, p.surface);
                                    });
                                    ui.horizontal_wrapped(|ui| {
                                        let ar_lbl = ui.add(
                                            egui::Label::new(
                                                RichText::new(format!("Автор: {}", b.owner_name))
                                                    .size(12.0)
                                                    .color(p.text_muted),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if ar_lbl.clicked() {
                                            open_author = true;
                                        }
                                        if b.owner_is_owner || b.owner_has_plus {
                                            crate::ui::draw_plus_badge(ui);
                                        }
                                        ui.label(
                                            RichText::new(format!(
                                                "· {} модов · {} установок",
                                                b.mod_count, b.installs_count
                                            ))
                                            .size(11.5)
                                            .color(p.text_dim),
                                        );
                                    });
                                });
                            });

                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                if action_button(
                                    ui,
                                    Some(Icon::Download),
                                    "Установить сборку",
                                    Vec2::new(164.0, 34.0),
                                    p.accent,
                                    blend(p.accent, Color32::WHITE, 0.14),
                                    p.accent_text,
                                    None,
                                    !app.share_busy,
                                )
                                .clicked()
                                {
                                    install = true;
                                }
                                if action_button(
                                    ui,
                                    None,
                                    &format!("♥ Нравится ({})", b.likes_count),
                                    Vec2::new(138.0, 34.0),
                                    if b.liked_by_me {
                                        p.danger.gamma_multiply(0.22)
                                    } else {
                                        p.surface
                                    },
                                    p.danger.gamma_multiply(0.28),
                                    if b.liked_by_me { p.danger } else { p.text },
                                    Some(if b.liked_by_me { p.danger } else { p.border }),
                                    true,
                                )
                                .clicked()
                                {
                                    like = true;
                                }
                                if !b.is_mine
                                    && action_button(
                                        ui,
                                        None,
                                        if b.author_followed {
                                            "Отписаться"
                                        } else {
                                            "Подписаться"
                                        },
                                        Vec2::new(124.0, 34.0),
                                        if b.author_followed {
                                            p.accent_deep
                                        } else {
                                            p.surface
                                        },
                                        p.card_hover,
                                        if b.author_followed {
                                            p.accent
                                        } else {
                                            p.text
                                        },
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                {
                                    follow = true;
                                }
                                if b.can_manage {
                                    if action_button(
                                        ui,
                                        Some(Icon::Sliders),
                                        "Изменить",
                                        Vec2::new(104.0, 34.0),
                                        p.surface,
                                        p.card_hover,
                                        p.text,
                                        Some(p.border_bright),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        open_edit = true;
                                    }
                                    if action_button(
                                        ui,
                                        Some(Icon::Trash),
                                        "Удалить",
                                        Vec2::new(98.0, 34.0),
                                        p.surface,
                                        p.danger.gamma_multiply(0.2),
                                        p.danger,
                                        Some(p.danger.gamma_multiply(0.4)),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        open_delete = true;
                                    }
                                }
                            });

                            if b.can_manage {
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    if action_button(
                                        ui,
                                        None,
                                        "Аватарка",
                                        Vec2::new(96.0, 28.0),
                                        p.surface,
                                        p.card_hover,
                                        p.text_muted,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        upload_kind = Some("avatar");
                                    }
                                    if action_button(
                                        ui,
                                        None,
                                        "Шапка",
                                        Vec2::new(82.0, 28.0),
                                        p.surface,
                                        p.card_hover,
                                        p.text_muted,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                    {
                                        upload_kind = Some("banner");
                                    }
                                    if b.images.len() < 6
                                        && action_button(
                                            ui,
                                            Some(Icon::Plus),
                                            &format!("Скриншот ({}/6)", b.images.len()),
                                            Vec2::new(146.0, 28.0),
                                            p.surface,
                                            p.card_hover,
                                            p.text_muted,
                                            Some(p.border),
                                            true,
                                        )
                                        .clicked()
                                    {
                                        upload_kind = Some("gallery");
                                    }
                                });
                            }

                            if !b.summary.trim().is_empty() {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(&b.summary)
                                        .font(bold_font(12.5))
                                        .color(p.accent),
                                );
                            }
                            if !b.description.trim().is_empty() {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(&b.description)
                                        .size(12.2)
                                        .color(p.text),
                                );
                            }
                        });
                });

            if !b.images.is_empty() {
                ui.add_space(12.0);
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!("Скриншоты ({})", b.images.len()))
                            .font(bold_font(14.0))
                            .color(p.text),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                        for img in &b.images {
                            ui.vertical(|ui| {
                                let (ir, _) = ui.allocate_exact_size(
                                    Vec2::new(220.0, 124.0),
                                    egui::Sense::hover(),
                                );
                                if let Some(tex) = app.showcase_textures.get(&img.url) {
                                    ui.painter().image(
                                        tex.id(),
                                        ir,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().rect_filled(ir, CornerRadius::same(8), p.surface);
                                }
                                if b.can_manage
                                    && action_button(
                                        ui,
                                        Some(Icon::Trash),
                                        "Убрать",
                                        Vec2::new(84.0, 24.0),
                                        p.surface,
                                        p.danger.gamma_multiply(0.2),
                                        p.danger,
                                        Some(p.border),
                                        true,
                                    )
                                    .clicked()
                                {
                                    del_img_id = Some(img.id);
                                }
                            });
                        }
                    });
                });
            }

            if !b.projects.is_empty() {
                ui.add_space(12.0);
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(format!("Моды в сборке ({})", b.projects.len()))
                            .font(bold_font(14.0))
                            .color(p.text),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for proj in b.projects.iter().take(60) {
                            let title = proj
                                .get("title")
                                .and_then(|x| x.as_str())
                                .or_else(|| proj.get("filename").and_then(|x| x.as_str()))
                                .unwrap_or("Mod");
                            let src = proj.get("source").and_then(|x| x.as_str()).unwrap_or("");
                            let col = if src == "curseforge" { p.warning } else { p.success };
                            draw_badge(ui, title, col, p.surface);
                        }
                    });
                });
            }

            ui.add_space(12.0);
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Комментарии ({})", b.comments.len()))
                        .font(bold_font(14.0))
                        .color(p.text),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let iw = (ui.available_width() - 122.0).max(160.0);
                    let resp = styled_input(ui, &mut app.showcase_comment_input, iw, false, p);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if action_button(
                        ui,
                        None,
                        "Отправить",
                        Vec2::new(108.0, 34.0),
                        p.accent,
                        blend(p.accent, Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        !app.showcase_comment_busy && !app.showcase_comment_input.trim().is_empty(),
                    )
                    .clicked()
                        || enter
                    {
                        send_comment = true;
                    }
                });
                if let Some(ref cerr) = app.showcase_comment_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(cerr).size(11.5).color(p.danger));
                }
                ui.add_space(8.0);
                if b.comments.is_empty() {
                    ui.label(
                        RichText::new("Комментариев пока нет. Будьте первым!")
                            .size(12.0)
                            .color(p.text_dim),
                    );
                }
                for c in &b.comments {
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if c.status == "hidden" {
                                p.danger.gamma_multiply(0.45)
                            } else {
                                p.border
                            },
                        ))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(egui::Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&c.username)
                                        .font(bold_font(12.2))
                                        .color(p.text),
                                );
                                if c.user_is_owner || c.user_has_plus {
                                    crate::ui::draw_plus_badge(ui);
                                }
                                if c.status == "hidden" {
                                    draw_badge(
                                        ui,
                                        "СКРЫТ",
                                        p.danger,
                                        p.danger.gamma_multiply(0.16),
                                    );
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if c.can_delete
                                            && icon_button(
                                                ui,
                                                Icon::Trash,
                                                24.0,
                                                p,
                                                p.danger,
                                                p.card,
                                                p.danger.gamma_multiply(0.2),
                                                "Удалить комментарий",
                                            )
                                            .clicked()
                                        {
                                            del_cmt_id = Some(c.id);
                                        }
                                        if c.can_moderate
                                            && action_button(
                                                ui,
                                                None,
                                                if c.status == "hidden" {
                                                    "Показать"
                                                } else {
                                                    "Скрыть"
                                                },
                                                Vec2::new(78.0, 24.0),
                                                p.card,
                                                p.card_hover,
                                                p.warning,
                                                Some(p.border),
                                                true,
                                            )
                                            .clicked()
                                        {
                                            mod_cmt = Some((
                                                c.id,
                                                if c.status == "hidden" { "show" } else { "hide" },
                                            ));
                                        }
                                    },
                                );
                            });
                            ui.add_space(3.0);
                            ui.label(RichText::new(&c.body).size(12.0).color(p.text_muted));
                        });
                    ui.add_space(5.0);
                }
            });
            ui.add_space(20.0);
        });

    if go_back {
        app.showcase_detail = None;
    }
    if like {
        app.start_showcase_like(b.code.clone());
    }
    if follow {
        app.start_showcase_follow(b.owner_name.clone());
    }
    if install {
        app.start_showcase_install(b.code.clone());
    }
    if open_author {
        app.open_feed_profile(b.owner_name.clone());
    }
    if open_edit {
        app.showcase_edit = ShowcaseEditDraft {
            open: true,
            code: b.code.clone(),
            name: b.name.clone(),
            summary: b.summary.clone(),
            description: b.description.clone(),
            busy: false,
        };
    }
    if open_delete {
        app.showcase_confirm_delete = Some(b.code.clone());
    }
    if let Some(kind) = upload_kind {
        app.start_showcase_upload_media(b.code.clone(), kind);
    }
    if let Some(id) = del_img_id {
        app.start_showcase_delete_image(b.code.clone(), id);
    }
    if send_comment {
        app.start_showcase_comment(b.code.clone());
    }
    if let Some(cid) = del_cmt_id {
        app.start_showcase_delete_comment(b.code.clone(), cid);
    }
    if let Some((cid, act)) = mod_cmt {
        app.start_showcase_moderate_comment(b.code.clone(), cid, act);
    }
}

fn show_publish_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.showcase_publish.open {
        return;
    }
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("showcase_pub_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(175));
        });

    let installed_ids: Vec<String> = app
        .versions
        .iter()
        .filter(|v| v.installed)
        .map(|v| v.id.clone())
        .collect();
    let mut close = false;
    let mut submit = false;

    egui::Window::new("showcase_pub_win")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 520.0))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.2_f32, p.border_bright))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Выложить сборку в витрину")
                    .font(bold_font(16.0))
                    .color(p.text),
            );
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .max_height(410.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.label(RichText::new("Установленная сборка:").size(11.5).color(p.text_muted));
                    egui::ComboBox::from_id_salt("pub_build_sel")
                        .width(ui.available_width())
                        .selected_text(if app.showcase_publish.source_build_id.is_empty() {
                            "Выберите сборку"
                        } else {
                            &app.showcase_publish.source_build_id
                        })
                        .show_ui(ui, |ui| {
                            for id in &installed_ids {
                                if ui
                                    .selectable_label(
                                        app.showcase_publish.source_build_id == *id,
                                        id,
                                    )
                                    .clicked()
                                {
                                    app.showcase_publish.source_build_id = id.clone();
                                    if app.showcase_publish.name.trim().is_empty() {
                                        app.showcase_publish.name = id.clone();
                                    }
                                }
                            }
                        });
                    ui.add_space(8.0);
                    ui.label(RichText::new("Название:").size(11.5).color(p.text_muted));
                    styled_input(
                        ui,
                        &mut app.showcase_publish.name,
                        ui.available_width(),
                        false,
                        p,
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new("Краткое описание:").size(11.5).color(p.text_muted));
                    styled_input(
                        ui,
                        &mut app.showcase_publish.summary,
                        ui.available_width(),
                        false,
                        p,
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new("Полное описание:").size(11.5).color(p.text_muted));
                    ui.add_sized(
                        [ui.available_width(), 92.0],
                        egui::TextEdit::multiline(&mut app.showcase_publish.description)
                            .desired_rows(4),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        let av_lbl = app
                            .showcase_publish
                            .avatar_path
                            .as_ref()
                            .and_then(|x| x.file_name())
                            .map(|x| x.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Аватарка".to_string());
                        if action_button(
                            ui,
                            None,
                            &av_lbl,
                            Vec2::new(124.0, 28.0),
                            p.card,
                            p.card_hover,
                            p.text,
                            Some(p.border),
                            true,
                        )
                        .clicked()
                        {
                            app.showcase_publish.avatar_path = pick_image_file();
                        }
                        let bn_lbl = app
                            .showcase_publish
                            .banner_path
                            .as_ref()
                            .and_then(|x| x.file_name())
                            .map(|x| x.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Шапка".to_string());
                        if action_button(
                            ui,
                            None,
                            &bn_lbl,
                            Vec2::new(124.0, 28.0),
                            p.card,
                            p.card_hover,
                            p.text,
                            Some(p.border),
                            true,
                        )
                        .clicked()
                        {
                            app.showcase_publish.banner_path = pick_image_file();
                        }
                        if app.showcase_publish.gallery_paths.len() < 6
                            && action_button(
                                ui,
                                Some(Icon::Plus),
                                &format!(
                                    "Картинка ({}/6)",
                                    app.showcase_publish.gallery_paths.len()
                                ),
                                Vec2::new(146.0, 28.0),
                                p.card,
                                p.card_hover,
                                p.text,
                                Some(p.border),
                                true,
                            )
                            .clicked()
                        {
                            if let Some(fp) = pick_image_file() {
                                app.showcase_publish.gallery_paths.push(fp);
                            }
                        }
                    });

                    if let Some(ref err) = app.showcase_publish.error {
                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(p.danger.gamma_multiply(0.14))
                            .stroke(Stroke::new(1.0_f32, p.danger))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(err).size(12.0).color(p.danger));
                                if !app.showcase_publish.missing_mods.is_empty() {
                                    ui.add_space(4.0);
                                    for m in app.showcase_publish.missing_mods.iter().take(20) {
                                        ui.label(
                                            RichText::new(format!("- {}", m))
                                                .size(11.2)
                                                .color(p.text),
                                        );
                                    }
                                }
                            });
                    }
                });

            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    if app.showcase_publish.busy {
                        "Проверка..."
                    } else {
                        "Опубликовать"
                    },
                    Vec2::new(150.0, 34.0),
                    p.accent,
                    blend(p.accent, Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.showcase_publish.busy,
                )
                .clicked()
                {
                    submit = true;
                }
                if app.showcase_publish.busy {
                    ui.spinner();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(
                        ui,
                        None,
                        "Отмена",
                        Vec2::new(96.0, 34.0),
                        p.card,
                        p.card_hover,
                        p.text_muted,
                        Some(p.border),
                        !app.showcase_publish.busy,
                    )
                    .clicked()
                    {
                        close = true;
                    }
                });
            });
        });

    if submit {
        app.start_publish_showcase();
    } else if close {
        app.showcase_publish.open = false;
    }
}

fn show_edit_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.showcase_edit.open {
        return;
    }
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("showcase_edit_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(170));
        });
    let mut close = false;
    let mut save = false;
    egui::Window::new("showcase_edit_win")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(500.0, 340.0))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.2_f32, p.border_bright))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Редактировать сборку")
                    .font(bold_font(15.5))
                    .color(p.text),
            );
            ui.add_space(8.0);
            ui.label(RichText::new("Название:").size(11.5).color(p.text_muted));
            styled_input(ui, &mut app.showcase_edit.name, ui.available_width(), false, p);
            ui.add_space(6.0);
            ui.label(RichText::new("Краткое описание:").size(11.5).color(p.text_muted));
            styled_input(ui, &mut app.showcase_edit.summary, ui.available_width(), false, p);
            ui.add_space(6.0);
            ui.label(RichText::new("Полное описание:").size(11.5).color(p.text_muted));
            ui.add_sized(
                [ui.available_width(), 96.0],
                egui::TextEdit::multiline(&mut app.showcase_edit.description).desired_rows(4),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    "Сохранить",
                    Vec2::new(124.0, 34.0),
                    p.accent,
                    blend(p.accent, Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.showcase_edit.busy,
                )
                .clicked()
                {
                    save = true;
                }
                if action_button(
                    ui,
                    None,
                    "Отмена",
                    Vec2::new(96.0, 34.0),
                    p.card,
                    p.card_hover,
                    p.text_muted,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    close = true;
                }
            });
        });
    if save {
        app.start_showcase_save_edit();
    } else if close {
        app.showcase_edit.open = false;
    }
}

fn show_delete_confirm_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    let Some(code) = app.showcase_confirm_delete.clone() else {
        return;
    };
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("showcase_del_dim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(170));
        });
    let mut confirm = false;
    let mut cancel = false;
    egui::Window::new("showcase_del_win")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(380.0, 150.0))
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.2_f32, p.danger))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Удалить сборку из витрины?")
                    .font(bold_font(15.0))
                    .color(p.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("Код: {}", code))
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Trash),
                    "Да, удалить",
                    Vec2::new(124.0, 32.0),
                    p.danger,
                    blend(p.danger, Color32::WHITE, 0.14),
                    Color32::WHITE,
                    None,
                    true,
                )
                .clicked()
                {
                    confirm = true;
                }
                if action_button(
                    ui,
                    None,
                    "Отмена",
                    Vec2::new(96.0, 32.0),
                    p.card,
                    p.card_hover,
                    p.text,
                    Some(p.border),
                    true,
                )
                .clicked()
                {
                    cancel = true;
                }
            });
        });
    if confirm {
        app.start_showcase_delete_build(code);
    } else if cancel {
        app.showcase_confirm_delete = None;
    }
}

fn show_activity_tab(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    if app.milwhy_access_token.is_some()
        && !app.activity_loaded_once
        && !app.activity_busy
        && app.activity_error.is_none()
    {
        app.refresh_activity_feed();
    }

    let mut do_refresh = false;
    let mut new_filter: Option<String> = None;
    let mut open_profile: Option<String> = None;
    let mut open_build: Option<String> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Лента активности друзей")
                            .font(bold_font(15.0))
                            .color(p.text),
                    );
                    draw_badge(
                        ui,
                        &format!("Друзей: {}", app.activity_friends_count),
                        p.info,
                        p.info.gamma_multiply(0.15),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(
                            ui,
                            Some(Icon::Refresh),
                            "Обновить",
                            Vec2::new(104.0, 30.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.activity_busy,
                        )
                        .clicked()
                        {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (slug, lbl, w) in [
                        ("all", "Всё", 68.0),
                        ("achievement", "Достижения", 112.0),
                        ("build", "Новые сборки", 122.0),
                        ("screenshot", "Скриншоты", 104.0),
                        ("playtime", "Время в игре", 122.0),
                    ] {
                        let active = app.activity_filter == slug;
                        if action_button(
                            ui,
                            None,
                            lbl,
                            Vec2::new(w, 28.0),
                            if active { p.accent_deep } else { p.surface },
                            p.card_hover,
                            if active { p.accent } else { p.text_muted },
                            Some(if active { p.accent } else { p.border }),
                            true,
                        )
                        .clicked()
                            && !active
                        {
                            new_filter = Some(slug.to_string());
                        }
                    }
                });
            });

            ui.add_space(12.0);

            if app.activity_busy && app.activity_items.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("Загрузка активности друзей...")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                    });
                });
            } else if let Some(err) = app.activity_error.clone() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(err).size(12.5).color(p.danger));
                });
            } else if app.activity_items.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(if app.activity_friends_count == 0 {
                            "Добавьте друзей во вкладке «Друзья», чтобы видеть их достижения, сборки, скриншоты и время в игре."
                        } else {
                            "По выбранному фильтру пока нет событий от друзей."
                        })
                        .size(12.5)
                        .color(p.text_muted),
                    );
                });
            } else {
                let items = app.activity_items.clone();
                for it in &items {
                    let (badge_txt, badge_col) = match it.kind.as_str() {
                        "achievement" => ("ДОСТИЖЕНИЕ", p.warning),
                        "build" => ("СБОРКА", p.accent),
                        "screenshot" => ("СКРИНШОТ", p.info),
                        "playtime" => ("ИГРА", p.success),
                        _ => ("СОБЫТИЕ", p.text_muted),
                    };
                    egui::Frame::new()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(11))
                        .inner_margin(egui::Margin::symmetric(14, 11))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                crate::ui::draw_account_avatar(
                                    ui,
                                    app,
                                    &it.username,
                                    AccountType::Milwhy,
                                    34.0,
                                    p,
                                );
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        let ur = ui.add(
                                            egui::Label::new(
                                                RichText::new(&it.username)
                                                    .font(bold_font(13.2))
                                                    .color(p.text),
                                            )
                                            .sense(egui::Sense::click()),
                                        );
                                        if ur.hovered() {
                                            ui.ctx()
                                                .set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if ur.clicked() {
                                            open_profile = Some(it.username.clone());
                                        }
                                        if it.user_is_owner || it.user_has_plus {
                                            crate::ui::draw_plus_badge(ui);
                                        }
                                        draw_badge(
                                            ui,
                                            badge_txt,
                                            badge_col,
                                            badge_col.gamma_multiply(0.15),
                                        );
                                    });
                                    ui.label(
                                        RichText::new(&it.title)
                                            .font(bold_font(12.5))
                                            .color(p.text),
                                    );
                                    if !it.subtitle.trim().is_empty() {
                                        ui.label(
                                            RichText::new(&it.subtitle)
                                                .size(11.5)
                                                .color(p.text_muted),
                                        );
                                    }
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if !it.build_code.is_empty()
                                            && action_button(
                                                ui,
                                                None,
                                                "Открыть сборку",
                                                Vec2::new(122.0, 28.0),
                                                p.surface,
                                                p.card_hover,
                                                p.accent,
                                                Some(p.accent.gamma_multiply(0.45)),
                                                true,
                                            )
                                            .clicked()
                                        {
                                            open_build = Some(it.build_code.clone());
                                        } else if action_button(
                                            ui,
                                            None,
                                            "Профиль",
                                            Vec2::new(86.0, 28.0),
                                            p.surface,
                                            p.card_hover,
                                            p.text,
                                            Some(p.border),
                                            true,
                                        )
                                        .clicked()
                                        {
                                            open_profile = Some(it.username.clone());
                                        }
                                    },
                                );
                            });

                            if let Some(ref url) = it.image_url {
                                if let Some(tex) = app.showcase_textures.get(url) {
                                    ui.add_space(8.0);
                                    let max_w = ui.available_width().min(420.0);
                                    let aspect = (tex.size()[0] as f32)
                                        / (tex.size()[1].max(1) as f32);
                                    let h = (max_w / aspect.max(0.5)).clamp(100.0, 220.0);
                                    let (ir, _) = ui.allocate_exact_size(
                                        Vec2::new(max_w, h),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().image(
                                        tex.id(),
                                        ir,
                                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                }
                            }
                        });
                    ui.add_space(8.0);
                }
            }
            ui.add_space(18.0);
        });

    if let Some(f) = new_filter {
        app.activity_filter = f;
        app.refresh_activity_feed();
    } else if do_refresh {
        app.refresh_activity_feed();
    }
    if let Some(u) = open_profile {
        app.open_feed_profile(u);
    }
    if let Some(code) = open_build {
        app.open_showcase_detail(code);
    }
}

fn show_profiles_tab(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    _s: &Strings,
    me: &crate::core::milwhy_api::ApiUser,
) {
    if app.milwhy_access_token.is_some() {
        let need_poll = app
            .milwhy_friends_last_poll
            .map(|t| t.elapsed().as_secs() >= 20)
            .unwrap_or(true);
        if need_poll && !app.milwhy_friends_busy {
            app.refresh_milwhy_friends();
        }
        if !app.feed_busy && app.feed_profile.is_none() && app.feed_error.is_none() {
            let init_target = if !app.feed_target.trim().is_empty() {
                app.feed_target.clone()
            } else {
                me.username.clone()
            };
            app.feed_target = init_target;
            app.load_feed_profile();
        }
    }

    let friends = app.milwhy_friends.friends.clone();
    let mut select_user: Option<String> = None;
    let mut do_refresh = false;
    let mut add_friend_nick: Option<String> = None;
    let mut follow_nick: Option<String> = None;
    let mut connect_target: Option<(String, u16, String)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Профили и достижения")
                            .font(bold_font(14.5))
                            .color(p.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if action_button(
                            ui,
                            Some(Icon::Refresh),
                            "Обновить",
                            Vec2::new(108.0, 30.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.feed_busy,
                        )
                        .clicked()
                        {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    let me_selected = app.feed_target.eq_ignore_ascii_case(&me.username)
                        || app.feed_profile.as_ref().is_some_and(|pr| pr.is_self);
                    let me_w = (me.username.chars().count() as f32 * 7.6 + 64.0).clamp(112.0, 220.0);
                    if action_button(
                        ui,
                        Some(Icon::Milwhy),
                        &format!("Я: {}", me.username),
                        Vec2::new(me_w, 30.0),
                        if me_selected { p.accent_deep } else { p.surface },
                        p.card_hover,
                        if me_selected { p.accent } else { p.text },
                        Some(if me_selected { p.accent } else { p.border }),
                        true,
                    )
                    .clicked()
                    {
                        select_user = Some(me.username.clone());
                    }
                    for fr in &friends {
                        let is_sel = app.feed_target.eq_ignore_ascii_case(&fr.username);
                        let dot_col = match fr.presence.status.as_str() {
                            "in_game" => p.success,
                            "online" => p.info,
                            _ => p.text_dim,
                        };
                        let chip = egui::Frame::new()
                            .fill(if is_sel { p.accent_deep } else { p.surface })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if is_sel { p.accent } else { p.border },
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(8, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    let (dr, _) = ui.allocate_exact_size(
                                        Vec2::splat(8.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().circle_filled(dr.center(), 3.2, dot_col);
                                    app.request_skin_with_url(&fr.username, fr.skin_url.clone());
                                    app.request_remote_avatar_url(
                                        &fr.username,
                                        fr.avatar_url.as_deref(),
                                    );
                                    crate::ui::draw_account_avatar(
                                        ui,
                                        app,
                                        &fr.username,
                                        AccountType::Milwhy,
                                        18.0,
                                        p,
                                    );
                                    ui.label(
                                        RichText::new(&fr.username)
                                            .font(bold_font(11.8))
                                            .color(if is_sel { p.accent } else { p.text }),
                                    );
                                    if fr.is_owner || fr.has_plus {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                });
                            });
                        let resp = chip.response.interact(egui::Sense::click());
                        if resp.clicked() {
                            select_user = Some(fr.username.clone());
                        }
                    }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let iw = (ui.available_width() - 126.0).max(160.0);
                    let resp = styled_input(ui, &mut app.feed_search_input, iw, false, p);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if action_button(
                        ui,
                        Some(Icon::Globe),
                        "Открыть",
                        Vec2::new(112.0, 34.0),
                        p.surface,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        !app.feed_search_input.trim().is_empty(),
                    )
                    .clicked()
                        || (enter && !app.feed_search_input.trim().is_empty())
                    {
                        select_user = Some(app.feed_search_input.trim().to_string());
                    }
                });
            });

            ui.add_space(14.0);

            if app.feed_busy && app.feed_profile.is_none() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.add_space(6.0);
                        ui.label(RichText::new("Загрузка профиля...").size(12.5).color(p.text_muted));
                    });
                });
            } else if let Some(err) = app.feed_error.clone() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(err).size(12.5).color(p.danger));
                });
            } else if let Some(prof) = app.feed_profile.clone() {
                let friend_match = friends
                    .iter()
                    .find(|f| f.username.eq_ignore_ascii_case(&prof.username))
                    .cloned();
                let cover_key = format!("cover:{}", prof.username.to_lowercase());
                let cover_tex = app.cover_textures.get(&cover_key).cloned();
                egui::Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.border))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(egui::Margin::ZERO)
                    .show(ui, |ui| {
                        let card_w = ui.available_width();
                        let (banner_rect, _) =
                            ui.allocate_exact_size(Vec2::new(card_w, 112.0), egui::Sense::hover());
                        if let Some(tex) = cover_tex {
                            ui.painter().image(
                                tex.id(),
                                banner_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            ui.painter().rect_filled(
                                banner_rect,
                                CornerRadius {
                                    nw: 12,
                                    ne: 12,
                                    sw: 0,
                                    se: 0,
                                },
                                blend(p.surface, p.accent_deep, 0.55),
                            );
                        }
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 14))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    crate::ui::draw_account_avatar(
                                        ui,
                                        app,
                                        &prof.username,
                                        AccountType::Milwhy,
                                        64.0,
                                        p,
                                    );
                                    ui.add_space(10.0);
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(&prof.username)
                                                    .font(bold_font(19.0))
                                                    .color(p.text),
                                            );
                                            if prof.is_owner || prof.has_plus {
                                                crate::ui::draw_plus_badge(ui);
                                            }
                                            if prof.is_owner {
                                                draw_badge(
                                                    ui,
                                                    "OWNER",
                                                    p.warning,
                                                    p.warning.gamma_multiply(0.16),
                                                );
                                            }
                                        });
                                        ui.label(
                                            RichText::new(&prof.uuid).size(10.0).color(p.text_dim),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Min),
                                        |ui| {
                                            if prof.is_self {
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Globe),
                                                    "Настроить профиль",
                                                    Vec2::new(152.0, 32.0),
                                                    p.accent,
                                                    blend(p.accent, Color32::WHITE, 0.14),
                                                    p.accent_text,
                                                    None,
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    let _ = open_browser_url(MILWHY_SITE_URL);
                                                }
                                            } else {
                                                if action_button(
                                                    ui,
                                                    None,
                                                    if prof.is_following {
                                                        "Отписаться"
                                                    } else {
                                                        "Подписаться"
                                                    },
                                                    Vec2::new(118.0, 32.0),
                                                    if prof.is_following {
                                                        p.accent_deep
                                                    } else {
                                                        p.surface
                                                    },
                                                    p.card_hover,
                                                    if prof.is_following {
                                                        p.accent
                                                    } else {
                                                        p.text
                                                    },
                                                    Some(p.border),
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    follow_nick = Some(prof.username.clone());
                                                }
                                                if let Some(ref fm) = friend_match {
                                                    if fm.presence.status == "in_game"
                                                        && fm.presence.is_public_server
                                                        && fm
                                                            .presence
                                                            .server_host
                                                            .as_deref()
                                                            .is_some_and(|h| !h.is_empty())
                                                        && action_button(
                                                            ui,
                                                            Some(Icon::Play),
                                                            "Подключиться",
                                                            Vec2::new(132.0, 32.0),
                                                            p.accent,
                                                            blend(p.accent, Color32::WHITE, 0.14),
                                                            p.accent_text,
                                                            None,
                                                            true,
                                                        )
                                                        .clicked()
                                                    {
                                                        if let Some(h) =
                                                            fm.presence.server_host.clone()
                                                        {
                                                            connect_target = Some((
                                                                h,
                                                                fm.presence
                                                                    .server_port
                                                                    .unwrap_or(25565),
                                                                fm.presence
                                                                    .mc_version
                                                                    .clone()
                                                                    .unwrap_or_default(),
                                                            ));
                                                        }
                                                    }
                                                } else if prof.can_send_friend_request
                                                    && action_button(
                                                        ui,
                                                        Some(Icon::Plus),
                                                        "В друзья",
                                                        Vec2::new(104.0, 32.0),
                                                        p.accent,
                                                        blend(p.accent, Color32::WHITE, 0.14),
                                                        p.accent_text,
                                                        None,
                                                        true,
                                                    )
                                                    .clicked()
                                                {
                                                    add_friend_nick = Some(prof.username.clone());
                                                }
                                                if action_button(
                                                    ui,
                                                    Some(Icon::Globe),
                                                    "На сайте",
                                                    Vec2::new(96.0, 32.0),
                                                    p.surface,
                                                    p.card_hover,
                                                    p.text,
                                                    Some(p.border_bright),
                                                    true,
                                                )
                                                .clicked()
                                                {
                                                    let _ = open_browser_url(&format!(
                                                        "{}?u={}",
                                                        MILWHY_PROFILE_URL, prof.username
                                                    ));
                                                }
                                            }
                                        },
                                    );
                                });
                                if !prof.is_private {
                                    if !prof.profile_status.trim().is_empty() {
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(&prof.profile_status)
                                                .font(bold_font(12.5))
                                                .color(p.accent),
                                        );
                                    }
                                    if !prof.profile_bio.trim().is_empty() {
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(&prof.profile_bio)
                                                .size(12.0)
                                                .color(p.text_muted),
                                        );
                                    }
                                    ui.add_space(10.0);
                                    let ach_opt = app.feed_achievements.as_ref();
                                    let playtime_h = ach_opt
                                        .map(|a| a.playtime_secs)
                                        .unwrap_or(prof.playtime_secs)
                                        as f64
                                        / 3600.0;
                                    ui.horizontal_wrapped(|ui| {
                                        stat_pill(ui, "Наиграно", &format!("{:.1} ч", playtime_h), p);
                                        stat_pill(
                                            ui,
                                            "Подписчики",
                                            &format!("{}", prof.followers_count),
                                            p,
                                        );
                                        stat_pill(
                                            ui,
                                            "Сборки",
                                            &format!("{}", prof.published_builds_count),
                                            p,
                                        );
                                        stat_pill(
                                            ui,
                                            "Достижения",
                                            &format!(
                                                "{}/{}",
                                                ach_opt.map(|a| a.unlocked_count).unwrap_or(0),
                                                ach_opt.map(|a| a.total).unwrap_or(0)
                                            ),
                                            p,
                                        );
                                    });
                                } else {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new("Профиль скрыт настройками приватности.")
                                            .size(12.5)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                    });

                if !prof.is_private {
                    if let Some(ref data) = app.feed_achievements {
                        ui.add_space(12.0);
                        draw_card_frame(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new(format!("Достижения: {}", prof.username))
                                    .font(bold_font(14.5))
                                    .color(p.text),
                            );
                            ui.add_space(8.0);
                            for ach in &data.achievements {
                                let pct = (ach.progress * 100.0).clamp(0.0, 100.0);
                                egui::Frame::new()
                                    .fill(p.surface)
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if ach.unlocked {
                                            p.success.gamma_multiply(0.45)
                                        } else {
                                            p.border
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(&ach.title)
                                                        .font(bold_font(12.5))
                                                        .color(if ach.unlocked {
                                                            p.text
                                                        } else {
                                                            p.text_muted
                                                        }),
                                                );
                                                ui.label(
                                                    RichText::new(&ach.description)
                                                        .size(11.0)
                                                        .color(p.text_dim),
                                                );
                                            });
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!("{:.0}%", pct))
                                                            .font(bold_font(11.5))
                                                            .color(if ach.unlocked {
                                                                p.success
                                                            } else {
                                                                p.text_muted
                                                            }),
                                                    );
                                                },
                                            );
                                        });
                                    });
                                ui.add_space(5.0);
                            }
                        });
                    }
                }
            }
            ui.add_space(20.0);
        });

    if let Some(target) = select_user {
        app.feed_target = target;
        app.feed_error = None;
        app.load_feed_profile();
    } else if do_refresh {
        app.load_feed_profile();
    }
    if let Some(nick) = add_friend_nick {
        app.start_milwhy_friend_request(nick);
    }
    if let Some(nick) = follow_nick {
        app.start_showcase_follow(nick);
    }
    if let Some((host, port, mc)) = connect_target {
        app.connect_to_friend(host, port, mc);
    }
}

fn stat_pill(ui: &mut egui::Ui, label: &str, value: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 7))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(10.0).color(p.text_dim));
                ui.label(RichText::new(value).font(bold_font(13.0)).color(p.text));
            });
        });
}

fn parse_hex_color(hex: &str, fallback: Color32) -> Color32 {
    let s = hex.trim().trim_start_matches('#');
    if s.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&s[0..2], 16),
            u8::from_str_radix(&s[2..4], 16),
            u8::from_str_radix(&s[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    fallback
}

fn show_messages_tab(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    if app.milwhy_access_token.is_some() {
        let need_poll = app
            .dm_last_poll
            .map(|t| t.elapsed().as_secs() >= 10)
            .unwrap_or(true);
        if need_poll && !app.dm_busy {
            app.refresh_dm_conversations();
        }
    }

    let mut select_peer: Option<String> = None;
    let mut do_refresh = false;
    let mut do_send = false;
    let mut del_msg_id: Option<i64> = None;

    let convs = app.dm_conversations.clone();
    let friends = app.milwhy_friends.friends.clone();
    let active_peer = app.dm_active_peer.clone();
    let messages = app.dm_messages.clone();

    let total_w = ui.available_width();
    let left_w = (total_w * 0.31).clamp(190.0, 270.0);
    let avail_h = ui.available_height().max(320.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        // Left: Conversations + friends list
        ui.allocate_ui_with_layout(
            Vec2::new(left_w, avail_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Чаты")
                                .font(bold_font(14.0))
                                .color(p.text),
                        );
                        if app.dm_unread_total > 0 {
                            draw_badge(
                                ui,
                                &format!("{}", app.dm_unread_total),
                                p.accent_text,
                                p.accent,
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Refresh,
                                26.0,
                                p,
                                p.text_muted,
                                p.surface,
                                p.card_hover,
                                "Обновить чаты",
                            )
                            .clicked()
                            {
                                do_refresh = true;
                            }
                        });
                    });
                    ui.add_space(6.0);

                    egui::ScrollArea::vertical()
                        .id_salt("dm_conv_scroll")
                        .max_height((avail_h - 90.0).max(200.0))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if convs.is_empty() && friends.is_empty() {
                                ui.label(
                                    RichText::new("Добавьте друзей, чтобы начать переписку.")
                                        .size(11.5)
                                        .color(p.text_dim),
                                );
                            }
                            for c in &convs {
                                app.request_skin_with_url(&c.username, c.skin_url.clone());
                                app.request_remote_avatar_url(
                                    &c.username,
                                    c.avatar_url.as_deref(),
                                );
                                let selected = active_peer.eq_ignore_ascii_case(&c.username);
                                let resp = egui::Frame::new()
                                    .fill(if selected { p.accent_deep } else { p.surface })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if selected { p.accent } else { p.border },
                                    ))
                                    .corner_radius(CornerRadius::same(9))
                                    .inner_margin(egui::Margin::symmetric(9, 7))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let st_col = match c.presence.status.as_str() {
                                                "in_game" => p.success,
                                                "online" => p.info,
                                                _ => p.text_dim,
                                            };
                                            let (dr, _) = ui.allocate_exact_size(
                                                Vec2::splat(8.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dr.center(), 3.2, st_col);
                                            crate::ui::draw_account_avatar(
                                                ui,
                                                app,
                                                &c.username,
                                                AccountType::Milwhy,
                                                26.0,
                                                p,
                                            );
                                            ui.vertical(|ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        RichText::new(&c.username)
                                                            .font(bold_font(12.2))
                                                            .color(p.text),
                                                    );
                                                    if c.is_owner || c.has_plus {
                                                        crate::ui::draw_plus_badge(ui);
                                                    }
                                                });
                                                let preview = if c.last_message.is_empty() {
                                                    "Нет сообщений".to_string()
                                                } else if c.last_from_me {
                                                    format!("Вы: {}", c.last_message)
                                                } else {
                                                    c.last_message.clone()
                                                };
                                                let short: String =
                                                    preview.chars().take(24).collect();
                                                ui.label(
                                                    RichText::new(short)
                                                        .size(10.5)
                                                        .color(p.text_dim),
                                                );
                                            });
                                            if c.unread_count > 0 {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        draw_badge(
                                                            ui,
                                                            &format!("{}", c.unread_count.min(99)),
                                                            p.accent_text,
                                                            p.accent,
                                                        );
                                                    },
                                                );
                                            }
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    select_peer = Some(c.username.clone());
                                }
                                ui.add_space(4.0);
                            }

                            let extra_friends: Vec<_> = friends
                                .iter()
                                .filter(|f| {
                                    !convs
                                        .iter()
                                        .any(|c| c.username.eq_ignore_ascii_case(&f.username))
                                })
                                .collect();
                            if !extra_friends.is_empty() {
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Друзья")
                                        .size(10.5)
                                        .color(p.text_dim),
                                );
                                ui.add_space(3.0);
                                for fr in extra_friends {
                                    let selected = active_peer.eq_ignore_ascii_case(&fr.username);
                                    let resp = egui::Frame::new()
                                        .fill(if selected { p.accent_deep } else { p.surface })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if selected { p.accent } else { p.border },
                                        ))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::symmetric(8, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(&fr.username)
                                                        .size(12.0)
                                                        .color(p.text),
                                                );
                                                if fr.is_owner || fr.has_plus {
                                                    crate::ui::draw_plus_badge(ui);
                                                }
                                            });
                                        })
                                        .response
                                        .interact(egui::Sense::click());
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() {
                                        select_peer = Some(fr.username.clone());
                                    }
                                    ui.add_space(3.0);
                                }
                            }
                        });
                });
            },
        );

        // Right: Active thread
        let right_w = (total_w - left_w - 16.0).max(240.0);
        ui.allocate_ui_with_layout(
            Vec2::new(right_w, avail_h),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if active_peer.is_empty() {
                        ui.add_space(24.0);
                        ui.label(
                            RichText::new("Выберите друга слева, чтобы открыть чат")
                                .font(bold_font(14.0))
                                .color(p.text_muted),
                        );
                        ui.label(
                            RichText::new(
                                "Сообщения сохраняются на сервере и доставляются, даже если друг сейчас не в сети.",
                            )
                            .size(12.0)
                            .color(p.text_dim),
                        );
                        ui.add_space(24.0);
                        return;
                    }

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Чат с {}", active_peer))
                                .font(bold_font(14.5))
                                .color(p.text),
                        );
                        if app.dm_busy {
                            ui.spinner();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if action_button(
                                ui,
                                Some(Icon::Refresh),
                                "Обновить",
                                Vec2::new(98.0, 26.0),
                                p.surface,
                                p.card_hover,
                                p.text,
                                Some(p.border),
                                !app.dm_busy,
                            )
                            .clicked()
                            {
                                select_peer = Some(active_peer.clone());
                            }
                        });
                    });
                    ui.add_space(6.0);

                    let msg_h = (avail_h - 150.0).max(180.0);
                    egui::ScrollArea::vertical()
                        .id_salt("dm_thread_scroll")
                        .stick_to_bottom(true)
                        .max_height(msg_h)
                        .min_scrolled_height(msg_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if messages.is_empty() {
                                ui.label(
                                    RichText::new("Сообщений пока нет. Напишите первым!")
                                        .size(12.0)
                                        .color(p.text_dim),
                                );
                            }
                            for m in &messages {
                                ui.horizontal(|ui| {
                                    if m.from_me {
                                        ui.add_space((ui.available_width() - 360.0).max(40.0));
                                    }
                                    egui::Frame::new()
                                        .fill(if m.from_me { p.accent_deep } else { p.surface })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if m.from_me {
                                                p.accent.gamma_multiply(0.55)
                                            } else {
                                                p.border
                                            },
                                        ))
                                        .corner_radius(CornerRadius::same(10))
                                        .inner_margin(egui::Margin::symmetric(10, 7))
                                        .show(ui, |ui| {
                                            ui.set_max_width(340.0);
                                            ui.label(
                                                RichText::new(&m.body)
                                                    .size(12.5)
                                                    .color(p.text),
                                            );
                                            ui.horizontal(|ui| {
                                                let delivery = if m.from_me {
                                                    if m.delivered {
                                                        "✓✓ доставлено"
                                                    } else {
                                                        "✓ ждёт входа друга"
                                                    }
                                                } else {
                                                    &m.sender_name
                                                };
                                                ui.label(
                                                    RichText::new(delivery).size(9.8).color(
                                                        if m.from_me && m.delivered {
                                                            p.success
                                                        } else {
                                                            p.text_dim
                                                        },
                                                    ),
                                                );
                                                if m.from_me
                                                    && icon_button(
                                                        ui,
                                                        Icon::Trash,
                                                        18.0,
                                                        p,
                                                        p.danger,
                                                        Color32::TRANSPARENT,
                                                        p.danger.gamma_multiply(0.18),
                                                        "Удалить сообщение",
                                                    )
                                                    .clicked()
                                                {
                                                    del_msg_id = Some(m.id);
                                                }
                                            });
                                        });
                                });
                                ui.add_space(5.0);
                            }
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let iw = (ui.available_width() - 122.0).max(140.0);
                        let resp = styled_input(ui, &mut app.dm_input, iw, false, p);
                        let enter =
                            resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if action_button(
                            ui,
                            Some(Icon::Play),
                            if app.dm_send_busy { "..." } else { "Отправить" },
                            Vec2::new(110.0, 34.0),
                            p.accent,
                            blend(p.accent, Color32::WHITE, 0.14),
                            p.accent_text,
                            None,
                            !app.dm_send_busy && !app.dm_input.trim().is_empty(),
                        )
                        .clicked()
                            || (enter && !app.dm_input.trim().is_empty() && !app.dm_send_busy)
                        {
                            do_send = true;
                        }
                    });
                });
            },
        );
    });

    if do_refresh {
        app.refresh_dm_conversations();
    }
    if let Some(peer) = select_peer {
        app.open_dm_peer(peer);
    }
    if do_send {
        app.send_dm();
    }
    if let Some(mid) = del_msg_id {
        app.delete_dm(mid);
    }
}

fn show_themes_tab(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette) {
    if app.milwhy_access_token.is_some()
        && app.themes_list.is_empty()
        && !app.themes_busy
        && app.themes_error.is_none()
        && app.themes_quota.is_none()
    {
        app.refresh_themes();
    }

    if let Some(detail) = app.theme_detail.clone() {
        show_theme_detail(app, ui, p, detail);
        return;
    }

    let mut do_refresh = false;
    let mut new_sort: Option<String> = None;
    let mut open_publish = false;
    let mut open_id: Option<i64> = None;
    let mut install_id: Option<i64> = None;
    let mut delete_id: Option<i64> = None;
    let mut rate_action: Option<(i64, u8)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new("Темы сообщества")
                            .font(bold_font(15.0))
                            .color(p.text),
                    );
                    if let Some(ref q) = app.themes_quota {
                        draw_badge(
                            ui,
                            &format!("Выложено: {} / {}", q.used, q.limit),
                            p.accent,
                            p.accent_soft,
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let can_pub = app
                            .themes_quota
                            .as_ref()
                            .map(|q| q.can_publish)
                            .unwrap_or(true);
                        if action_button(
                            ui,
                            Some(Icon::Plus),
                            "Загрузить свою тему",
                            Vec2::new(172.0, 32.0),
                            if can_pub { p.accent } else { p.card },
                            blend(p.accent, Color32::WHITE, 0.14),
                            if can_pub { p.accent_text } else { p.text_dim },
                            if can_pub { None } else { Some(p.border) },
                            can_pub,
                        )
                        .clicked()
                        {
                            open_publish = true;
                        }
                        if action_button(
                            ui,
                            Some(Icon::Refresh),
                            "Обновить",
                            Vec2::new(104.0, 32.0),
                            p.surface,
                            p.card_hover,
                            p.text,
                            Some(p.border_bright),
                            !app.themes_busy,
                        )
                        .clicked()
                        {
                            do_refresh = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Делитесь своей темой из настроек и ставьте темы игроков в 1 клик. Аватарка темы создаётся автоматически по преобладающему цвету. Лимит: 1 (Free), 5 (PLUS мес.), 15 (PLUS год), 50 (PLUS навсегда).",
                    )
                    .size(11.0)
                    .color(p.text_dim),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for (slug, lbl) in [
                        ("rating", "По рейтингу"),
                        ("popular", "Популярные"),
                        ("new", "Новые"),
                    ] {
                        let active = app.themes_sort == slug;
                        if action_button(
                            ui,
                            None,
                            lbl,
                            Vec2::new(112.0, 28.0),
                            if active { p.accent_deep } else { p.surface },
                            p.card_hover,
                            if active { p.accent } else { p.text_muted },
                            Some(if active { p.accent } else { p.border }),
                            true,
                        )
                        .clicked()
                            && !active
                        {
                            new_sort = Some(slug.to_string());
                        }
                    }
                    let sw = (ui.available_width() - 98.0).max(150.0);
                    let resp = styled_input(ui, &mut app.themes_search, sw, false, p);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if action_button(
                        ui,
                        None,
                        "Найти",
                        Vec2::new(82.0, 32.0),
                        p.surface,
                        p.card_hover,
                        p.text,
                        Some(p.border_bright),
                        !app.themes_busy,
                    )
                    .clicked()
                        || enter
                    {
                        do_refresh = true;
                    }
                });
            });

            ui.add_space(12.0);

            if app.themes_busy && app.themes_list.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("Загрузка тем сообщества...")
                                .size(12.5)
                                .color(p.text_muted),
                        );
                    });
                });
            } else if let Some(err) = app.themes_error.clone() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(err).size(12.5).color(p.danger));
                });
            } else if app.themes_list.is_empty() {
                draw_card_frame(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Тем пока нет. Нажмите «Загрузить свою тему», чтобы поделиться первой!")
                            .size(12.5)
                            .color(p.text_muted),
                    );
                });
            } else {
                let list = app.themes_list.clone();
                for t in &list {
                    let av_tex = t
                        .avatar_url
                        .as_deref()
                        .and_then(|u| app.showcase_textures.get(u))
                        .cloned();
                    let dom_col = parse_hex_color(&t.dominant_hex, p.accent);
                    draw_card_frame(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (ar, _) =
                                ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
                            if let Some(tex) = av_tex {
                                ui.painter().image(
                                    tex.id(),
                                    ar,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().rect_filled(ar, CornerRadius::same(12), dom_col);
                            }
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let title_resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(&t.name)
                                                .font(bold_font(15.0))
                                                .color(p.text),
                                        )
                                        .sense(egui::Sense::click()),
                                    );
                                    if title_resp.hovered() {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                    }
                                    if title_resp.clicked() {
                                        open_id = Some(t.id);
                                    }
                                    draw_badge(
                                        ui,
                                        &format!("★ {:.1} ({})", t.avg_rating, t.ratings_count),
                                        p.warning,
                                        p.warning.gamma_multiply(0.14),
                                    );
                                    if !t.dominant_hex.is_empty() {
                                        draw_badge(ui, &t.dominant_hex, p.text, p.surface);
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("от {}", t.owner_name))
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                    if t.owner_is_owner || t.owner_has_plus {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                    ui.label(
                                        RichText::new(format!(
                                            "- Установок: {} - Комменты: {}",
                                            t.installs_count, t.comments_count
                                        ))
                                        .size(11.0)
                                        .color(p.text_dim),
                                    );
                                });
                                if !t.description.trim().is_empty() {
                                    ui.label(
                                        RichText::new(&t.description)
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            if action_button(
                                ui,
                                Some(Icon::Download),
                                "Установить",
                                Vec2::new(118.0, 30.0),
                                p.accent,
                                blend(p.accent, Color32::WHITE, 0.14),
                                p.accent_text,
                                None,
                                true,
                            )
                            .clicked()
                            {
                                install_id = Some(t.id);
                            }
                            if action_button(
                                ui,
                                None,
                                "Открыть",
                                Vec2::new(86.0, 30.0),
                                p.surface,
                                p.card_hover,
                                p.text,
                                Some(p.border_bright),
                                true,
                            )
                            .clicked()
                            {
                                open_id = Some(t.id);
                            }
                            ui.add_space(6.0);
                            for star in 1u8..=5 {
                                let filled = star <= t.my_rating;
                                if action_button(
                                    ui,
                                    None,
                                    "★",
                                    Vec2::new(28.0, 28.0),
                                    if filled {
                                        p.warning.gamma_multiply(0.22)
                                    } else {
                                        p.surface
                                    },
                                    p.warning.gamma_multiply(0.32),
                                    if filled { p.warning } else { p.text_dim },
                                    Some(if filled { p.warning } else { p.border }),
                                    true,
                                )
                                .clicked()
                                {
                                    rate_action = Some((t.id, star));
                                }
                            }
                            if t.can_manage
                                && icon_button(
                                    ui,
                                    Icon::Trash,
                                    30.0,
                                    p,
                                    p.danger,
                                    p.surface,
                                    p.danger.gamma_multiply(0.18),
                                    "Удалить тему",
                                )
                                .clicked()
                            {
                                delete_id = Some(t.id);
                            }
                        });
                    });
                    ui.add_space(8.0);
                }
            }
            ui.add_space(16.0);
        });

    if let Some(s) = new_sort {
        app.themes_sort = s;
        app.refresh_themes();
    } else if do_refresh {
        app.refresh_themes();
    }
    if open_publish {
        app.theme_publish = ThemePublishDraft {
            open: true,
            ..Default::default()
        };
    }
    if let Some(id) = open_id {
        app.open_theme_detail(id);
    }
    if let Some(id) = install_id {
        app.start_install_theme(id);
    }
    if let Some(id) = delete_id {
        app.start_delete_theme(id);
    }
    if let Some((id, star)) = rate_action {
        app.start_rate_theme(id, star);
    }
}

fn show_theme_detail(
    app: &mut MilwhyApp,
    ui: &mut egui::Ui,
    p: &Palette,
    t: crate::core::milwhy_api::CommunityTheme,
) {
    let mut go_back = false;
    let mut do_install = false;
    let mut do_delete = false;
    let mut rate_star: Option<u8> = None;
    let mut send_comment = false;
    let mut del_cmt_id: Option<i64> = None;
    let mut mod_cmt: Option<(i64, &'static str)> = None;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if action_button(
                ui,
                None,
                "← Назад к темам",
                Vec2::new(146.0, 30.0),
                p.surface,
                p.card_hover,
                p.text,
                Some(p.border_bright),
                true,
            )
            .clicked()
            {
                go_back = true;
            }
            ui.add_space(10.0);

            let av_tex = t
                .avatar_url
                .as_deref()
                .and_then(|u| app.showcase_textures.get(u))
                .cloned();
            let dom_col = parse_hex_color(&t.dominant_hex, p.accent);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let (ar, _) = ui.allocate_exact_size(Vec2::splat(68.0), egui::Sense::hover());
                    if let Some(tex) = av_tex {
                        ui.painter().image(
                            tex.id(),
                            ar,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(ar, CornerRadius::same(14), dom_col);
                    }
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&t.name).font(bold_font(18.0)).color(p.text));
                            draw_badge(
                                ui,
                                &format!("★ {:.1} ({})", t.avg_rating, t.ratings_count),
                                p.warning,
                                p.warning.gamma_multiply(0.14),
                            );
                            if !t.dominant_hex.is_empty() {
                                draw_badge(ui, &t.dominant_hex, p.text, p.surface);
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("Автор: {}", t.owner_name))
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                            if t.owner_is_owner || t.owner_has_plus {
                                crate::ui::draw_plus_badge(ui);
                            }
                            ui.label(
                                RichText::new(format!("- Установок: {}", t.installs_count))
                                    .size(11.5)
                                    .color(p.text_dim),
                            );
                        });
                        if !t.description.trim().is_empty() {
                            ui.label(
                                RichText::new(&t.description)
                                    .size(12.5)
                                    .color(p.text_muted),
                            );
                        }
                    });
                });

                if let Ok(ct) =
                    serde_json::from_value::<crate::models::config::CustomTheme>(t.theme.clone())
                {
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Палитра:").size(11.5).color(p.text_dim));
                        for col in ct.active_colors() {
                            let (sr, _) =
                                ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                sr,
                                CornerRadius::same(6),
                                Color32::from_rgb(col[0], col[1], col[2]),
                            );
                        }
                        if ct.use_custom_bg {
                            let (sr, _) =
                                ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                            ui.painter().rect_filled(
                                sr,
                                CornerRadius::same(6),
                                Color32::from_rgb(ct.bg[0], ct.bg[1], ct.bg[2]),
                            );
                            ui.painter().rect_stroke(
                                sr,
                                CornerRadius::same(6),
                                Stroke::new(1.0_f32, p.border_bright),
                                egui::StrokeKind::Inside,
                            );
                        }
                    });
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if action_button(
                        ui,
                        Some(Icon::Download),
                        "Установить тему",
                        Vec2::new(160.0, 34.0),
                        p.accent,
                        blend(p.accent, Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        do_install = true;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("Оценить:").size(12.0).color(p.text_muted));
                    for star in 1u8..=5 {
                        let filled = star <= t.my_rating;
                        if action_button(
                            ui,
                            None,
                            "★",
                            Vec2::new(30.0, 30.0),
                            if filled {
                                p.warning.gamma_multiply(0.22)
                            } else {
                                p.surface
                            },
                            p.warning.gamma_multiply(0.32),
                            if filled { p.warning } else { p.text_dim },
                            Some(if filled { p.warning } else { p.border }),
                            true,
                        )
                        .clicked()
                        {
                            rate_star = Some(star);
                        }
                    }
                    if t.can_manage
                        && action_button(
                            ui,
                            Some(Icon::Trash),
                            "Удалить",
                            Vec2::new(100.0, 32.0),
                            p.card,
                            p.danger.gamma_multiply(0.2),
                            p.danger,
                            Some(p.border),
                            true,
                        )
                        .clicked()
                    {
                        do_delete = true;
                    }
                });
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("Комментарии ({})", t.comments.len()))
                        .font(bold_font(14.5))
                        .color(p.text),
                );
                ui.label(
                    RichText::new("Работает автоматическая модерация (без ИИ): запрещён 18+, жесть и спам.")
                        .size(10.8)
                        .color(p.text_dim),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let iw = (ui.available_width() - 122.0).max(150.0);
                    styled_input(ui, &mut app.theme_comment_input, iw, false, p);
                    if action_button(
                        ui,
                        Some(Icon::Plus),
                        if app.theme_comment_busy { "..." } else { "Отправить" },
                        Vec2::new(110.0, 34.0),
                        p.accent,
                        blend(p.accent, Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        !app.theme_comment_busy && !app.theme_comment_input.trim().is_empty(),
                    )
                    .clicked()
                    {
                        send_comment = true;
                    }
                });
                if let Some(ref err) = app.theme_comment_error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(err).size(11.5).color(p.danger));
                }
                ui.add_space(8.0);
                if t.comments.is_empty() {
                    ui.label(
                        RichText::new("Комментариев пока нет.")
                            .size(12.0)
                            .color(p.text_dim),
                    );
                } else {
                    for c in &t.comments {
                        let hidden = c.status == "hidden";
                        egui::Frame::new()
                            .fill(p.surface)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if hidden {
                                    p.warning.gamma_multiply(0.5)
                                } else {
                                    p.border
                                },
                            ))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(11, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&c.username)
                                            .font(bold_font(12.0))
                                            .color(p.text),
                                    );
                                    if c.user_is_owner || c.user_has_plus {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                    if hidden {
                                        draw_badge(
                                            ui,
                                            "Скрыт",
                                            p.warning,
                                            p.warning.gamma_multiply(0.16),
                                        );
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if c.can_delete
                                                && icon_button(
                                                    ui,
                                                    Icon::Trash,
                                                    24.0,
                                                    p,
                                                    p.danger,
                                                    p.card,
                                                    p.danger.gamma_multiply(0.18),
                                                    "Удалить комментарий",
                                                )
                                                .clicked()
                                            {
                                                del_cmt_id = Some(c.id);
                                            }
                                            if c.can_moderate
                                                && action_button(
                                                    ui,
                                                    None,
                                                    if hidden { "Показать" } else { "Скрыть" },
                                                    Vec2::new(78.0, 24.0),
                                                    p.card,
                                                    p.card_hover,
                                                    p.warning,
                                                    Some(p.border),
                                                    true,
                                                )
                                                .clicked()
                                            {
                                                mod_cmt = Some((
                                                    c.id,
                                                    if hidden { "show" } else { "hide" },
                                                ));
                                            }
                                        },
                                    );
                                });
                                ui.label(
                                    RichText::new(&c.body)
                                        .size(12.0)
                                        .color(if hidden { p.text_dim } else { p.text_muted }),
                                );
                            });
                        ui.add_space(5.0);
                    }
                }
            });
            ui.add_space(16.0);
        });

    if go_back {
        app.theme_detail = None;
        app.theme_comment_error = None;
    }
    if do_install {
        app.start_install_theme(t.id);
    }
    if do_delete {
        app.start_delete_theme(t.id);
    }
    if let Some(star) = rate_star {
        app.start_rate_theme(t.id, star);
    }
    if send_comment {
        app.start_add_theme_comment(t.id);
    }
    if let Some(cid) = del_cmt_id {
        app.start_delete_theme_comment(t.id, cid);
    }
    if let Some((cid, act)) = mod_cmt {
        app.start_moderate_theme_comment(t.id, cid, act);
    }
}

fn show_theme_publish_modal(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette) {
    if !app.theme_publish.open {
        return;
    }
    let mut close = false;
    let mut publish = false;
    egui::Window::new("Загрузить тему сообщества")
        .id(egui::Id::new("theme_publish_modal"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(430.0, 290.0))
        .frame(
            egui::Frame::new()
                .fill(p.card)
                .stroke(Stroke::new(1.5_f32, p.accent))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Будет опубликована ваша текущая кастомная тема из раздела «Настройки».")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
            let ct = &app.cfg.custom_theme;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Цвета:").size(11.5).color(p.text_dim));
                for col in ct.active_colors() {
                    let (sr, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        sr,
                        CornerRadius::same(5),
                        Color32::from_rgb(col[0], col[1], col[2]),
                    );
                }
            });
            ui.add_space(10.0);
            ui.label(RichText::new("Название темы").size(11.5).color(p.text_muted));
            styled_input(ui, &mut app.theme_publish.name, ui.available_width(), false, p);
            ui.add_space(8.0);
            ui.label(RichText::new("Описание (необязательно)").size(11.5).color(p.text_muted));
            styled_input(
                ui,
                &mut app.theme_publish.description,
                ui.available_width(),
                false,
                p,
            );
            if let Some(ref err) = app.theme_publish.error {
                ui.add_space(6.0);
                ui.label(RichText::new(err).size(11.5).color(p.danger));
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if action_button(
                    ui,
                    Some(Icon::Check),
                    if app.theme_publish.busy { "Публикация..." } else { "Опубликовать" },
                    Vec2::new(150.0, 34.0),
                    p.accent,
                    blend(p.accent, Color32::WHITE, 0.14),
                    p.accent_text,
                    None,
                    !app.theme_publish.busy && !app.theme_publish.name.trim().is_empty(),
                )
                .clicked()
                {
                    publish = true;
                }
                if action_button(
                    ui,
                    Some(Icon::Close),
                    "Отмена",
                    Vec2::new(100.0, 34.0),
                    p.surface,
                    p.card_hover,
                    p.text,
                    Some(p.border),
                    !app.theme_publish.busy,
                )
                .clicked()
                {
                    close = true;
                }
            });
        });

    if close {
        app.theme_publish.open = false;
        app.theme_publish.error = None;
    }
    if publish {
        app.start_publish_theme();
    }
}
