use crate::app::{MilwhyApp, ToastKind};
use crate::core::java::detect_java_installs;
use crate::core::storage::open_path_in_os;
use crate::i18n::Strings;
use crate::models::config::{
    CustomTheme, GpuMode, JvmPreset, Language, OnLaunchAction, SeparateDirMode, ThemeKind,
    MAX_THEME_COLORS,
};
use crate::theme::{
    action_button, blend, bold_font, draw_badge, draw_card_frame, icon_button, sample_gradient,
    section_header, segmented_pill, styled_input, styled_slider_u32, toggle_row, Palette,
};
use crate::ui::icons::Icon;
use egui::{CornerRadius, Pos2, Rect, Stroke, Vec2};

pub fn show(app: &mut MilwhyApp, ui: &mut egui::Ui, p: &Palette, s: &Strings) {
    let mut changed = false;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::Palette, s.settings_ui, p);
                ui.add_space(10.0);

                ui.horizontal_wrapped(|ui| {
                    for theme in ThemeKind::ALL {
                        let tp = Palette::from_theme(theme);
                        let selected = app.cfg.theme == theme;
                        let label = theme.label(app.cfg.language);
                        let galley = ui
                            .painter()
                            .layout_no_wrap(label.to_owned(), bold_font(12.0), p.text);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(galley.size().x + 42.0, 34.0),
                            egui::Sense::click(),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let fill = if selected { p.accent_deep } else { p.surface };
                        let border = if selected { p.accent } else { p.border_bright };
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(10), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(10),
                            Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border),
                            egui::StrokeKind::Inside,
                        );
                        let swatch_col = match theme {
                            ThemeKind::ObsidianDark => egui::Color32::BLACK,
                            ThemeKind::LightFrost => egui::Color32::WHITE,
                            _ => tp.accent,
                        };
                        let dot_c = egui::Pos2::new(rect.left() + 16.0, rect.center().y);
                        ui.painter().circle_filled(dot_c, 6.5, swatch_col);
                        ui.painter()
                            .circle_stroke(dot_c, 6.5, Stroke::new(1.0_f32, p.border_bright));
                        ui.painter().galley(
                            egui::Pos2::new(
                                rect.left() + 30.0,
                                rect.center().y - galley.size().y * 0.5,
                            ),
                            galley,
                            if selected { p.text } else { p.text_muted },
                        );
                        if resp.clicked() {
                            if app.cfg.theme == theme {
                                app.theme_panel_open = !app.theme_panel_open;
                            } else {
                                app.cfg.theme = theme;
                                app.cfg.custom_theme.enabled = false;
                                changed = true;
                            }
                        }
                        if selected && resp.secondary_clicked() {
                            app.theme_panel_open = !app.theme_panel_open;
                        }
                    }
                });

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let label = if app.theme_panel_open {
                        "Скрыть кастомизацию"
                    } else {
                        "Кастомизировать тему"
                    };
                    if action_button(
                        ui,
                        Some(Icon::Palette),
                        label,
                        Vec2::new(188.0, 30.0),
                        if app.cfg.custom_theme.enabled {
                            p.accent_deep
                        } else {
                            p.card
                        },
                        p.card_hover,
                        if app.cfg.custom_theme.enabled {
                            p.accent
                        } else {
                            p.text
                        },
                        Some(if app.cfg.custom_theme.enabled {
                            p.accent
                        } else {
                            p.border_bright
                        }),
                        true,
                    )
                    .clicked()
                    {
                        app.theme_panel_open = !app.theme_panel_open;
                    }
                    if app.cfg.custom_theme.enabled {
                        draw_badge(ui, "СВОЯ ТЕМА", p.accent_text, p.accent);
                    }
                    ui.label(
                        egui::RichText::new("клик по активной теме также открывает панель")
                            .size(11.0)
                            .color(p.text_dim),
                    );
                });

                if app.theme_panel_open {
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(Stroke::new(1.0_f32, p.border_bright))
                        .corner_radius(CornerRadius::same(p.radius.min(18)))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let ct = &mut app.cfg.custom_theme;
                            changed |= toggle_row(ui, &mut ct.enabled, "Включить свою тему", p);
                            if ct.enabled {
                                ui.add_space(6.0);
                                let alpha_cols = ct.active_colors();
                                let (prev_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width().min(420.0), 26.0),
                                    egui::Sense::hover(),
                                );
                                let segments = 64;
                                for i in 0..segments {
                                    let t = i as f32 / segments as f32;
                                    let x0 = prev_rect.left() + prev_rect.width() * t;
                                    let x1 = prev_rect.left()
                                        + prev_rect.width() * ((i + 1) as f32 / segments as f32);
                                    let col = if ct.use_gradient {
                                        let c = sample_gradient(&alpha_cols, t as f64);
                                        egui::Color32::from_rgb(c[0], c[1], c[2])
                                    } else {
                                        egui::Color32::from_rgb(
                                            ct.accent[0], ct.accent[1], ct.accent[2],
                                        )
                                    };
                                    ui.painter().rect_filled(
                                        Rect::from_min_max(
                                            Pos2::new(x0, prev_rect.top()),
                                            Pos2::new(x1 + 0.6, prev_rect.bottom()),
                                        ),
                                        CornerRadius::ZERO,
                                        col,
                                    );
                                }
                                ui.painter().rect_stroke(
                                    prev_rect,
                                    CornerRadius::ZERO,
                                    Stroke::new(1.0_f32, p.border_bright),
                                    egui::StrokeKind::Inside,
                                );
                                ui.add_space(8.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new("Основной RGB цвет:")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    if ui.color_edit_button_srgb(&mut ct.accent).changed() {
                                        changed = true;
                                    }
                                    ui.label(
                                        egui::RichText::new("нажмите на квадрат, чтобы выбрать цвет")
                                            .size(10.5)
                                            .color(p.text_dim),
                                    );
                                });
                                ui.add_space(4.0);
                                changed |= toggle_row(
                                    ui,
                                    &mut ct.use_gradient,
                                    "Перелив из нескольких цветов (градиент)",
                                    p,
                                );
                                if ct.use_gradient {
                                    ui.label(
                                        egui::RichText::new("Цвета градиента (от 2 до 4):")
                                            .size(11.0)
                                            .color(p.text_dim),
                                    );
                                    let can_remove = ct.colors.len() > 2;
                                    let mut remove_idx = None;
                                    let mut add_color = false;
                                    for (i, col) in ct.colors.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("Цвет {}", i + 1))
                                                    .size(12.0)
                                                    .color(p.text_muted),
                                            );
                                            if ui.color_edit_button_srgb(col).changed() {
                                                changed = true;
                                            }
                                            if can_remove
                                                && icon_button(
                                                    ui,
                                                    Icon::Close,
                                                    26.0,
                                                    p,
                                                    p.text_muted,
                                                    p.surface,
                                                    p.card_hover,
                                                    "Убрать цвет",
                                                )
                                                .clicked()
                                            {
                                                remove_idx = Some(i);
                                            }
                                        });
                                    }
                                    if let Some(i) = remove_idx {
                                        ct.colors.remove(i);
                                        changed = true;
                                    }
                                    if ct.colors.len() < MAX_THEME_COLORS
                                        && action_button(
                                            ui,
                                            Some(Icon::Plus),
                                            "Добавить цвет",
                                            Vec2::new(146.0, 30.0),
                                            p.accent_soft,
                                            p.accent.gamma_multiply(0.25),
                                            p.accent,
                                            None,
                                            true,
                                        )
                                        .clicked()
                                    {
                                        add_color = true;
                                    }
                                    if add_color {
                                        let palette_next = [
                                            [255, 99, 132],
                                            [66, 220, 255],
                                            [255, 196, 61],
                                            [167, 255, 120],
                                        ];
                                        let pick = palette_next[ct.colors.len() % palette_next.len()];
                                        ct.colors.push(pick);
                                        changed = true;
                                    }
                                    ui.add_space(4.0);
                                    changed |= toggle_row(ui, &mut ct.animate, "Анимация перелива", p);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Скорость перелива:")
                                                .size(12.0)
                                                .color(p.text_muted),
                                        );
                                        let mut sp = ct.safe_speed();
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut sp, 0.15..=3.0)
                                                    .show_value(false),
                                            )
                                            .changed()
                                        {
                                            ct.speed = sp;
                                            changed = true;
                                        }
                                        ui.label(
                                            egui::RichText::new(format!("x{:.1}", sp))
                                                .size(12.0)
                                                .color(p.text),
                                        );
                                    });
                                } else {
                                    ui.label(
                                        egui::RichText::new(
                                            "Градиент выключен: используется основной RGB цвет.",
                                        )
                                        .size(11.5)
                                        .color(p.text_dim),
                                    );
                                }
                                ui.add_space(4.0);
                                changed |= toggle_row(
                                    ui,
                                    &mut ct.use_custom_bg,
                                    "Свой цвет фона интерфейса",
                                    p,
                                );
                                if ct.use_custom_bg {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("Фон:")
                                                .size(12.0)
                                                .color(p.text_muted),
                                        );
                                        if ui.color_edit_button_srgb(&mut ct.bg).changed() {
                                            changed = true;
                                        }
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Скругление углов:")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                    let mut r = ct.corner_radius as u32;
                                    if ui.add(egui::Slider::new(&mut r, 0..=24)).changed() {
                                        ct.corner_radius = r as u8;
                                        changed = true;
                                    }
                                });
                                if action_button(
                                    ui,
                                    Some(Icon::Refresh),
                                    "Сбросить кастомизацию",
                                    Vec2::new(190.0, 30.0),
                                    p.card,
                                    p.card_hover,
                                    p.text,
                                    Some(p.border_bright),
                                    true,
                                )
                                .clicked()
                                {
                                    *ct = CustomTheme::default();
                                    changed = true;
                                }
                            }
                        });
                }

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Язык:").size(12.0).color(p.text_muted));
                    if segmented_pill(ui, "RU", app.cfg.language == Language::Ru, p).clicked() {
                        app.cfg.language = Language::Ru;
                        changed = true;
                    }
                    if segmented_pill(ui, "EN", app.cfg.language == Language::En, p).clicked() {
                        app.cfg.language = Language::En;
                        changed = true;
                    }
                    ui.add_space(14.0);
                    changed |= toggle_row(ui, &mut app.cfg.animated_banner, "Анимация фона", p);
                    ui.add_space(8.0);
                    changed |= toggle_row(ui, &mut app.cfg.compact_sidebar, "Компактное меню", p);
                });
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::Folder, s.settings_game, p);
                ui.add_space(10.0);

                ui.label(
                    egui::RichText::new("Папка Minecraft")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 122.0).max(180.0);
                    if styled_input(ui, &mut app.cfg.game_dir, w, false, p).changed() {
                        changed = true;
                    }
                    if action_button(
                        ui,
                        Some(Icon::Check),
                        "ОК",
                        Vec2::new(66.0, 32.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        app.refresh_local_versions();
                        app.refresh_mods_cache();
                        app.save_cfg();
                        app.toast("Путь обновлён", ToastKind::Success);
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
                        open_path_in_os(&app.cfg.game_dir_path());
                    }
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Изоляция:").size(12.0).color(p.text_muted));
                    if segmented_pill(
                        ui,
                        "По версиям",
                        app.cfg.separate_dir == SeparateDirMode::Version,
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.separate_dir = SeparateDirMode::Version;
                        changed = true;
                    }
                    if segmented_pill(
                        ui,
                        "Общая",
                        app.cfg.separate_dir == SeparateDirMode::None,
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.separate_dir = SeparateDirMode::None;
                        changed = true;
                    }
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Окно:").size(12.0).color(p.text_muted));
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut app.cfg.window_width)
                                .range(640..=3840)
                                .suffix(" px"),
                        )
                        .changed();
                    ui.label("×");
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut app.cfg.window_height)
                                .range(480..=2160)
                                .suffix(" px"),
                        )
                        .changed();
                    ui.add_space(10.0);
                    changed |= toggle_row(ui, &mut app.cfg.fullscreen, "Полный экран", p);
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("После запуска:")
                            .size(12.0)
                            .color(p.text_muted),
                    );
                    if segmented_pill(
                        ui,
                        "Оставить",
                        app.cfg.on_launch == OnLaunchAction::Keep,
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.on_launch = OnLaunchAction::Keep;
                        changed = true;
                    }
                    if segmented_pill(
                        ui,
                        "Свернуть",
                        app.cfg.on_launch == OnLaunchAction::Minimize,
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.on_launch = OnLaunchAction::Minimize;
                        changed = true;
                    }
                    if segmented_pill(
                        ui,
                        "Закрыть",
                        app.cfg.on_launch == OnLaunchAction::Exit,
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.on_launch = OnLaunchAction::Exit;
                        changed = true;
                    }
                    ui.add_space(10.0);
                    changed |= toggle_row(
                        ui,
                        &mut app.cfg.open_console_on_crash,
                        "Консоль при краше",
                        p,
                    );
                });
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    section_header(ui, Icon::Memory, s.settings_java, p);
                    draw_badge(
                        ui,
                        &format!("JDK: {}", app.java_installs.len()),
                        p.accent,
                        p.accent_soft,
                    );
                });
                ui.add_space(10.0);

                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Java:").size(12.0).color(p.text_muted));
                    let current_java_label = if app.cfg.java_mode == "auto" {
                        "Авто".to_string()
                    } else {
                        app.java_installs
                            .iter()
                            .find(|j| j.path.to_string_lossy() == app.cfg.java_mode)
                            .map(|j| j.label.clone())
                            .unwrap_or_else(|| app.cfg.java_mode.clone())
                    };
                    egui::ComboBox::from_id_salt("settings_java_combo")
                        .selected_text(current_java_label)
                        .width(380.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_value(
                                    &mut app.cfg.java_mode,
                                    "auto".to_string(),
                                    "Авто",
                                )
                                .changed()
                            {
                                changed = true;
                            }
                            for j in &app.java_installs {
                                let p_str = j.path.to_string_lossy().to_string();
                                if ui
                                    .selectable_value(&mut app.cfg.java_mode, p_str, &j.label)
                                    .changed()
                                {
                                    changed = true;
                                }
                            }
                        });
                    if icon_button(
                        ui,
                        Icon::Refresh,
                        30.0,
                        p,
                        p.text_muted,
                        p.surface,
                        p.card_hover,
                        "Пересканировать Java",
                    )
                    .clicked()
                    {
                        app.java_installs = detect_java_installs();
                        app.toast(
                            format!("Найдено JDK: {}", app.java_installs.len()),
                            ToastKind::Info,
                        );
                    }
                });

                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Скачать Java (Eclipse Temurin):")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for major in [8u32, 17, 21, 25] {
                        let has_it = app.java_installs.iter().any(|j| j.major == major);
                        let is_dl = app.java_dl_busy == Some(major);
                        let lbl = if is_dl {
                            format!("Java {}...", major)
                        } else if has_it {
                            format!("Java {} ✓", major)
                        } else {
                            format!("Скачать Java {}", major)
                        };
                        if action_button(
                            ui,
                            Some(if has_it { Icon::Check } else { Icon::Download }),
                            &lbl,
                            Vec2::new(118.0, 30.0),
                            if has_it { p.accent_deep } else { p.surface },
                            p.card_hover,
                            if has_it { p.accent } else { p.text },
                            Some(if has_it { p.accent } else { p.border_bright }),
                            app.java_dl_busy.is_none(),
                        )
                        .clicked()
                        {
                            app.start_java_download(major);
                        }
                    }
                    if app.java_dl_busy.is_some() {
                        ui.spinner();
                    }
                });

                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Свой путь к Java (пусто = автоподбор):")
                        .size(11.0)
                        .color(p.text_dim),
                );
                ui.horizontal(|ui| {
                    let jw = (ui.available_width() - 134.0).max(180.0);
                    styled_input(ui, &mut app.custom_java_input, jw, false, p);
                    if icon_button(
                        ui,
                        Icon::Folder,
                        32.0,
                        p,
                        p.text_muted,
                        p.surface,
                        p.card_hover,
                        "Выбрать файл java",
                    )
                    .clicked()
                    {
                        app.start_pick_custom_java();
                    }
                    if action_button(
                        ui,
                        Some(Icon::Check),
                        "ОК",
                        Vec2::new(66.0, 32.0),
                        p.accent,
                        blend(p.accent, egui::Color32::WHITE, 0.14),
                        p.accent_text,
                        None,
                        true,
                    )
                    .clicked()
                    {
                        let trimmed = app.custom_java_input.trim();
                        if trimmed.is_empty() {
                            app.cfg.java_mode = "auto".to_string();
                            app.toast("Включён автоподбор Java", ToastKind::Success);
                        } else if std::path::Path::new(trimmed).is_file() {
                            app.cfg.java_mode = trimmed.to_string();
                            app.toast("Своя Java сохранена", ToastKind::Success);
                        } else {
                            app.toast("Файл Java не найден", ToastKind::Error);
                        }
                        app.save_cfg();
                    }
                });

                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    changed |= toggle_row(ui, &mut app.cfg.auto_memory, "Авто ОЗУ", p);
                    ui.add_space(12.0);
                    changed |= toggle_row(ui, &mut app.cfg.max_xms, "Xms = Xmx", p);
                });

                ui.add_space(10.0);
                let max_ram = app.total_ram_mb.max(2048);
                let eff_ram = app.cfg.effective_memory_mb(max_ram);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Память (-Xmx):")
                            .size(12.5)
                            .color(p.text_muted),
                    );
                    draw_badge(ui, &format!("{} MB", eff_ram), p.accent, p.accent_soft);
                    ui.label(
                        egui::RichText::new(format!("из {} MB", max_ram))
                            .size(11.0)
                            .color(p.text_dim),
                    );
                });
                if !app.cfg.auto_memory {
                    ui.add_space(4.0);
                    let sw = (ui.available_width() - 16.0).clamp(220.0, 560.0);
                    if styled_slider_u32(ui, &mut app.cfg.memory_mb, 512..=max_ram, 256, sw, p) {
                        changed = true;
                    }
                }

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("JVM:").size(12.0).color(p.text_muted));
                    for (preset, lbl) in [
                        (JvmPreset::Off, "Выкл"),
                        (JvmPreset::DefaultG1, "G1GC"),
                        (JvmPreset::Aikar, "Aikar"),
                        (JvmPreset::GenerationalZgc, "Gen ZGC"),
                        (JvmPreset::Custom, "Свои"),
                    ] {
                        if segmented_pill(ui, lbl, app.cfg.jvm_preset == preset, p).clicked() {
                            app.cfg.jvm_preset = preset;
                            changed = true;
                        }
                    }
                });

                ui.add_space(10.0);
                let w = ui.available_width();
                ui.label(
                    egui::RichText::new("Доп. JVM аргументы")
                        .size(11.0)
                        .color(p.text_dim),
                );
                changed |= styled_input(ui, &mut app.cfg.custom_jvm_args, w, false, p).changed();
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Доп. аргументы игры")
                        .size(11.0)
                        .color(p.text_dim),
                );
                changed |= styled_input(ui, &mut app.cfg.custom_game_args, w, false, p).changed();
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::Cpu, s.settings_perf, p);
                ui.add_space(10.0);

                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("GPU:").size(12.0).color(p.text_muted));
                    for (mode, lbl) in [
                        (GpuMode::Auto, "Авто"),
                        (GpuMode::Integrated, "Встроенная"),
                        (GpuMode::Discrete, "Дискретная"),
                    ] {
                        if segmented_pill(ui, lbl, app.cfg.gpu_mode == mode, p).clicked() {
                            app.cfg.gpu_mode = mode;
                            changed = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    changed |= toggle_row(ui, &mut app.cfg.use_gamemode, "GameMode", p);
                    draw_badge(
                        ui,
                        if app.gamemode_ok { "OK" } else { "NO" },
                        if app.gamemode_ok { p.success } else { p.warning },
                        p.surface,
                    );
                    ui.add_space(14.0);
                    changed |= toggle_row(ui, &mut app.cfg.verify_hashes, "Проверка SHA1", p);
                });

                ui.add_space(10.0);
                let mut dl_u32 = app.cfg.concurrent_downloads as u32;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Потоки загрузки:")
                            .size(12.0)
                            .color(p.text_muted),
                    );
                    draw_badge(ui, &format!("{}", dl_u32), p.accent, p.accent_soft);
                });
                ui.add_space(4.0);
                if styled_slider_u32(ui, &mut dl_u32, 1..=16, 1, 280.0, p) {
                    app.cfg.concurrent_downloads = dl_u32 as usize;
                    changed = true;
                }
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::ElyBy, s.settings_ely, p);
                ui.add_space(10.0);

                changed |= toggle_row(
                    ui,
                    &mut app.cfg.use_authlib_injector,
                    "authlib-injector (скины и плащи Ely.by, Milwhy)",
                    p,
                );
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::Discord, "Discord Rich Presence", p);
                ui.add_space(10.0);
                changed |= toggle_row(
                    ui,
                    &mut app.cfg.discord_rpc_enabled,
                    "Discord RPC",
                    p,
                );
            });

            ui.add_space(12.0);

            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(ui, Icon::Sliders, s.settings_versions, p);
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    changed |= toggle_row(ui, &mut app.cfg.filters.release, s.filter_releases, p);
                    changed |=
                        toggle_row(ui, &mut app.cfg.filters.snapshot, s.filter_snapshots, p);
                    changed |=
                        toggle_row(ui, &mut app.cfg.filters.modified, s.filter_modified, p);
                    changed |= toggle_row(ui, &mut app.cfg.filters.old_beta, s.filter_beta, p);
                    changed |= toggle_row(ui, &mut app.cfg.filters.old_alpha, s.filter_alpha, p);
                });
            });
        });

    if changed {
        app.save_cfg();
    }
}
