//! PNG export: egui shapes the page as on screen and a small rasterizer fills the triangles.

use egui::epaint::{ImageData, Mesh, Primitive as Painted};
use egui::{Color32, ColorImage, Context, LayerId, Pos2, Rect};
use image::{ExtendedColorType, ImageEncoder};

use super::{draw, EMPTY_PAGE, PT_PER_UNIT};
use crate::model::{Page, StructureStyle, PT_PER_INCH};
use crate::scene::unblended;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PngOptions {
    pub dpi: u32,
    pub transparent: bool,
}

impl Default for PngOptions {
    fn default() -> Self {
        Self { dpi: 300, transparent: false }
    }
}

impl PngOptions {
    pub const RESOLUTIONS: [u32; 4] = [150, 300, 600, 1200];
}

const MAX_PIXELS: f32 = 120.0e6;

/// Draw a page into an image with premultiplied alpha.
pub fn render_image(
    page: &Page,
    style: &StructureStyle,
    ball_and_stick: bool,
    options: PngOptions,
) -> Result<ColorImage, String> {
    let scale = options.dpi as f32 * PT_PER_UNIT / PT_PER_INCH;
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 1000.0))),
        max_texture_side: Some(8192),
        ..Default::default()
    };
    input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
    let ctx = Context::default();
    let output = ctx.run(input, |ctx| {
        let painter = ctx.layer_painter(LayerId::background()).with_clip_rect(Rect::EVERYTHING);
        draw(&painter, page, style, ball_and_stick);
    });

    let bounds = output
        .shapes
        .iter()
        .fold(Rect::NOTHING, |all, s| all.union(s.shape.visual_bounding_rect()));
    if !bounds.is_finite() {
        return Err(EMPTY_PAGE.into());
    }
    let frame = bounds.expand(style.margin_px());
    let size = [(frame.width() * scale).ceil(), (frame.height() * scale).ceil()];
    if size[0] * size[1] > MAX_PIXELS {
        return Err(format!(
            "The image would be {} x {} pixels. Choose a lower resolution.",
            size[0], size[1]
        ));
    }

    let atlas = output.textures_delta.set.iter().rev().find_map(|(_, delta)| match &delta.image {
        ImageData::Font(font) if delta.pos.is_none() => {
            Some(ColorImage { size: font.size, pixels: font.srgba_pixels(None).collect() })
        }
        _ => None,
    });
    let atlas = atlas.ok_or("The font texture is not available.")?;

    let background = if options.transparent { Color32::TRANSPARENT } else { Color32::WHITE };
    let mut image = ColorImage::new([size[0] as usize, size[1] as usize], background);
    let origin = [(frame.min.x * scale).floor(), (frame.min.y * scale).floor()];
    for clipped in ctx.tessellate(output.shapes, scale) {
        if let Painted::Mesh(mesh) = clipped.primitive {
            fill_mesh(&mut image, &mesh, &atlas, scale, origin);
        }
    }
    Ok(image)
}

