mod app;
mod core;
mod i18n;
mod mascot;
mod models;
mod platform;
mod snow;
mod theme;
mod ui;

use app::MilwhyApp;
use egui::{FontData, FontDefinitions, FontFamily, Vec2};
use std::sync::Arc;

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let regular = include_bytes!("../assets/fonts/NotoSans-Regular.ttf");
    let semibold = include_bytes!("../assets/fonts/NotoSans-SemiBold.ttf");
    let mono = include_bytes!("../assets/fonts/NotoSansMono-Regular.ttf");
    let fallback = include_bytes!("../assets/fonts/DejaVuSans.ttf");

    fonts.font_data.insert(
        "noto_regular".to_owned(),
        Arc::new(FontData::from_static(regular)),
    );
    fonts.font_data.insert(
        "noto_semibold".to_owned(),
        Arc::new(FontData::from_static(semibold)),
    );
    fonts.font_data.insert(
        "noto_mono".to_owned(),
        Arc::new(FontData::from_static(mono)),
    );
    fonts.font_data.insert(
        "dejavu_fallback".to_owned(),
        Arc::new(FontData::from_static(fallback)),
    );

    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "noto_regular".to_owned());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .push("dejavu_fallback".to_owned());
    let sb = fonts
        .families
        .entry(FontFamily::Name("semibold".into()))
        .or_default();
    sb.push("noto_semibold".to_owned());
    sb.push("noto_regular".to_owned());
    sb.push("dejavu_fallback".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "noto_mono".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .push("dejavu_fallback".to_owned());

    ctx.set_fonts(fonts);
}

fn load_window_icon() -> egui::IconData {
    let bytes = include_bytes!("../assets/images/app_icon.png");
    if let Ok(img) = image::load_from_memory(bytes) {
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();
        return egui::IconData {
            rgba: rgba.into_raw(),
            width,
            height,
        };
    }
    egui::IconData {
        rgba: vec![0; 4],
        width: 1,
        height: 1,
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
    {
        println!("Milwhy Launcher {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if core::updater::try_update_and_launch().unwrap_or(false) {
        return Ok(());
    }
    core::memory::limit_heap_growth();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Milwhy Launcher")
        .with_inner_size(Vec2::new(1120.0, 700.0))
        .with_icon(Arc::new(load_window_icon()));
    let viewport = if platform::is_i3() {
        viewport.with_min_inner_size(Vec2::new(320.0, 240.0))
    } else {
        viewport.with_min_inner_size(Vec2::new(920.0, 580.0))
    };
    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Milwhy Launcher",
        native_options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            Ok(Box::new(MilwhyApp::new(cc)))
        }),
    )
}
