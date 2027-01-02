use crate::app::{MilwhyApp, Page};
use crate::core::discord_rpc::{DISCORD_INVITE_URL, DONATION_ALERTS_URL, SITE_URL};
use crate::core::ely::open_browser_url;
use crate::i18n::Strings;
use crate::mascot::SurfaceKind;
use crate::theme::{blend, bold_font, ease_out, icon_button, regular_font, Palette};
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Pos2, Rect, Stroke, StrokeKind, Vec2};

pub fn show(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette, s: &Strings) {
    let compact = app.cfg.compact_sidebar;
    let width = if compact { 70.0 } else { 206.0 };
    let screen = ctx.screen_rect();
    let panel_rect = Rect::from_min_max(
        screen.min,
        Pos2::new(screen.left() + width, screen.bottom()),
    );
    let mut bottom_rect: Option<Rect> = None;

    egui::SidePanel::left("milwhy_sidebar")
        .exact_width(width)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(p.sidebar)
                .stroke(Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin::symmetric(12, 16)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (logo_rect, resp) =
                    ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::click());
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if let Some(tex) = &app.logo_tex {
                    ui.painter().image(
                        tex.id(),
                        logo_rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
                if resp.clicked() {
                    app.cfg.compact_sidebar = !app.cfg.compact_sidebar;
                    app.save_cfg();
                }
                if !app.cfg.compact_sidebar {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Milwhy")
                            .font(bold_font(18.0))
                            .color(p.text),
                    );
                }
            });

            ui.add_space(22.0);

            let mut items = vec![
                (Page::Home, Icon::Home, s.nav_home),
                (Page::Builds, Icon::Mods, s.nav_builds),
                (Page::Versions, Icon::Download, s.nav_versions),
                (Page::Friends, Icon::Milwhy, s.nav_friends),
                (Page::Feed, Icon::Globe, "Лента"),
                (Page::Accounts, Icon::Accounts, s.nav_accounts),
                (Page::Console, Icon::Console, s.nav_console),
                (Page::Settings, Icon::Settings, s.nav_settings),
            ];
            if app.has_ai_chat_access() {
                items.push((Page::AiChat, Icon::Sparkles, "Чат с ИИ"));
            }
            if app.is_dev_owner() {
                items.push((Page::Dev, Icon::Terminal, s.nav_dev));
            }
            items.retain(|(page, _, _)| !app.is_page_hidden(*page));

            for (page, icon, label) in items {
                let active = app.page == page || (page == Page::Builds && app.page == Page::Mods);
                let btn_h = 40.0;
                let avail_w = ui.available_width();
                let (rect, resp) =
                    ui.allocate_exact_size(Vec2::new(avail_w, btn_h), egui::Sense::click());
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }

                if ui.is_rect_visible(rect) {
                    let hover_t =
                        ease_out(ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.18));
                    let active_t =
                        ease_out(ctx.animate_bool_with_time(resp.id.with("act"), active, 0.22));
                    let pressed = resp.is_pointer_button_down_on();
                    let press_t =
                        ease_out(ctx.animate_bool_with_time(resp.id.with("p"), pressed, 0.10));
                    let draw_rect = rect.shrink(press_t * 1.4);
                    let cr = CornerRadius::same(11);

                    if active_t > 0.02 {
                        ui.painter().rect_filled(
                            draw_rect,
                            cr,
                            p.accent_deep.gamma_multiply(active_t),
                        );
                        ui.painter().rect_stroke(
                            draw_rect,
                            cr,
                            Stroke::new(1.3_f32, p.accent.gamma_multiply(active_t)),
                            StrokeKind::Inside,
                        );
                    }
                    if hover_t > 0.02 && active_t < 0.95 {
                        ui.painter().rect_filled(
                            draw_rect,
                            cr,
                            p.card_hover.gamma_multiply(hover_t * (1.0 - active_t)),
                        );
                    }

                    let icon_col = if active {
                        p.accent
                    } else {
                        blend(p.text_muted, p.text, hover_t)
                    };
                    let text_col = if active {
                        p.text
                    } else {
                        blend(p.text_muted, p.text, hover_t)
                    };

                    if app.cfg.compact_sidebar {
                        let ir = Rect::from_center_size(draw_rect.center(), Vec2::splat(17.5));
                        icons::draw(ui.painter(), ir, icon, icon_col, 1.7);
                        if page == Page::Feed && app.dm_unread_total > 0 {
                            ui.painter().circle_filled(
                                Pos2::new(draw_rect.right() - 8.0, draw_rect.top() + 9.0),
                                4.5,
                                p.accent,
                            );
                        }
                    } else {
                        let ir = Rect::from_center_size(
                            Pos2::new(draw_rect.left() + 21.0, draw_rect.center().y),
                            Vec2::splat(16.0),
                        );
                        icons::draw(ui.painter(), ir, icon, icon_col, 1.65);

                        ui.painter().text(
                            Pos2::new(draw_rect.left() + 41.0, draw_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            label,
                            if active {
                                bold_font(13.0)
                            } else {
                                regular_font(13.0)
                            },
                            text_col,
                        );

                        if page == Page::Builds {
                            let cnt = app.versions.iter().filter(|v| v.installed).count();
                            ui.painter().text(
                                Pos2::new(draw_rect.right() - 12.0, draw_rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                format!("{}", cnt),
                                bold_font(10.5),
                                if active { p.accent } else { p.text_dim },
                            );
                        } else if page == Page::Friends {
                            let req_cnt = app.milwhy_friends.incoming.len();
                            if req_cnt > 0 {
                                let badge_c =
                                    Pos2::new(draw_rect.right() - 16.0, draw_rect.center().y);
                                ui.painter().circle_filled(badge_c, 8.5, p.accent);
                                ui.painter().text(
                                    badge_c,
                                    egui::Align2::CENTER_CENTER,
                                    format!("{}", req_cnt),
                                    bold_font(9.5),
                                    p.accent_text,
                                );
                            } else if !app.milwhy_friends.friends.is_empty() {
                                let online_cnt = app
                                    .milwhy_friends
                                    .friends
                                    .iter()
                                    .filter(|f| {
                                        f.presence.status != "offline"
                                            && !f.presence.status.is_empty()
                                    })
                                    .count();
                                if online_cnt > 0 {
                                    ui.painter().text(
                                        Pos2::new(draw_rect.right() - 12.0, draw_rect.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        format!("{}", online_cnt),
                                        bold_font(10.5),
                                        p.success,
                                    );
                                }
                            }
                        } else if page == Page::Feed && app.dm_unread_total > 0 {
                            let badge_c = Pos2::new(draw_rect.right() - 16.0, draw_rect.center().y);
                            ui.painter().circle_filled(badge_c, 8.5, p.accent);
                            ui.painter().text(
                                badge_c,
                                egui::Align2::CENTER_CENTER,
                                format!("{}", app.dm_unread_total.min(99)),
                                bold_font(9.5),
                                p.accent_text,
                            );
                        } else if page == Page::Console && app.running_child.is_some() {
                            ui.painter().circle_filled(
                                Pos2::new(draw_rect.right() - 14.0, draw_rect.center().y),
                                4.0,
                                p.success,
                            );
                        }
                    }
                }
                if resp.clicked() {
                    app.page = page;
                }
                ui.add_space(4.0);
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                if crate::platform::is_i3() {
                    ui.add_space(crate::platform::I3_BOTTOM_INSET);
                }
                if !compact {
                    let card_resp = egui::Frame::new()
                        .fill(p.card)
                        .stroke(Stroke::new(1.0_f32, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(egui::Margin::symmetric(12, 9))
                        .show(ui, |ui| {
                            let card_w = ui.available_width();
                            ui.allocate_ui_with_layout(
                                Vec2::new(card_w, 42.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(card_w);
                                    ui.spacing_mut().item_spacing.y = 6.0;
                                    ui.horizontal(|ui| {
                                        egui::Frame::new()
                                            .fill(p.accent_soft)
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                p.accent.gamma_multiply(0.35),
                                            ))
                                            .corner_radius(CornerRadius::same(99))
                                            .inner_margin(egui::Margin::symmetric(8, 3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 4.0;
                                                    let (ir, _) = ui.allocate_exact_size(
                                                        Vec2::splat(11.0),
                                                        egui::Sense::hover(),
                                                    );
                                                    icons::draw(
                                                        ui.painter(),
                                                        ir,
                                                        Icon::Sparkles,
                                                        p.accent,
                                                        1.4,
                                                    );
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "Ver: {}",
                                                            env!("CARGO_PKG_VERSION")
                                                        ))
                                                        .font(bold_font(10.0))
                                                        .color(p.text),
                                                    );
                                                });
                                            });
                                    });
                                    ui.horizontal(|ui| {
                                        let (ir, _) = ui.allocate_exact_size(
                                            Vec2::splat(13.0),
                                            egui::Sense::hover(),
                                        );
                                        icons::draw(
                                            ui.painter(),
                                            ir,
                                            Icon::Bolt,
                                            if app.running_child.is_some() {
                                                p.success
                                            } else {
                                                p.accent
                                            },
                                            1.6,
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{:.0} MB",
                                                app.launcher_rss_mb
                                            ))
                                            .font(bold_font(11.5))
                                            .color(p.text),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    egui::RichText::new(
                                                        if app.running_child.is_some() {
                                                            "В игре"
                                                        } else {
                                                            "RAM"
                                                        },
                                                    )
                                                    .size(10.0)
                                                    .color(if app.running_child.is_some() {
                                                        p.success
                                                    } else {
                                                        p.text_dim
                                                    }),
                                                );
                                            },
                                        );
                                    });
                                },
                            );
                        });
                    bottom_rect = Some(card_resp.response.rect);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if icon_button(
                            ui,
                            Icon::Discord,
                            28.0,
                            p,
                            egui::Color32::from_rgb(114, 137, 218),
                            p.card,
                            p.card_hover,
                            "Discord",
                        )
                        .clicked()
                        {
                            let _ = open_browser_url(DISCORD_INVITE_URL);
                        }
                        if icon_button(
                            ui,
                            Icon::DonationAlerts,
                            28.0,
                            p,
                            egui::Color32::from_rgb(244, 67, 54),
                            p.card,
                            p.card_hover,
                            "DonationAlerts",
                        )
                        .clicked()
                        {
                            let _ = open_browser_url(DONATION_ALERTS_URL);
                        }
                        if icon_button(
                            ui,
                            Icon::Globe,
                            28.0,
                            p,
                            p.accent,
                            p.card,
                            p.card_hover,
                            "Сайт Milwhy",
                        )
                        .clicked()
                        {
                            let _ = open_browser_url(SITE_URL);
                        }
                    });
                } else {
                    let labels_resp =
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(0))
                            .show(ui, |ui| {
                                let w = ui.available_width();
                                ui.allocate_ui_with_layout(
                                    Vec2::new(w, 32.0),
                                    egui::Layout::top_down(egui::Align::Center),
                                    |ui| {
                                        ui.set_width(w);
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "v{}",
                                                env!("CARGO_PKG_VERSION")
                                            ))
                                            .font(bold_font(8.5))
                                            .color(p.accent),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{:.0}M",
                                                app.launcher_rss_mb
                                            ))
                                            .font(bold_font(10.0))
                                            .color(p.accent),
                                        );
                                    },
                                );
                            });
                    bottom_rect = Some(labels_resp.response.rect);
                }
            });
        });

    app.mascot.register_sidebar(panel_rect, compact);
    if let Some(r) = bottom_rect {
        crate::mascot::register_block_rect_ctx(ctx, r);
        let floor_y = r.top().clamp(panel_rect.top(), panel_rect.bottom());
        let floor_line = Rect::from_min_max(
            Pos2::new(panel_rect.left(), floor_y),
            Pos2::new(panel_rect.right(), floor_y),
        );
        app.mascot
            .register_free(panel_rect, floor_line, SurfaceKind::SidebarRest, true);
    }
}
