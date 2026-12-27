//! Drawing surface shared by the canvas and the image exports.
//!
//! `render.rs` draws through [`Surface`], so the screen, SVG, PDF and PNG show the same content.

use std::cell::{Cell, RefCell};

use egui::{Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

use crate::export::metrics::{glyph_width, Face};

/// Color with opacity, blended the same way on screen, in PNG and in the vector formats.
pub fn translucent([r, g, b, a]: [u8; 4]) -> Color32 {
    let k = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(k(r), k(g), k(b), a)
}

/// Inverse of [`translucent`], up to rounding.
pub fn unblended(color: Color32) -> [u8; 4] {
    let [r, g, b, a] = color.to_array();
    let k = |c: u8| (f32::from(c) * 255.0 / f32::from(a.max(1))).round().min(255.0) as u8;
    [k(r), k(g), k(b), a]
}

pub trait Surface {
    /// Straight line with round ends.
    fn line_segment(&self, points: [Pos2; 2], stroke: Stroke);
    fn ellipse(&self, center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke);
    /// Rectangle whose outline is centered on its edge.
    fn rect(&self, rect: Rect, corner: f32, fill: Color32, stroke: Stroke);
    fn polygon(&self, points: Vec<Pos2>, fill: Color32);
    /// One run of characters that starts at `baseline`.
    fn glyphs(&self, baseline: Pos2, text: &str, size: f32, mono: bool, color: Color32);
    fn glyphs_width(&self, text: &str, size: f32, mono: bool) -> f32;

    fn circle_filled(&self, center: Pos2, radius: f32, fill: Color32) {
        self.ellipse(center, Vec2::splat(radius), fill, Stroke::NONE);
    }

    fn circle_stroke(&self, center: Pos2, radius: f32, stroke: Stroke) {
        self.ellipse(center, Vec2::splat(radius), Color32::TRANSPARENT, stroke);
    }
}

fn font_id(size: f32, mono: bool) -> FontId {
    FontId::new(size, if mono { FontFamily::Monospace } else { FontFamily::Proportional })
}

impl Surface for Painter {
    fn line_segment(&self, points: [Pos2; 2], stroke: Stroke) {
        Painter::line_segment(self, points, stroke);
        // egui lines have flat ends, which leave a notch where bonds meet. Translucent
        // lines are left alone because the overlap would show.
        if stroke.color.is_opaque() {
            for p in points {
                Painter::circle_filled(self, p, stroke.width * 0.5, stroke.color);
            }
        }
    }

    fn ellipse(&self, center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke) {
        if radius.x == radius.y {
            self.circle(center, radius.x, fill, stroke);
        } else {
            self.add(Shape::Ellipse(egui::epaint::EllipseShape { center, radius, fill, stroke }));
        }
    }

    fn rect(&self, rect: Rect, corner: f32, fill: Color32, stroke: Stroke) {
        let corner = corner.clamp(0.0, 255.0) as u8;
        Painter::rect(self, rect, corner, fill, stroke, StrokeKind::Middle);
    }

    fn polygon(&self, points: Vec<Pos2>, fill: Color32) {
        self.add(Shape::convex_polygon(points, fill, Stroke::NONE));
    }

    fn glyphs(&self, baseline: Pos2, text: &str, size: f32, mono: bool, color: Color32) {
        let galley = self.layout_no_wrap(text.to_owned(), font_id(size, mono), color);
        let Some(ascent) = galley.rows.first().and_then(|r| r.glyphs.first()).map(|g| g.pos.y) else {
            return;
        };
        self.galley(baseline - Vec2::new(0.0, ascent), galley, color);
    }

    fn glyphs_width(&self, text: &str, size: f32, mono: bool) -> f32 {
        self.layout_no_wrap(text.to_owned(), font_id(size, mono), Color32::BLACK).size().x
    }
}

/// Recorded drawing, in the coordinates it was drawn with.
#[derive(Clone, Debug)]
pub enum Primitive {
    Line { points: [Pos2; 2], stroke: Stroke },
    Ellipse { center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke },
    Rect { rect: Rect, corner: f32, fill: Color32, stroke: Stroke },
    Polygon { points: Vec<Pos2>, fill: Color32 },
    Text { baseline: Pos2, text: String, size: f32, face: Face, color: Color32 },
}

/// Surface that records primitives for the vector formats.
pub struct VectorScene {
    face: Face,
    primitives: RefCell<Vec<Primitive>>,
    bounds: Cell<Rect>,
}

impl VectorScene {
    pub fn new(face: Face) -> Self {
        Self { face, primitives: RefCell::default(), bounds: Cell::new(Rect::NOTHING) }
    }

    fn push(&self, bounds: Rect, primitive: Primitive) {
        self.bounds.set(self.bounds.get().union(bounds));
        self.primitives.borrow_mut().push(primitive);
    }

    /// Area covered by everything drawn. Not finite when nothing was drawn.
    pub fn bounds(&self) -> Rect {
        self.bounds.get()
    }

    pub fn into_primitives(self) -> Vec<Primitive> {
        self.primitives.into_inner()
    }
}

impl Surface for VectorScene {
    fn line_segment(&self, points: [Pos2; 2], stroke: Stroke) {
        let area = Rect::from_two_pos(points[0], points[1]).expand(stroke.width * 0.5);
        self.push(area, Primitive::Line { points, stroke });
    }

    fn ellipse(&self, center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke) {
        let area = Rect::from_center_size(center, radius * 2.0).expand(stroke.width * 0.5);
        self.push(area, Primitive::Ellipse { center, radius, fill, stroke });
    }

    fn rect(&self, rect: Rect, corner: f32, fill: Color32, stroke: Stroke) {
        self.push(rect.expand(stroke.width * 0.5), Primitive::Rect { rect, corner, fill, stroke });
    }

    fn polygon(&self, points: Vec<Pos2>, fill: Color32) {
        self.push(Rect::from_points(&points), Primitive::Polygon { points, fill });
    }

    fn glyphs(&self, baseline: Pos2, text: &str, size: f32, mono: bool, color: Color32) {
        if text.is_empty() {
            return;
        }
        let face = if mono { Face::Mono } else { self.face };
        let width = self.glyphs_width(text, size, mono);
        let area = Rect::from_min_max(
            baseline - Vec2::new(0.0, size * ASCENT),
            baseline + Vec2::new(width, size * DESCENT),
        );
        self.push(area, Primitive::Text { baseline, text: text.to_owned(), size, face, color });
    }

    fn glyphs_width(&self, text: &str, size: f32, mono: bool) -> f32 {
        let face = if mono { Face::Mono } else { self.face };
        text.chars().map(|c| glyph_width(face, c)).sum::<f32>() * size
    }
}

/// Vertical text metrics, as fractions of the font size.
const CAP_HEIGHT: f32 = 0.71;
const ASCENT: f32 = 0.93;
const DESCENT: f32 = 0.24;
const LINE_HEIGHT: f32 = 1.2;
const SCRIPT_SIZE: f32 = 0.70;
const SUBSCRIPT_DROP: f32 = 0.18;
const SUPERSCRIPT_RISE: f32 = 0.36;

/// Characters of one line that share a size and a baseline.
struct Run {
    text: String,
    x: f32,
    width: f32,
    size: f32,
    /// Baseline shift, positive downward.
    drop: f32,
}

fn unscript(c: char) -> (char, i8) {
    match c {
        '₀'..='₉' => (char::from(b'0' + (c as u32 - '₀' as u32) as u8), -1),
        '₊' => ('+', -1),
        '₋' => ('−', -1),
        '⁰' => ('0', 1),
        '¹' => ('1', 1),
        '²' => ('2', 1),
        '³' => ('3', 1),
        '⁴'..='⁹' => (char::from(b'4' + (c as u32 - '⁴' as u32) as u8), 1),
        '⁺' => ('+', 1),
        '⁻' => ('−', 1),
        _ => (c, 0),
    }
}

/// One line of text. Unicode subscripts and superscripts become smaller, shifted digits, so they
/// do not depend on the font having those characters.
pub struct TextLine {
    runs: Vec<Run>,
    pub width: f32,
    size: f32,
    mono: bool,
}

impl TextLine {
    pub fn new(surface: &dyn Surface, text: &str, size: f32, mono: bool) -> Self {
        let mut pieces: Vec<(String, i8)> = Vec::new();
        for (c, level) in text.chars().map(unscript) {
            match pieces.last_mut() {
                Some((s, l)) if *l == level => s.push(c),
                _ => pieces.push((c.to_string(), level)),
            }
        }
        let mut x = 0.0;
        let runs = pieces
            .into_iter()
            .map(|(text, level)| {
                let (run_size, drop) = match level {
                    -1 => (size * SCRIPT_SIZE, size * SUBSCRIPT_DROP),
                    1 => (size * SCRIPT_SIZE, -size * SUPERSCRIPT_RISE),
                    _ => (size, 0.0),
                };
                let width = surface.glyphs_width(&text, run_size, mono);
                let run = Run { text, x, width, size: run_size, drop };
                x += width;
                run
            })
            .collect();
        Self { runs, width: x, size, mono }
    }

    /// Draw with the left end at `left_middle`, centered vertically on the capital letters.
    pub fn draw(&self, surface: &dyn Surface, left_middle: Pos2, color: Color32) {
        let baseline = left_middle.y + self.size * CAP_HEIGHT * 0.5;
        for run in &self.runs {
            let at = Pos2::new(left_middle.x + run.x, baseline + run.drop);
            surface.glyphs(at, &run.text, run.size, self.mono, color);
        }
    }

    /// Area of each run, for keeping bonds clear of the letters.
    pub fn boxes(&self, left_middle: Pos2, pad: f32) -> Vec<Rect> {
        let baseline = left_middle.y + self.size * CAP_HEIGHT * 0.5;
        self.runs
            .iter()
            .map(|run| {
                let bottom = baseline + run.drop;
                let x = left_middle.x + run.x;
                Rect::from_min_max(
                    Pos2::new(x, bottom - run.size * CAP_HEIGHT),
                    Pos2::new(x + run.width, bottom),
                )
                .expand(pad)
            })
            .collect()
    }
}

/// Draw text, one line per line break, aligned to `pos`.
pub fn draw_text(
    surface: &dyn Surface,
    pos: Pos2,
    align: Align2,
    text: &str,
    size: f32,
    mono: bool,
    color: Color32,
) {
    let lines: Vec<TextLine> = text.lines().map(|l| TextLine::new(surface, l, size, mono)).collect();
    let step = size * LINE_HEIGHT;
    let extra = step * lines.len().saturating_sub(1) as f32;
    let first = match align.y() {
        egui::Align::Min => pos.y + size * (ASCENT - CAP_HEIGHT * 0.5),
        egui::Align::Center => pos.y - extra * 0.5,
        egui::Align::Max => pos.y - extra - size * (DESCENT + CAP_HEIGHT * 0.5),
    };
    for (i, line) in lines.iter().enumerate() {
        let x = match align.x() {
            egui::Align::Min => pos.x,
            egui::Align::Center => pos.x - line.width * 0.5,
            egui::Align::Max => pos.x - line.width,
        };
        line.draw(surface, Pos2::new(x, first + step * i as f32), color);
    }
}

/// Shorten the segment `a`–`b` so that it stays outside the label boxes of its two ends.
/// `None` when nothing remains visible.
pub fn clip_segment(a: Pos2, b: Pos2, at_a: &[Rect], at_b: &[Rect]) -> Option<[Pos2; 2]> {
    let start = at_a.iter().filter_map(|r| crossing(a, b, r)).fold(0.0_f32, |t, c| t.max(c.1));
    let end = at_b.iter().filter_map(|r| crossing(a, b, r)).fold(1.0_f32, |t, c| t.min(c.0));
    (start < end).then(|| [a + (b - a) * start, a + (b - a) * end])
}

/// Range of the segment parameter that lies inside `rect`.
fn crossing(a: Pos2, b: Pos2, rect: &Rect) -> Option<(f32, f32)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    for (p, v, lo, hi) in [(a.x, d.x, rect.min.x, rect.max.x), (a.y, d.y, rect.min.y, rect.max.y)] {
        if v.abs() < 1e-6 {
            if p < lo || p > hi {
                return None;
            }
        } else {
            let (u, w) = ((lo - p) / v, (hi - p) / v);
            t0 = t0.max(u.min(w));
            t1 = t1.min(u.max(w));
        }
    }
    (t0 <= t1).then_some((t0, t1))
}
