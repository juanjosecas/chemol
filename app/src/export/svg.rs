use std::fmt::Write;

use egui::{Color32, Stroke};

use super::metrics::Face;
use super::{record, EMPTY_PAGE, PT_PER_UNIT};
use crate::formats::escape_xml;
use crate::model::{AtomFontType, Page, StructureStyle};
use crate::scene::{unblended, Primitive};

fn paint(attribute: &str, color: Color32) -> String {
    let [r, g, b, a] = unblended(color);
    match a {
        0 => format!(r#" {attribute}="none""#),
        255 => format!(r##" {attribute}="#{r:02x}{g:02x}{b:02x}""##),
        _ => format!(
            r##" {attribute}="#{r:02x}{g:02x}{b:02x}" {attribute}-opacity="{:.3}""##,
            f32::from(a) / 255.0
        ),
    }
}

fn outline(stroke: Stroke) -> String {
    if stroke.width <= 0.0 || stroke.color.a() == 0 {
        return String::new();
    }
    format!(r#"{} stroke-width="{:.2}""#, paint("stroke", stroke.color), stroke.width)
}

/// Export a page as SVG at its physical size.
pub fn export_svg(page: &Page, style: &StructureStyle, ball_and_stick: bool) -> Result<String, String> {
    let (primitives, frame) = record(page, style, ball_and_stick).ok_or(EMPTY_PAGE)?;
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{:.2}pt" height="{:.2}pt" viewBox="{:.2} {:.2} {:.2} {:.2}">"#,
        frame.width() * PT_PER_UNIT,
        frame.height() * PT_PER_UNIT,
        frame.min.x,
        frame.min.y,
        frame.width(),
        frame.height()
    );
    for primitive in &primitives {
        let _ = match primitive {
            Primitive::Line { points: [a, b], stroke } => writeln!(
                out,
                r#"  <line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke-linecap="round"{}/>"#,
                a.x, a.y, b.x, b.y, outline(*stroke)
            ),
            Primitive::Ellipse { center, radius, fill, stroke } => writeln!(
                out,
                r#"  <ellipse cx="{:.2}" cy="{:.2}" rx="{:.2}" ry="{:.2}"{}{}/>"#,
                center.x, center.y, radius.x, radius.y, paint("fill", *fill), outline(*stroke)
            ),
            Primitive::Rect { rect, corner, fill, stroke } => writeln!(
                out,
                r#"  <rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}"{}{}/>"#,
                rect.min.x, rect.min.y, rect.width(), rect.height(), corner,
                paint("fill", *fill), outline(*stroke)
            ),
            Primitive::Polygon { points, fill } => {
                let points: Vec<String> =
                    points.iter().map(|p| format!("{:.2},{:.2}", p.x, p.y)).collect();
                writeln!(out, r#"  <polygon points="{}"{}/>"#, points.join(" "), paint("fill", *fill))
            }
            Primitive::Text { baseline, text, size, face, color } => {
                let family = match face {
                    Face::Mono => AtomFontType::CourierNew.svg_family(),
                    _ => style.atom_font.svg_family(),
                };
                writeln!(
                    out,
                    r#"  <text x="{:.2}" y="{:.2}" font-family="{family}" font-size="{size:.2}" xml:space="preserve"{}>{}</text>"#,
                    baseline.x, baseline.y, paint("fill", *color), escape_xml(text)
                )
            }
        };
    }
    out.push_str("</svg>\n");
    Ok(out)
}
