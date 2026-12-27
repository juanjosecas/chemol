//! Image exports. They all draw the page with `render::render_page_content`.

pub mod metrics;
mod pdf;
mod png;
mod svg;
#[cfg(test)]
mod tests;

pub use pdf::export_pdf;
pub use png::{export_png, render_image, PngOptions};
pub use svg::export_svg;

use egui::{Pos2, Rect, Vec2};

use crate::model::{AtomFontType, Page, StructureStyle};
use crate::render::{render_page_content, RenderOverlay, ViewTransform};
use crate::scene::{Primitive, Surface, VectorScene};
use crate::theme::ThemePalette;

/// Points per canvas unit.
const PT_PER_UNIT: f32 = 1.0 / crate::model::PT_TO_PX;

const VIEW: ViewTransform = ViewTransform { origin: Pos2::ZERO, pan: Vec2::ZERO, zoom: 1.0 };

fn draw(surface: &dyn Surface, page: &Page, style: &StructureStyle, ball_and_stick: bool) {
    // Figures use the light sheet colors whatever the interface theme, without editing marks
    let colors = ThemePalette::original().canvas_colors(false);
    let style = StructureStyle { error_highlighting: false, ..style.clone() };
    let overlay = RenderOverlay::content_only(ball_and_stick);
    render_page_content(surface, &VIEW, page, &style, &overlay, &colors);
}

/// Content of a page and the area it covers including the margin, or `None` for an empty page.
fn record(page: &Page, style: &StructureStyle, ball_and_stick: bool) -> Option<(Vec<Primitive>, Rect)> {
    let face = match style.atom_font {
        AtomFontType::Arial | AtomFontType::Helvetica => metrics::Face::Sans,
        AtomFontType::TimesNewRoman => metrics::Face::Serif,
        AtomFontType::CourierNew => metrics::Face::Mono,
    };
    let scene = VectorScene::new(face);
    draw(&scene, page, style, ball_and_stick);
    let bounds = scene.bounds();
    bounds.is_finite().then(|| (scene.into_primitives(), bounds.expand(style.margin_px())))
}

const EMPTY_PAGE: &str = "The page is empty, so there is nothing to export.";
