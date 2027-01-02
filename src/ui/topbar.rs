use crate::app::{MilwhyApp, Page, ToastKind};
use crate::i18n::Strings;
use crate::models::account::AccountType;
use crate::models::config::{Language, ThemeKind};
use crate::theme::{blend, bold_font, icon_button, Palette};
use crate::ui::draw_account_avatar;
use crate::ui::icons::{self, Icon};
use egui::{CornerRadius, CursorIcon, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ctx: &egui::Context, p: &Palette, s: &Strings) {
    egui::TopBottomPanel::top("milwhy_topbar")
        .exact_height(52.0)
        .frame(
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0_f32, p.border))
                .inner_margin(egui::Margin::symmetric(20, 8)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                let title = match app.page {
                    Page::Home => s.nav_home,
                    Page::Builds => s.nav_builds,
                    Page::Versions => s.nav_versions,
                    Page::Friends => s.nav_friends,
                    Page::Feed => "Лента",
                    Page::Accounts => s.nav_accounts,
                    Page::Mods => app.cfg.selected_version.as_deref().unwrap_or(s.nav_builds),
                    Page::Console => s.nav_console,
                    Page::Settings => s.nav_settings,
                    Page::AiChat => "Чат с ИИ",
                    Page::Dev => s.nav_dev,
                };
                ui.label(
                    egui::RichText::new(title)
                        .font(bold_font(16.0))
                        .color(p.text),
                );

                ui.add_space(6.0);
                let (dot_col, tip) = if app.syncing_manifest {
                    (p.warning, "Синхронизация...")
                } else if app.online_status == Some(true) {
                    (p.success, "Онлайн")
                } else if app.online_status == Some(false) {
                    (p.danger, "Оффлайн")
                } else {
                    (p.text_dim, "Кэш")
                };
                let (dr, dresp) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.0, dot_col);
                dresp.on_hover_text(tip);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(acc) = app.accounts.selected().cloned() {
                        let chip = egui::Frame::new()
                            .fill(p.card)
                            .stroke(Stroke::new(1.0_f32, p.border))
                            .corner_radius(CornerRadius::same(9))
                            .inner_margin(egui::Margin::symmetric(9, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 7.0;
                                    draw_account_avatar(
                                        ui,
                                        app,
                                        &acc.username,
                                        acc.account_type,
                                        20.0,
                                        p,
                                    );
                                    ui.label(
                                        egui::RichText::new(&acc.username)
                                            .font(bold_font(11.5))
                                            .color(p.text),
                                    );
                                    if acc.account_type == AccountType::Milwhy
                                        && app.has_ai_chat_access()
                                    {
                                        crate::ui::draw_plus_badge(ui);
                                    }
                                    let (br, _) = ui.allocate_exact_size(
                                        Vec2::splat(16.0),
                                        egui::Sense::hover(),
                                    );
                                    let (bic, bcol) = match acc.account_type {
                                        AccountType::ElyBy => {
                                            (Icon::ElyBy, egui::Color32::from_rgb(26, 179, 148))
                                        }
                                        AccountType::Microsoft => (Icon::Microsoft, p.info),
                                        AccountType::Milwhy => (Icon::Milwhy, p.accent),
                                        AccountType::Offline => (Icon::Offline, p.text_muted),
                                    };
                                    icons::draw(ui.painter(), br, bic, bcol, 1.5);
                                });
                            });
                        let resp = chip.response.interact(egui::Sense::click());
                        if resp.hovered() {
                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            app.page = Page::Accounts;
                        }
                    }

                    let (t_rect, t_resp) =
                        ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::click());
                    if t_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let ht = ctx.animate_bool_responsive(t_resp.id, t_resp.hovered());
                    ui.painter().rect_filled(
                        t_rect,
                        CornerRadius::same(8),
                        blend(p.card, p.card_hover, ht),
                    );
                    ui.painter().rect_stroke(
                        t_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, blend(p.border, p.border_bright, ht)),
                        egui::StrokeKind::Inside,
                    );
                    let swatch_col = if app.cfg.custom_theme.enabled {
                        p.accent
                    } else {
                        match app.cfg.theme {
                            ThemeKind::ObsidianDark => egui::Color32::BLACK,
                            ThemeKind::LightFrost => egui::Color32::WHITE,
                            _ => p.accent,
                        }
                    };
                    if app.cfg.custom_theme.enabled && app.cfg.custom_theme.use_gradient {
                        let cols = app.cfg.custom_theme.active_colors();
                        for i in 0..3 {
                            let c = crate::theme::sample_gradient(&cols, i as f64 / 3.0);
                            let off = (i as f32 - 1.0) * 3.6;
                            ui.painter().circle_filled(
                                t_rect.center() + Vec2::new(off, 0.0),
                                3.0,
                                egui::Color32::from_rgb(c[0], c[1], c[2]),
                            );
                        }
                    } else {
                        ui.painter().circle_filled(t_rect.center(), 6.0, swatch_col);
                    }
                    ui.painter().circle_stroke(
                        t_rect.center(),
                        6.0,
                        Stroke::new(1.0_f32, p.border_bright),
                    );
                    let theme_tip = if app.cfg.custom_theme.enabled {
                        "Своя тема (клик: выключить и переключить пресет)".to_string()
                    } else {
                        app.cfg.theme.label(app.cfg.language).to_string()
                    };
                    if t_resp.on_hover_text(theme_tip).clicked() {
                        if app.cfg.custom_theme.enabled {
                            app.cfg.custom_theme.enabled = false;
                            app.toast("Своя тема отключена", ToastKind::Info);
                        } else {
                            let idx = ThemeKind::ALL
                                .iter()
                                .position(|t| *t == app.cfg.theme)
                                .unwrap_or(0);
                            app.cfg.theme = ThemeKind::ALL[(idx + 1) % ThemeKind::ALL.len()];
                        }
                        app.save_cfg();
                    }

                    let lang_txt = match app.cfg.language {
                        Language::Ru => "RU",
                        Language::En => "EN",
                    };
                    let (l_rect, l_resp) =
                        ui.allocate_exact_size(Vec2::new(36.0, 30.0), egui::Sense::click());
                    if l_resp.hovered() {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                    }
                    let lht = ctx.animate_bool_responsive(l_resp.id, l_resp.hovered());
                    ui.painter().rect_filled(
                        l_rect,
                        CornerRadius::same(8),
                        blend(p.card, p.card_hover, lht),
                    );
                    ui.painter().rect_stroke(
                        l_rect,
                        CornerRadius::same(8),
                        Stroke::new(1.0_f32, blend(p.border, p.border_bright, lht)),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        l_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        lang_txt,
                        bold_font(11.0),
                        blend(p.text_muted, p.text, lht),
                    );
                    if l_resp.clicked() {
                        app.cfg.language = match app.cfg.language {
                            Language::Ru => Language::En,
                            Language::En => Language::Ru,
                        };
                        app.save_cfg();
                    }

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
                        p.card,
                        p.card_hover,
                        s.refresh,
                    )
                    .clicked()
                        && !app.syncing_manifest
                    {
                        app.refresh_local_versions();
                        app.trigger_manifest_sync();
                    }
                });
            });
        });
}
