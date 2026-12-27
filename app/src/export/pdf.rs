//! Minimal PDF 1.4 writer: vector paths and text in the standard fonts.

use std::collections::BTreeSet;
use std::fmt::Write;

use egui::{Color32, Pos2, Rect, Stroke};

use super::metrics::{glyph_width, symbol, win_ansi, Face};
use super::{record, EMPTY_PAGE, PT_PER_UNIT};
use crate::model::{Document, StructureStyle};
use crate::scene::{unblended, Primitive};

/// Control point distance that makes a cubic Bézier follow a quarter of an ellipse.
const ARC: f32 = 0.552_285;

struct Content<'a> {
    ops: String,
    alphas: &'a mut BTreeSet<u8>,
}

impl Content<'_> {
    fn op(&mut self, operands: &[f32], operator: &str) {
        for v in operands {
            let _ = write!(self.ops, "{v:.3} ");
        }
        self.ops.push_str(operator);
        self.ops.push('\n');
    }

    /// Set one color for filling or stroking, including its opacity.
    fn color(&mut self, color: Color32, operator: &str) {
        let [r, g, b, a] = unblended(color);
        self.alphas.insert(a);
        let _ = writeln!(self.ops, "/A{a} gs");
        self.op(&[r, g, b].map(|c| f32::from(c) / 255.0), operator);
    }

    /// Fill and then outline the path that `path` writes.
    fn shape(&mut self, fill: Color32, stroke: Stroke, path: impl Fn(&mut Self)) {
        if fill.a() > 0 {
            self.color(fill, "rg");
            path(self);
            self.ops.push_str("f\n");
        }
        if stroke.width > 0.0 && stroke.color.a() > 0 {
            self.color(stroke.color, "RG");
            self.op(&[stroke.width], "w");
            path(self);
            self.ops.push_str("S\n");
        }
    }

    fn rounded(&mut self, r: Rect, rx: f32, ry: f32) {
        let (kx, ky) = (rx * (1.0 - ARC), ry * (1.0 - ARC));
        let (l, t, right, b) = (r.min.x, r.min.y, r.max.x, r.max.y);
        self.op(&[l + rx, t], "m");
        self.op(&[right - rx, t], "l");
        self.op(&[right - kx, t, right, t + ky, right, t + ry], "c");
        self.op(&[right, b - ry], "l");
        self.op(&[right, b - ky, right - kx, b, right - rx, b], "c");
        self.op(&[l + rx, b], "l");
        self.op(&[l + kx, b, l, b - ky, l, b - ry], "c");
        self.op(&[l, t + ry], "l");
        self.op(&[l, t + ky, l + kx, t, l + rx, t], "c");
        self.ops.push_str("h\n");
    }

    fn text(&mut self, at: Pos2, text: &str, size: f32, face: Face, color: Color32) -> Result<(), String> {
        let main = match face {
            Face::Sans => "F1",
            Face::Serif => "F2",
            Face::Mono => "F3",
        };
        self.color(color, "rg");
        let mut x = at.x;
        for c in text.chars() {
            let (font, code) = if let Some(code) = win_ansi(c) {
                (main, code)
            } else if let Some(code) = symbol(c) {
                ("F4", code)
            } else {
                return Err(format!(
                    "The PDF fonts do not have the character \"{c}\". Change that text or export to SVG."
                ));
            };
            // Each character is placed on its own, so layout does not depend on the viewer's font.
            // The page is flipped, so the text matrix flips the glyphs back.
            let _ = writeln!(
                self.ops,
                "BT /{font} {size:.3} Tf 1 0 0 -1 {x:.3} {:.3} Tm <{code:02X}> Tj ET",
                at.y
            );
            x += glyph_width(face, c) * size;
        }
        Ok(())
    }

    fn primitive(&mut self, primitive: &Primitive) -> Result<(), String> {
        match primitive {
            Primitive::Line { points: [a, b], stroke } => {
                self.shape(Color32::TRANSPARENT, *stroke, |c| {
                    c.op(&[a.x, a.y], "m");
                    c.op(&[b.x, b.y], "l");
                });
            }
            Primitive::Ellipse { center, radius, fill, stroke } => {
                let r = Rect::from_center_size(*center, *radius * 2.0);
                self.shape(*fill, *stroke, |c| c.rounded(r, radius.x, radius.y));
            }
            Primitive::Rect { rect, corner, fill, stroke } => {
                let r = corner.min(rect.width() * 0.5).min(rect.height() * 0.5);
                self.shape(*fill, *stroke, |c| {
                    if r > 0.0 {
                        c.rounded(*rect, r, r);
                    } else {
                        c.op(&[rect.min.x, rect.min.y, rect.width(), rect.height()], "re");
                    }
                });
            }
            Primitive::Polygon { points, fill } => self.shape(*fill, Stroke::NONE, |c| {
                for (i, p) in points.iter().enumerate() {
                    c.op(&[p.x, p.y], if i == 0 { "m" } else { "l" });
                }
                c.ops.push_str("h\n");
            }),
            Primitive::Text { baseline, text, size, face, color } => {
                self.text(*baseline, text, *size, *face, *color)?;
            }
        }
        Ok(())
    }
}

/// Export every page that has content, each one as a PDF page of its physical size.
pub fn export_pdf(doc: &Document, ball_and_stick: bool) -> Result<Vec<u8>, String> {
    let style: &StructureStyle = &doc.style;
    let mut alphas = BTreeSet::new();
    let mut pages = Vec::new();
    for page in &doc.pages {
        let Some((primitives, frame)) = record(page, style, ball_and_stick) else {
            continue;
        };
        let mut content = Content { ops: String::from("1 J 1 j\n"), alphas: &mut alphas };
        let k = PT_PER_UNIT;
        content.op(&[k, 0.0, 0.0, -k, -frame.min.x * k, frame.max.y * k], "cm");
        for primitive in &primitives {
            content.primitive(primitive).map_err(|e| format!("{}: {e}", page.name))?;
        }
        pages.push((content.ops, frame.size() * k));
    }
    if pages.is_empty() {
        return Err(EMPTY_PAGE.into());
    }

    // Objects: 1 catalog, 2 page tree, 3 resources, 4 to 7 fonts, then a page and its content for each page
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 8 + 2 * i)).collect();
    let mut resources =
        String::from("<< /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R >> /ExtGState <<");
    for a in &alphas {
        let v = f32::from(*a) / 255.0;
        let _ = write!(resources, " /A{a} << /ca {v:.3} /CA {v:.3} >>");
    }
    resources.push_str(" >> >>");

    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Count {} /Kids [{}] >>", pages.len(), kids.join(" ")),
        resources,
    ];
    for font in ["Helvetica", "Times-Roman", "Courier", "Symbol"] {
        // Symbol has its own built-in encoding
        let encoding = if font == "Symbol" { "" } else { " /Encoding /WinAnsiEncoding" };
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font}{encoding} >>"));
    }
    for (i, (ops, size)) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources 3 0 R /Contents {} 0 R >>",
            size.x,
            size.y,
            9 + 2 * i
        ));
        objects.push(format!("<< /Length {} >>\nstream\n{ops}endstream", ops.len()));
    }

    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{object}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    let count = objects.len() + 1;
    let mut tail = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let _ = write!(tail, "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n");
    out.extend(tail.bytes());
    Ok(out)
}