/// Twice the signed area of `a`, `b`, `p`. Swapping `a` and `b` negates it exactly, so triangles
/// that share an edge never both cover a pixel.
fn edge(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    let signed = |a: [f64; 2], b: [f64; 2]| {
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    if (a[0], a[1]) <= (b[0], b[1]) {
        signed(a, b)
    } else {
        -signed(b, a)
    }
}

fn sample(atlas: &ColorImage, u: f64, v: f64) -> [f64; 4] {
    let [w, h] = atlas.size;
    let (x, y) = ((u * w as f64 - 0.5).max(0.0), (v * h as f64 - 0.5).max(0.0));
    let (x0, y0) = ((x as usize).min(w - 1), (y as usize).min(h - 1));
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let mut out = [0.0; 4];
    for (px, py, weight) in [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        for (o, c) in out.iter_mut().zip(atlas.pixels[py * w + px].to_array()) {
            *o += weight * f64::from(c);
        }
    }
    out
}

fn fill_mesh(image: &mut ColorImage, mesh: &Mesh, atlas: &ColorImage, scale: f32, origin: [f32; 2]) {
    let [width, height] = image.size;
    for triangle in mesh.indices.chunks(3) {
        let &[i, j, k] = triangle else { continue };
        let mut v = [i, j, k].map(|n| &mesh.vertices[n as usize]);
        let place = |p: Pos2| {
            [f64::from(p.x * scale - origin[0]), f64::from(p.y * scale - origin[1])]
        };
        let mut p = v.map(|v| place(v.pos));
        let mut area = edge(p[0], p[1], p[2]);
        if area == 0.0 || !area.is_finite() {
            continue;
        }
        if area < 0.0 {
            v.swap(1, 2);
            p.swap(1, 2);
            area = -area;
        }
        let range = |axis: usize, limit: usize| {
            let lo = p.iter().map(|q| q[axis]).fold(f64::MAX, f64::min);
            let hi = p.iter().map(|q| q[axis]).fold(f64::MIN, f64::max);
            (lo - 0.5).ceil().max(0.0) as usize..((hi + 0.5).ceil().max(0.0) as usize).min(limit)
        };
        // Pixels exactly on an edge belong to only one of the two triangles
        let owns = |a: [f64; 2], b: [f64; 2]| b[1] < a[1] || (b[1] == a[1] && b[0] > a[0]);
        let edges = [(p[1], p[2]), (p[2], p[0]), (p[0], p[1])];
        let owned = edges.map(|(a, b)| owns(a, b));
        let textured = v.iter().any(|q| q.uv != v[0].uv);
        let flat = sample(atlas, f64::from(v[0].uv.x), f64::from(v[0].uv.y));
        let colors = v.map(|q| q.color.to_array());
        for y in range(1, height) {
            for x in range(0, width) {
                let at = [x as f64 + 0.5, y as f64 + 0.5];
                let w = edges.map(|(a, b)| edge(a, b, at));
                if (0..3).any(|n| w[n] < 0.0 || (w[n] == 0.0 && !owned[n])) {
                    continue;
                }
                let w = w.map(|e| e / area);
                let mix = |f: &dyn Fn(usize) -> f64| w[0] * f(0) + w[1] * f(1) + w[2] * f(2);
                let texel = if textured {
                    sample(atlas, mix(&|n| f64::from(v[n].uv.x)), mix(&|n| f64::from(v[n].uv.y)))
                } else {
                    flat
                };
                let source: [f64; 4] =
                    std::array::from_fn(|c| mix(&|n| f64::from(colors[n][c])) * texel[c] / 255.0);
                let pixel = &mut image.pixels[y * width + x];
                let keep = 1.0 - source[3] / 255.0;
                let below = pixel.to_array();
                let [r, g, b, a] = std::array::from_fn(|c| {
                    (source[c] + f64::from(below[c]) * keep).round().clamp(0.0, 255.0) as u8
                });
                *pixel = Color32::from_rgba_premultiplied(r, g, b, a);
            }
        }
    }
}

/// Export a page as PNG, with its resolution stored in the file.
pub fn export_png(
    page: &Page,
    style: &StructureStyle,
    ball_and_stick: bool,
    options: PngOptions,
) -> Result<Vec<u8>, String> {
    let image = render_image(page, style, ball_and_stick, options)?;
    let pixels: Vec<u8> = image.pixels.iter().flat_map(|c| unblended(*c)).collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, image.size[0] as u32, image.size[1] as u32, ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;

    // The physical size goes right after the 8-byte signature and the 25-byte header chunk
    let per_meter = (options.dpi as f32 / 0.0254).round() as u32;
    let mut chunk = b"pHYs".to_vec();
    chunk.extend(per_meter.to_be_bytes());
    chunk.extend(per_meter.to_be_bytes());
    chunk.push(1);
    let crc = crc32(&chunk);
    let mut block = 9_u32.to_be_bytes().to_vec();
    block.extend(chunk);
    block.extend(crc.to_be_bytes());
    out.splice(33..33, block);
    Ok(out)
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0_u32, |crc, &byte| {
        (0..8).fold(crc ^ u32::from(byte), |c, _| {
            if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 }
        })
    })
}
