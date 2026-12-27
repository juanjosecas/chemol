//! Program logo and the About window.

use egui::{Color32, ColorImage, Context, RichText, TextureHandle, TextureOptions, Vec2};

/// The symbol on a white tile, readable on light and dark backgrounds.
pub const ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");
const LOGO_PNG: &[u8] = include_bytes!("../../../assets/logo-transparent.png");

/// Decode an embedded image once and keep it for the life of the interface.
fn texture(ctx: &Context, name: &str, png: &[u8]) -> Option<TextureHandle> {
    let id = egui::Id::new(("embedded image", name));
    if let Some(known) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(known);
    }
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let pixels = ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    let options = TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..TextureOptions::LINEAR };
    let handle = ctx.load_texture(name, pixels, options);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// The symbol, `side` points wide.
pub fn icon(ui: &mut egui::Ui, side: f32) {
    if let Some(t) = texture(ui.ctx(), "icon", ICON_PNG) {
        ui.add(egui::Image::new((t.id(), Vec2::splat(side))));
    }
}

pub fn about_window(ctx: &Context, open: &mut bool) {
    egui::Window::new("About CheMol").open(open).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            // The lettering is dark, so it needs a light background in every theme
            egui::Frame::new().fill(Color32::WHITE).corner_radius(10).inner_margin(16).show(ui, |ui| {
                if let Some(t) = texture(ctx, "logo", LOGO_PNG) {
                    ui.add(egui::Image::new((t.id(), t.size_vec2() * (180.0 / t.size_vec2().y))));
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Chemical structure and reaction-scheme editor").strong());
            ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
            ui.label("Apache License 2.0");
            ui.hyperlink("https://github.com/juanjosecas/chemol");
        });
    });
}
