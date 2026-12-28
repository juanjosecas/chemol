mod app;
mod aromaticity;
mod canon;
mod chemistry;
#[cfg(test)]
mod chemistry_tests;
#[cfg(test)]
mod structure_tests;
mod data_loss;
mod elements;
mod export;
mod formats;
mod graph;
mod isotopes;
mod layout;
mod model;
mod nomenclature;
mod recovery;
mod render;
mod scene;
mod selection;
mod stereo;
mod storage;
mod templates;
mod theme;
mod ui;
mod validate;

use std::path::PathBuf;

use app::MolSketchApp;
use theme::UiThemeConfig;

struct LaunchArgs {
    screenshot_path: Option<PathBuf>,
    theme_override: Option<UiThemeConfig>,
    open_theme_picker: bool,
    open_style_settings: bool,
    open_about: bool,
    file: Option<String>,
}

fn parse_launch_args() -> LaunchArgs {
    let mut screenshot_path = None;
    let mut theme_override = None;
    let mut open_theme_picker = false;
    let mut open_style_settings = false;
    let mut open_about = false;
    let mut file = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot_path = args.next().map(PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot_path = Some(PathBuf::from(rest));
        } else if arg == "--theme" {
            if let Some(val) = args.next() {
                theme_override = UiThemeConfig::from_cli_name(&val);
            }
        } else if let Some(rest) = arg.strip_prefix("--theme=") {
            theme_override = UiThemeConfig::from_cli_name(rest);
        } else if arg == "--open-theme-picker" {
            open_theme_picker = true;
        } else if arg == "--open-style-settings" {
            open_style_settings = true;
        } else if arg == "--open-about" {
            open_about = true;
        } else if !arg.starts_with('-') {
            file = Some(arg);
        }
    }
    LaunchArgs {
        screenshot_path,
        theme_override,
        open_theme_picker,
        open_style_settings,
        open_about,
        file,
    }
}

fn main() -> eframe::Result<()> {
    let launch = parse_launch_args();
    let is_screenshot = launch.screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("CheMol — Chemical Structure Editor")
        .with_inner_size([1240.0, 780.0])
        .with_min_inner_size([900.0, 600.0])
        // Wayland takes the icon from chemol.desktop, matched by this name
        .with_app_id("chemol");
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ui::about::ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if is_screenshot {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    let screenshot_path = launch.screenshot_path;
    let theme_override = launch.theme_override;
    let open_theme_picker = launch.open_theme_picker;
    let open_style_settings = launch.open_style_settings;
    let open_about = launch.open_about;
    let file = launch.file;

    eframe::run_native(
        "CheMol",
        options,
        Box::new(move |cc| {
            let mut app = MolSketchApp::new(
                cc,
                screenshot_path,
                theme_override,
                open_theme_picker,
                open_style_settings,
            );
            if open_about {
                app.open_about();
            }
            if let Some(file) = file {
                app.open_from_command_line(&file);
            }
            Ok(Box::new(app))
        }),
    )
}
