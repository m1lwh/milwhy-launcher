use crate::app::MilwhyApp;
use crate::i18n::Strings;
use crate::mascot::season::Season;
use crate::models::config::Language;
use crate::theme::{draw_card_frame, section_header, segmented_pill, Palette};
use crate::ui::icons::Icon;
use egui::Ui;

/// Hidden DEV section: available only for the owner's Milwhy account.
/// Lets the owner pin the mascot season manually (or return to automatic).
pub fn show(app: &mut MilwhyApp, ui: &mut Ui, p: &Palette, _s: &Strings) {
    if !app.is_dev_owner() {
        return;
    }
    let ru = app.cfg.language == Language::Ru;
    let mut changed = false;

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            draw_card_frame(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                section_header(
                    ui,
                    Icon::Terminal,
                    if ru {
                        "DEV: сезон маскота"
                    } else {
                        "DEV: mascot season"
                    },
                    p,
                );
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(if ru {
                        "Ручная смена времени года для маскота. Влияет только на этот аккаунт и сохраняется локально."
                    } else {
                        "Manual season override for the mascot. Applies only to this account and is stored locally."
                    })
                    .size(11.5)
                    .color(p.text_muted),
                );
                ui.add_space(12.0);

                ui.label(
                    egui::RichText::new(if ru {
                        "Зимний снег (только декабрь–февраль)"
                    } else {
                        "Winter snow (December–February only)"
                    })
                    .size(12.0)
                    .color(p.text),
                );
                changed |= crate::theme::toggle_row(
                    ui,
                    &mut app.cfg.winter_snow_enabled,
                    if ru { "Зимний эффект" } else { "Winter effect" },
                    p,
                );
                ui.add_space(12.0);

                ui.horizontal_wrapped(|ui| {
                    if segmented_pill(
                        ui,
                        if ru { "Авто" } else { "Auto" },
                        app.cfg.mascot.dev_season.is_none(),
                        p,
                    )
                    .clicked()
                    {
                        app.cfg.mascot.dev_season = None;
                        changed = true;
                    }
                    for season in Season::ALL {
                        if segmented_pill(
                            ui,
                            season.label(ru),
                            app.cfg.mascot.dev_season == Some(season),
                            p,
                        )
                        .clicked()
                        {
                            app.cfg.mascot.dev_season = Some(season);
                            changed = true;
                        }
                    }
                });

                ui.add_space(12.0);
                let auto_label = app.mascot.auto_season_label(ru);
                let eff_label = app.mascot.season_label(ru);
                ui.label(
                    egui::RichText::new(if ru {
                        format!("Сейчас на экране: {}", eff_label)
                    } else {
                        format!("Currently shown: {}", eff_label)
                    })
                    .size(12.0)
                    .color(p.text),
                );
                ui.label(
                    egui::RichText::new(if ru {
                        format!("Сезон по календарю: {}", auto_label)
                    } else {
                        format!("Calendar season: {}", auto_label)
                    })
                    .size(11.5)
                    .color(p.text_muted),
                );

                ui.add_space(12.0);
                if app.cfg.mascot.enabled
                    && app.cfg.mascot.character == crate::models::config::MascotCharacter::MilwyFox
                {
                    ui.label(
                        egui::RichText::new(if ru {
                            "Подсказка: лису можно перетаскивать мышью; после отпускания в пустоте она упадёт на ближайший блок."
                        } else {
                            "Tip: drag the fox with the mouse; dropped in empty space it falls onto the nearest block below."
                        })
                        .size(11.5)
                        .color(p.text_dim),
                    );
                }
            });
        });

    if changed {
        app.save_cfg();
    }
}
