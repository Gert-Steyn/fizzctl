#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actuation_page;
mod advanced_page;
mod app;
mod backup;
mod calibration_page;
mod capture;
mod demo;
mod key_test_page;
mod keyboard_view;
mod keymap_page;
mod light_preview;
mod macros_page;
mod neu;
mod socd_page;
mod worker;

/// Window title, and the name of the app's data folder: don't change it, or
/// saved settings and backups are left behind.
const APP_NAME: &str = "Fizz control";

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/window.png"))
        .expect("the bundled icon is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_icon(icon)
            // Linux desktops find the icon through linux/fizz-control.desktop,
            // which must have this name.
            .with_app_id("fizz-control")
            .with_inner_size([1180.0, 800.0])
            .with_min_inner_size([940.0, 620.0]),
        // eframe would name the settings folder after the app id. Keep it where
        // it has always been.
        persistence_path: eframe::storage_dir(APP_NAME).map(|dir| dir.join("app.ron")),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            neu::install(
                &cc.egui_ctx,
                &neu::Fonts {
                    regular: include_bytes!("../assets/fonts/Montserrat-Regular.ttf"),
                    medium: include_bytes!("../assets/fonts/Montserrat-Medium.ttf"),
                    semibold: include_bytes!("../assets/fonts/Montserrat-SemiBold.ttf"),
                    bold: include_bytes!("../assets/fonts/Montserrat-Bold.ttf"),
                    mono: include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
                    icons: lucide_icons::LUCIDE_FONT_BYTES,
                },
            );
            Ok(Box::new(app::FizzApp::new(cc)))
        }),
    )
}
