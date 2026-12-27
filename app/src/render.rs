use std::collections::HashSet;

use egui::{Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, Vec2};

use crate::chemistry::{
    find_small_rings, implicit_hydrogens, is_overvalent, is_ring_aromatic, to_subscript,
    to_superscript,
};
use crate::elements::lookup_element;
use crate::model::{
    ArrowKind, Atom, Bond, BondOrder, BondStereo, CarbonLabelMode, ColorScheme, DoubleBondAlign,
    DrawKind, DrawObject, HydrogenPos, ImplicitHMode, Page, RadicalKind, StructureStyle,
    DEFAULT_GRID_SPACING,
};
use crate::templates::ChemTemplate;
use crate::theme::{CanvasColors, ThemePalette};

#[derive(Clone, Copy)]
pub struct ViewTransform {
    pub origin: Pos2,
    pub pan: Vec2,
    pub zoom: f32,
}

impl ViewTransform {
    pub fn world_to_screen(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(
            self.origin.x + self.pan.x + x * self.zoom,
            self.origin.y + self.pan.y + y * self.zoom,
        )
    }

    pub fn screen_to_world(&self, p: Pos2) -> Pos2 {
        Pos2::new(
            (p.x - self.origin.x - self.pan.x) / self.zoom,
            (p.y - self.origin.y - self.pan.y) / self.zoom,
        )
    }
}

pub struct RenderOverlay<'a> {
    pub selected_atoms: &'a HashSet<u64>,
    pub selected_bonds: &'a HashSet<u64>,
    pub selected_draw: &'a HashSet<u64>,
    pub hovered_atom: Option<u64>,
    pub hovered_bond: Option<u64>,
    pub preview_line: Option<(Pos2, Pos2, BondOrder, BondStereo)>,
    pub preview_chain: &'a [(f32, f32)],
    pub preview_template: Option<(&'a ChemTemplate, Pos2)>,
    pub select_rect: Option<Rect>,
    pub lasso_points: &'a [Pos2],
    pub preview_draw: Option<&'a DrawObject>,
    pub show_grid: bool,
    pub ball_and_stick_3d: bool,
}

pub fn render_canvas(
    painter: &Painter,
    canvas_rect: Rect,
    vt: &ViewTransform,
    page: &Page,
    style: &StructureStyle,
    overlay: &RenderOverlay<'_>,
    colors: &CanvasColors,
) {
    // Desk backdrop
    painter.rect_filled(canvas_rect, 0.0, colors.desk_bg);

    // Document sheet centered in world coordinates (0..820 x 0..560)
    let p_tl = vt.world_to_screen(0.0, 0.0);
    let p_br = vt.world_to_screen(820.0, 560.0);
    let sheet = Rect::from_two_pos(p_tl, p_br);

    // Soft multi-layer elevation shadow under paper sheet
    painter.rect_filled(
        sheet.translate(Vec2::new(0.0, 4.0)).expand(2.0),
        5.0,
        Color32::from_rgba_unmultiplied(
            colors.sheet_shadow.r(),
            colors.sheet_shadow.g(),
            colors.sheet_shadow.b(),
            (colors.sheet_shadow.a() as f32 * 0.45) as u8,
        ),
    );
    painter.rect_filled(sheet.translate(Vec2::new(0.0, 2.0)), 4.0, colors.sheet_shadow);
    painter.rect_filled(sheet, 3.0, colors.sheet_bg);
    painter.rect_stroke(sheet, 3.0, Stroke::new(1.0_f32, colors.sheet_border), egui::StrokeKind::Outside);

    // Optional subtle empty-sheet prompt when page has no structures or annotations yet
    if page.atoms.is_empty()
        && page.draw_objects.is_empty()
        && page.arrows.is_empty()
        && page.pluses.is_empty()
        && page.brackets.is_empty()
    {
        let hint_col = Color32::from_rgba_unmultiplied(
            colors.ink.r(),
            colors.ink.g(),
            colors.ink.b(),
            92,
        );
        painter.text(
            sheet.center() + Vec2::new(0.0, -10.0),
            Align2::CENTER_CENTER,
            "Blank Canvas — Click to draw bonds or choose a template on the right",
            FontId::proportional((14.0 * vt.zoom).clamp(11.0, 18.0)),
            hint_col,
        );
        painter.text(
            sheet.center() + Vec2::new(0.0, 14.0),
            Align2::CENTER_CENTER,
            "Open a file (Ctrl+O)  ·  Import SMILES / MOL  ·  or load a sample from File > Load Sample Molecule",
            FontId::proportional((11.5 * vt.zoom).clamp(9.5, 14.0)),
            Color32::from_rgba_unmultiplied(colors.ink.r(), colors.ink.g(), colors.ink.b(), 72),
        );
    }

    // Optional snap grid
    if overlay.show_grid {
        let step = DEFAULT_GRID_SPACING;
        let dot_color = colors.grid_dot;
        let mut x = step;
        while x < 820.0 {
            let mut y = step;
            while y < 560.0 {
                let sp = vt.world_to_screen(x, y);
                if canvas_rect.contains(sp) {
                    painter.circle_filled(sp, (1.1 * vt.zoom).clamp(0.8, 2.0), dot_color);
                }
                y += step;
            }
            x += step;
        }
    }

    // 1. Draw-mode objects (behind structures if filled, or neatly layered)
    for obj in &page.draw_objects {
        let is_sel = overlay.selected_draw.contains(&obj.id);
        draw_vector_object(painter, vt, obj, is_sel, colors);
    }

    // 2. Polymer brackets
    for br in &page.brackets {
        let a = vt.world_to_screen(br.x1.min(br.x2), br.y1.min(br.y2));
        let b = vt.world_to_screen(br.x1.max(br.x2), br.y1.max(br.y2));
        let lip = 10.0 * vt.zoom;
        let stroke = Stroke::new((1.8 * vt.zoom).max(1.0), colors.ink);
        // Left bracket [
        painter.line_segment([Pos2::new(a.x + lip, a.y), a], stroke);
        painter.line_segment([a, Pos2::new(a.x, b.y)], stroke);
        painter.line_segment([Pos2::new(a.x, b.y), Pos2::new(a.x + lip, b.y)], stroke);
        // Right bracket ]
        painter.line_segment([Pos2::new(b.x - lip, a.y), Pos2::new(b.x, a.y)], stroke);
        painter.line_segment([Pos2::new(b.x, a.y), b], stroke);
        painter.line_segment([b, Pos2::new(b.x - lip, b.y)], stroke);
        if !br.subscript.is_empty() {
            painter.text(
                Pos2::new(b.x + 5.0 * vt.zoom, b.y + 2.0 * vt.zoom),
                Align2::LEFT_CENTER,
                &br.subscript,
                FontId::proportional((12.0 * vt.zoom).max(8.0)),
                colors.ink,
            );
        }
    }

    // 3. Reaction Plus signs
    for pl in &page.pluses {
        let c = vt.world_to_screen(pl.x, pl.y);
        let r = 9.0 * vt.zoom;
        let stroke = Stroke::new((2.0 * vt.zoom).max(1.2), colors.ink);
        painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
        painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], stroke);
    }

    // 4. Reaction Arrows
    for arr in &page.arrows {
        draw_reaction_arrow(painter, vt, arr, colors);
    }

    // 5. Find rings for double-bond inward alignment and aromatic circles
    let rings = find_small_rings(page);
    let ring_centers: Vec<(Vec<u64>, Pos2)> = rings
        .iter()
        .filter_map(|r| {
            let mut sx = 0.0;
            let mut sy = 0.0;
            let mut n = 0.0;
            for &aid in r {
                if let Some(a) = page.find_atom(aid) {
                    sx += a.x;
                    sy += a.y;
                    n += 1.0;
                }
            }
            if n > 0.0 {
                Some((r.clone(), Pos2::new(sx / n, sy / n)))
            } else {
                None
            }
        })
        .collect();

    // Draw aromatic circles if style.show_aromatic_circles is enabled or ring has explicit Aromatic bonds
    for (ring, center_w) in &ring_centers {
        let has_arom_bond = (0..ring.len()).all(|i| {
            let u = ring[i];
            let v = ring[(i + 1) % ring.len()];
            page.bonds.iter().any(|bd| {
                ((bd.a == u && bd.b == v) || (bd.a == v && bd.b == u))
                    && bd.order == BondOrder::Aromatic
            })
        });
        if has_arom_bond || (style.show_aromatic_circles && is_ring_aromatic(page, ring)) {
            let sc = vt.world_to_screen(center_w.x, center_w.y);
            // Average distance to ring vertices
            let avg_r = ring
                .iter()
                .filter_map(|&id| page.find_atom(id))
                .map(|a| ((a.x - center_w.x).powi(2) + (a.y - center_w.y).powi(2)).sqrt())
                .sum::<f32>()
                / (ring.len().max(1) as f32);
            let rad = avg_r * 0.62 * vt.zoom;
            let ring_col = match style.color_scheme {
                ColorScheme::Shapely => colors.shapely,
                _ => colors.ink,
            };
            painter.circle_stroke(
                sc,
                rad,
                Stroke::new((style.wireframe_width_px() * 0.85 * vt.zoom).max(1.0), ring_col),
            );
        }
    }

    // Check if any atoms have 3D Z depth
    let has_3d_depth = page.atoms.iter().any(|a| a.z.abs() > 0.5);

    // 6. Depth-sorted Bonds
    let mut bond_order_indices: Vec<(usize, f32)> = page
        .bonds
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let z1 = page.find_atom(b.a).map(|a| a.z).unwrap_or(0.0);
            let z2 = page.find_atom(b.b).map(|a| a.z).unwrap_or(0.0);
            (i, (z1 + z2) * 0.5)
        })
        .collect();
    if has_3d_depth {
        bond_order_indices.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    }

    for (bi, avg_z) in bond_order_indices {
        let bond = &page.bonds[bi];
        let (Some(a1), Some(a2)) = (page.find_atom(bond.a), page.find_atom(bond.b)) else {
            continue;
        };
        let is_sel = overlay.selected_bonds.contains(&bond.id)
            || (overlay.selected_atoms.contains(&bond.a) && overlay.selected_atoms.contains(&bond.b));
        let is_hov = overlay.hovered_bond == Some(bond.id);

        // If show_aromatic_circles is on and this bond is part of an aromatic ring, draw single ring frame
        let suppress_kekule_double = style.show_aromatic_circles
            && bond.order == BondOrder::Double
            && ring_centers.iter().any(|(r, _)| {
                is_ring_aromatic(page, r) && r.contains(&bond.a) && r.contains(&bond.b)
            });

        draw_bond(
            painter,
            vt,
            bond,
            a1,
            a2,
            style,
            &ring_centers,
            is_sel,
            is_hov,
            suppress_kekule_double,
            if has_3d_depth { Some(avg_z) } else { None },
            colors,
        );
    }

    // 7. Depth-sorted Atoms
    let mut atom_indices: Vec<(usize, f32)> = page
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| (i, a.z))
        .collect();
    if has_3d_depth {
        atom_indices.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    }

    for (ai, _) in atom_indices {
        let atom = &page.atoms[ai];
        let is_sel = overlay.selected_atoms.contains(&atom.id);
        let is_hov = overlay.hovered_atom == Some(atom.id);
        draw_atom(
            painter,
            vt,
            page,
            atom,
            style,
            is_sel,
            is_hov,
            overlay.ball_and_stick_3d && has_3d_depth,
            colors,
        );
    }

    // 8. Interactive Overlays (Ghost bond, Chain preview, Template ghost, Selection box, Lasso)
    if let Some((p1, p2, order, stereo)) = overlay.preview_line {
        let s1 = vt.world_to_screen(p1.x, p1.y);
        let s2 = vt.world_to_screen(p2.x, p2.y);
        let ghost_col = colors.ghost;
        let ghost_stroke = Stroke::new((style.wireframe_width_px() * vt.zoom).max(1.5), ghost_col);
        match (order, stereo) {
            (_, BondStereo::UpWedge) => draw_wedge_screen(painter, s1, s2, style.wedge_end_half_width_px() * vt.zoom, ghost_col),
            (_, BondStereo::DownHash) => draw_hash_screen(painter, s1, s2, style.wedge_end_half_width_px() * vt.zoom, style.hash_spacing_px() * vt.zoom, ghost_stroke),
            (BondOrder::Double, _) => {
                let d = (s2 - s1).normalized();
                let n = Vec2::new(-d.y, d.x) * (style.double_bond_spacing_px() * 0.5 * vt.zoom);
                painter.line_segment([s1 + n, s2 + n], ghost_stroke);
                painter.line_segment([s1 - n, s2 - n], ghost_stroke);
            }
            (BondOrder::Triple, _) => {
                let d = (s2 - s1).normalized();
                let n = Vec2::new(-d.y, d.x) * (style.double_bond_spacing_px() * 0.8 * vt.zoom);
                painter.line_segment([s1, s2], ghost_stroke);
                painter.line_segment([s1 + n, s2 + n], ghost_stroke);
                painter.line_segment([s1 - n, s2 - n], ghost_stroke);
            }
            _ => {
                painter.line_segment([s1, s2], ghost_stroke);
            }
        }
        painter.circle_filled(s2, 3.5 * vt.zoom, ghost_col);
    }

    if overlay.preview_chain.len() >= 2 {
        let col = colors.ghost;
        let stroke = Stroke::new((2.0 * vt.zoom).max(1.4), col);
        for w in overlay.preview_chain.windows(2) {
            let a = vt.world_to_screen(w[0].0, w[0].1);
            let b = vt.world_to_screen(w[1].0, w[1].1);
            painter.line_segment([a, b], stroke);
        }
        if let Some(&(lx, ly)) = overlay.preview_chain.last() {
            let sp = vt.world_to_screen(lx, ly);
            painter.rect_filled(
                Rect::from_center_size(sp + Vec2::new(22.0, -14.0), Vec2::new(34.0, 18.0)),
                3.0,
                colors.chain_badge_bg,
            );
            painter.text(
                sp + Vec2::new(22.0, -14.0),
                Align2::CENTER_CENTER,
                format!("C{}", overlay.preview_chain.len()),
                FontId::proportional(12.0),
                colors.chain_badge_fg,
            );
        }
    }

    if let Some((tpl, pos_w)) = overlay.preview_template {
        let col = colors.template_ghost;
        let stroke = Stroke::new((1.8 * vt.zoom).max(1.2), col);
        let bl = style.bond_length_px();
        for tb in &tpl.bonds {
            let ta = &tpl.atoms[tb.a];
            let tb_at = &tpl.atoms[tb.b];
            let s1 = vt.world_to_screen(pos_w.x + ta.x * bl, pos_w.y + ta.y * bl);
            let s2 = vt.world_to_screen(pos_w.x + tb_at.x * bl, pos_w.y + tb_at.y * bl);
            painter.line_segment([s1, s2], stroke);
            if tb.order == BondOrder::Double {
                let d = (s2 - s1).normalized();
                let n = Vec2::new(-d.y, d.x) * (4.0 * vt.zoom);
                painter.line_segment([s1 + n, s2 + n], stroke);
            }
        }
    }

    if let Some(obj) = overlay.preview_draw {
        draw_vector_object(painter, vt, obj, true, colors);
    }

    if let Some(r) = overlay.select_rect {
        painter.rect_filled(r, 0.0, colors.select_rect_fill);
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0_f32, colors.select_rect_stroke),
            egui::StrokeKind::Inside,
        );
    }

    if overlay.lasso_points.len() >= 2 {
        let stroke = Stroke::new(1.4_f32, colors.select_rect_stroke);
        for w in overlay.lasso_points.windows(2) {
            painter.line_segment([w[0], w[1]], stroke);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bond(
    painter: &Painter,
    vt: &ViewTransform,
    bond: &Bond,
    a1: &Atom,
    a2: &Atom,
    style: &StructureStyle,
    ring_centers: &[(Vec<u64>, Pos2)],
    selected: bool,
    hovered: bool,
    suppress_kekule_double: bool,
    depth_z: Option<f32>,
    colors: &CanvasColors,
) {
    let p1 = vt.world_to_screen(a1.x, a1.y);
    let p2 = vt.world_to_screen(a2.x, a2.y);
    let delta = p2 - p1;
    let len = delta.length();
    if len < 0.5 {
        return;
    }
    let dir = delta / len;
    let norm = Vec2::new(-dir.y, dir.x);

    // Selection/hover halo behind bond
    if selected || hovered {
        let halo = if selected {
            colors.selection_halo
        } else {
            colors.hover_halo
        };
        painter.line_segment([p1, p2], Stroke::new((9.0 * vt.zoom).max(6.0), halo));
    }

    // Subtle 3D depth shading or ColorScheme tint
    let base_col = if let Some([r, g, b]) = bond.color_override {
        Color32::from_rgb(r, g, b)
    } else if style.color_scheme == ColorScheme::Shapely {
        if let Some(z) = depth_z {
            let k = (1.0 + z * 0.004).clamp(0.65, 1.25);
            Color32::from_rgb(
                ((colors.shapely.r() as f32) * k).min(245.0) as u8,
                ((colors.shapely.g() as f32) * k).min(245.0) as u8,
                ((colors.shapely.b() as f32) * k).min(245.0) as u8,
            )
        } else {
            colors.shapely
        }
    } else if let Some(z) = depth_z {
        if colors.is_dark_sheet {
            let k = (1.0 + z * 0.005).clamp(0.55, 1.15);
            Color32::from_rgb(
                ((colors.ink.r() as f32) * k).min(255.0) as u8,
                ((colors.ink.g() as f32) * k).min(255.0) as u8,
                ((colors.ink.b() as f32) * k).min(255.0) as u8,
            )
        } else {
            let shade = (45.0 - z * 0.65).clamp(12.0, 145.0) as u8;
            Color32::from_rgb(shade, shade, shade + 6)
        }
    } else {
        colors.ink
    };

    let width = (style.wireframe_width_px() * vt.zoom).max(0.8);
    let stroke = Stroke::new(width, base_col);

    // Stereo bonds override single-bond appearance (wedge end = 1.5 * bold_bond_width)
    if bond.order == BondOrder::Single {
        let wedge_hw = style.wedge_end_half_width_px() * vt.zoom;
        match bond.stereo {
            BondStereo::UpWedge => {
                draw_wedge_screen(painter, p1, p2, wedge_hw, base_col);
                return;
            }
            BondStereo::DownHash => {
                draw_hash_screen(painter, p1, p2, wedge_hw, style.hash_spacing_px() * vt.zoom, stroke);
                return;
            }
            BondStereo::UndefinedWavy => {
                draw_wavy_screen(painter, p1, p2, 3.5 * vt.zoom, stroke);
                return;
            }
            BondStereo::None => {}
        }
    }

    let eff_order = if suppress_kekule_double {
        BondOrder::Single
    } else {
        bond.order
    };

    match eff_order {
        BondOrder::Single | BondOrder::Aromatic => {
            painter.line_segment([p1, p2], stroke);
        }
        BondOrder::Coordinating => {
            painter.line_segment([p1, p2], stroke);
            let head = 8.0 * vt.zoom;
            let tip = p2 - dir * (6.0 * vt.zoom);
            painter.line_segment([tip, tip - dir * head + norm * (head * 0.45)], stroke);
            painter.line_segment([tip, tip - dir * head - norm * (head * 0.45)], stroke);
        }
        BondOrder::Double => {
            let sep = style.double_bond_spacing_px() * vt.zoom;
            // Determine if this bond belongs to a ring -> draw secondary line inside the ring
            let ring_side: Option<f32> = match bond.align {
                DoubleBondAlign::Symmetric => None,
                DoubleBondAlign::AsymmLeft => Some(1.0),
                DoubleBondAlign::AsymmRight => Some(-1.0),
                DoubleBondAlign::Auto => {
                    ring_centers
                        .iter()
                        .find(|(r, _)| r.contains(&bond.a) && r.contains(&bond.b))
                        .map(|(_, rc)| {
                            let rcs = vt.world_to_screen(rc.x, rc.y);
                            let mid = p1 + delta * 0.5;
                            let to_c = rcs - mid;
                            if to_c.dot(norm) >= 0.0 {
                                1.0
                            } else {
                                -1.0
                            }
                        })
                }
            };

            if let Some(side) = ring_side {
                painter.line_segment([p1, p2], stroke);
                let inset = (len * 0.14).min(8.0 * vt.zoom);
                let off = norm * (sep * side);
                painter.line_segment([p1 + dir * inset + off, p2 - dir * inset + off], stroke);
            } else {
                let half = norm * (sep * 0.46);
                painter.line_segment([p1 + half, p2 + half], stroke);
                painter.line_segment([p1 - half, p2 - half], stroke);
            }
        }
        BondOrder::Triple => {
            let sep = style.double_bond_spacing_px() * 0.85 * vt.zoom;
            let off = norm * sep;
            let inset = (len * 0.08).min(5.0 * vt.zoom);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p1 + dir * inset + off, p2 - dir * inset + off], stroke);
            painter.line_segment([p1 + dir * inset - off, p2 - dir * inset - off], stroke);
        }
    }
}

fn draw_wedge_screen(painter: &Painter, p1: Pos2, p2: Pos2, half_w: f32, color: Color32) {
    let d = p2 - p1;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let n = Vec2::new(-dir.y, dir.x) * half_w;
    painter.add(egui::Shape::convex_polygon(
        vec![p1, p2 + n, p2 - n],
        color,
        Stroke::NONE,
    ));
}

fn draw_hash_screen(
    painter: &Painter,
    p1: Pos2,
    p2: Pos2,
    half_w: f32,
    hash_spacing: f32,
    stroke: Stroke,
) {
    let d = p2 - p1;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let n = Vec2::new(-dir.y, dir.x);
    let steps = ((len / hash_spacing.max(2.0)).round() as usize).clamp(3, 18);
    for i in 1..=steps {
        let t = (i as f32) / (steps as f32);
        let c = p1 + d * t;
        let hw = half_w * t;
        painter.line_segment([c - n * hw, c + n * hw], stroke);
    }
}

fn draw_wavy_screen(painter: &Painter, p1: Pos2, p2: Pos2, amp: f32, stroke: Stroke) {
    let d = p2 - p1;
    let len = d.length();
    if len < 1.0 {
        return;
    }
    let dir = d / len;
    let n = Vec2::new(-dir.y, dir.x);
    let segs = 14;
    let mut prev = p1;
    for i in 1..=segs {
        let t = (i as f32) / (segs as f32);
        let wave = (t * std::f32::consts::TAU * 3.0).sin() * amp;
        let pt = p1 + d * t + n * wave;
        painter.line_segment([prev, pt], stroke);
        prev = pt;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_atom(
    painter: &Painter,
    vt: &ViewTransform,
    page: &Page,
    atom: &Atom,
    style: &StructureStyle,
    selected: bool,
    hovered: bool,
    ball_and_stick: bool,
    colors: &CanvasColors,
) {
    let pos = vt.world_to_screen(atom.x, atom.y);
    let nbs = page.neighbors(atom.id);
    let deg = nbs.len();

    // Selection / hover circle
    if selected || hovered {
        let col = if selected {
            colors.selection_halo
        } else {
            colors.hover_halo
        };
        painter.circle_filled(pos, (10.5 * vt.zoom).clamp(6.0, 18.0), col);
    }

    let atom_color = if let Some([r, g, b]) = atom.color_override {
        Color32::from_rgb(r, g, b)
    } else {
        match style.color_scheme {
            ColorScheme::Monochrome => colors.ink,
            ColorScheme::Cpk => lookup_element(&atom.element)
                .map(|e| e.color_for_bg(colors.is_dark_sheet, colors.ink))
                .unwrap_or(colors.ink),
            ColorScheme::Shapely => {
                if colors.is_dark_sheet {
                    colors.shapely
                } else {
                    match atom.element.as_str() {
                        "C" | "H" => Color32::from_rgb(108, 36, 168),
                        "O" | "N" => Color32::from_rgb(126, 34, 206),
                        _ => Color32::from_rgb(91, 33, 182),
                    }
                }
            }
        }
    };

    // 3D Ball-and-Stick mode renders shaded spheres
    if ball_and_stick {
        let rad = match atom.element.as_str() {
            "H" => 6.0,
            "C" => 8.5,
            "N" | "O" | "F" => 8.2,
            _ => 10.0,
        } * vt.zoom;
        painter.circle_filled(pos, rad, atom_color);
        painter.circle_filled(
            pos + Vec2::new(-rad * 0.28, -rad * 0.28),
            rad * 0.32,
            Color32::from_rgba_unmultiplied(255, 255, 255, 130),
        );
        painter.circle_stroke(pos, rad, Stroke::new(0.8_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 90)));
        return;
    }

    // Determine whether to display atom text based on CarbonLabelMode & ImplicitHMode
    let is_carbon = atom.element == "C" && atom.custom_label.is_none();
    let show_label = if !is_carbon
        || atom.charge != 0
        || atom.isotope.is_some()
        || atom.radical != RadicalKind::None
        || deg == 0
    {
        true
    } else {
        match style.carbon_label_mode {
            CarbonLabelMode::All => true,
            CarbonLabelMode::Terminal => deg == 1,
            CarbonLabelMode::Off => false,
        }
    };

    let raw_ih = implicit_hydrogens(page, atom);
    let shown_ih = match style.implicit_h_mode {
        ImplicitHMode::Off => 0,
        ImplicitHMode::Hetero => {
            if is_carbon {
                0
            } else {
                raw_ih
            }
        }
        ImplicitHMode::HeteroAndTerminal => {
            if !is_carbon || deg <= 1 {
                raw_ih
            } else {
                0
            }
        }
        ImplicitHMode::All => raw_ih,
    };

    let overvalent = style.error_highlighting && is_overvalent(page, atom);
    if overvalent {
        painter.circle_filled(
            pos,
            (11.0 * vt.zoom).clamp(7.0, 20.0),
            Color32::from_rgba_unmultiplied(235, 45, 45, 52),
        );
    }

    if show_label {
        let ih = shown_ih;
        // Determine left vs right hydrogen placement for natural look (e.g., H3C— vs —CH3)
        let h_left = match atom.h_pos {
            HydrogenPos::Left => true,
            HydrogenPos::Right | HydrogenPos::Top | HydrogenPos::Bottom => false,
            HydrogenPos::Auto => {
                if deg == 1 {
                    if let Some(nb) = page.find_atom(nbs[0].0) {
                        nb.x > atom.x + 4.0
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
        };

        let mut text = String::new();
        if let Some(iso) = atom.isotope {
            text.push_str(&to_superscript(&iso.to_string()));
        }
        if let Some(ref custom) = atom.custom_label {
            text.push_str(custom);
        } else if ih > 0 && h_left {
            text.push('H');
            if ih > 1 {
                text.push_str(&to_subscript(ih as usize));
            }
            text.push_str(&atom.element);
        } else {
            text.push_str(&atom.element);
            if ih > 0 {
                text.push('H');
                if ih > 1 {
                    text.push_str(&to_subscript(ih as usize));
                }
            }
        }

        if atom.charge != 0 {
            let chg_s = if atom.charge == 1 {
                "+".to_string()
            } else if atom.charge == -1 {
                "-".to_string()
            } else if atom.charge > 1 {
                format!("{}+", atom.charge)
            } else {
                format!("{}-", -atom.charge)
            };
            text.push_str(&to_superscript(&chg_s));
        }

        match atom.radical {
            RadicalKind::None => {}
            RadicalKind::Monoradical => text.push('•'),
            RadicalKind::SingletBiradical => text.push(':'),
            RadicalKind::TripletBiradical => text.push_str("••"),
            RadicalKind::RadicalCation => text.push_str("•+"),
            RadicalKind::RadicalAnion => text.push_str("•-"),
        }

        let fsize = (style.font_size_px() * vt.zoom).clamp(8.0, 42.0);
        let font = if style.atom_font.is_monospace() {
            FontId::monospace(fsize)
        } else {
            FontId::proportional(fsize)
        };
        let sym_only = atom.custom_label.as_deref().unwrap_or(&atom.element);
        let sym_w = painter
            .layout_no_wrap(sym_only.to_string(), font.clone(), atom_color)
            .size()
            .x;
        let galley = painter.layout_no_wrap(text.clone(), font.clone(), atom_color);
        let gsize = galley.size();

        // Anchor the primary atom symbol right on the bond vertex so H3C— and —CH3 align perfectly!
        let anchor_offset_x = if atom.custom_label.is_none() && ih > 0 && atom.charge == 0 && atom.isotope.is_none() {
            if h_left {
                -(gsize.x - sym_w) * 0.5
            } else {
                (gsize.x - sym_w) * 0.5
            }
        } else {
            0.0
        };
        let label_center = Pos2::new(pos.x + anchor_offset_x, pos.y);

        let pad = Vec2::new(2.5 * vt.zoom, 1.0 * vt.zoom);
        let bg_rect = Rect::from_center_size(label_center, gsize + pad * 2.0);
        painter.rect_filled(bg_rect, 3.0 * vt.zoom, colors.sheet_bg);
        painter.galley(label_center - gsize * 0.5, galley, atom_color);

        // Valence error highlighting (red box + underline)
        if overvalent {
            painter.rect_stroke(
                bg_rect.expand(1.5),
                3.0,
                Stroke::new(1.4_f32, colors.error),
                egui::StrokeKind::Outside,
            );
        }
    } else if overvalent {
        painter.circle_stroke(pos, 7.0 * vt.zoom, Stroke::new(1.8_f32, colors.error));
    }

    // Atom Numbering badge
    if style.show_atom_numbers {
        if let Some(num) = atom.atom_number {
            let lbl = style.numbering_style.format(num);
            painter.text(
                pos + Vec2::new(9.0 * vt.zoom, -10.0 * vt.zoom),
                Align2::LEFT_CENTER,
                lbl,
                FontId::proportional((10.0 * vt.zoom).clamp(7.0, 22.0)),
                colors.atom_number,
            );
        }
    }

    // Reaction Atom-Atom Mapping number (:1, :2)
    if let Some(map_n) = atom.map_number {
        painter.text(
            pos + Vec2::new(-10.0 * vt.zoom, -10.0 * vt.zoom),
            Align2::RIGHT_CENTER,
            format!(":{}", map_n),
            FontId::proportional((10.0 * vt.zoom).clamp(7.0, 20.0)),
            colors.atom_map,
        );
    }

    // Stereo descriptor (R)/(S)
    if style.show_stereo_descriptors {
        if let Some(ref sd) = atom.stereo_descriptor {
            painter.text(
                pos + Vec2::new(10.0 * vt.zoom, 10.0 * vt.zoom),
                Align2::LEFT_CENTER,
                sd,
                FontId::proportional((10.5 * vt.zoom).clamp(7.5, 22.0)),
                colors.stereo_desc,
            );
        }
    }
}

fn draw_reaction_arrow(
    painter: &Painter,
    vt: &ViewTransform,
    arr: &crate::model::ReactionArrow,
    colors: &CanvasColors,
) {
    let p1 = vt.world_to_screen(arr.x1, arr.y1);
    let p2 = vt.world_to_screen(arr.x2, arr.y2);
    let d = p2 - p1;
    let len = d.length().max(1.0);
    let dir = d / len;
    let norm = Vec2::new(-dir.y, dir.x);
    let stroke = Stroke::new((1.8 * vt.zoom).max(1.1), colors.ink);
    let head = 9.0 * vt.zoom;

    match arr.kind {
        ArrowKind::Forward => {
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p2 - dir * head + norm * (head * 0.4)], stroke);
            painter.line_segment([p2, p2 - dir * head - norm * (head * 0.4)], stroke);
        }
        ArrowKind::Resonance => {
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p2 - dir * head + norm * (head * 0.4)], stroke);
            painter.line_segment([p2, p2 - dir * head - norm * (head * 0.4)], stroke);
            painter.line_segment([p1, p1 + dir * head + norm * (head * 0.4)], stroke);
            painter.line_segment([p1, p1 + dir * head - norm * (head * 0.4)], stroke);
        }
        ArrowKind::Equilibrium => {
            let off = norm * (3.0 * vt.zoom);
            painter.line_segment([p1 - off, p2 - off], stroke);
            painter.line_segment([p2 - off, p2 - off - dir * head - norm * (head * 0.45)], stroke);
            painter.line_segment([p1 + off, p2 + off], stroke);
            painter.line_segment([p1 + off, p1 + off + dir * head + norm * (head * 0.45)], stroke);
        }
        ArrowKind::Retrosynthesis => {
            let off = norm * (3.0 * vt.zoom);
            painter.line_segment([p1 - off, p2 - dir * (head * 0.5) - off], stroke);
            painter.line_segment([p1 + off, p2 - dir * (head * 0.5) + off], stroke);
            painter.line_segment([p2, p2 - dir * (head * 1.1) + norm * (head * 0.65)], stroke);
            painter.line_segment([p2, p2 - dir * (head * 1.1) - norm * (head * 0.65)], stroke);
        }
    }

    let mid = p1 + d * 0.5;
    let font = FontId::proportional((11.5 * vt.zoom).max(8.0));
    if !arr.above_text.is_empty() {
        painter.text(
            mid - norm * (12.0 * vt.zoom),
            Align2::CENTER_CENTER,
            &arr.above_text,
            font.clone(),
            colors.ink,
        );
    }
    if !arr.below_text.is_empty() {
        painter.text(
            mid + norm * (12.0 * vt.zoom),
            Align2::CENTER_CENTER,
            &arr.below_text,
            font,
            colors.ink,
        );
    }
}

fn draw_vector_object(
    painter: &Painter,
    vt: &ViewTransform,
    obj: &DrawObject,
    selected: bool,
    colors: &CanvasColors,
) {
    let p1 = vt.world_to_screen(obj.x1, obj.y1);
    let p2 = vt.world_to_screen(obj.x2, obj.y2);
    let mut col = Color32::from_rgba_unmultiplied(obj.stroke[0], obj.stroke[1], obj.stroke[2], obj.stroke[3]);
    // Invert near-black default strokes automatically on dark canvas so annotations remain visible
    if colors.is_dark_sheet && obj.stroke[0] < 45 && obj.stroke[1] < 45 && obj.stroke[2] < 45 {
        col = colors.ink;
    }
    let stroke = Stroke::new((obj.stroke_width * vt.zoom).max(1.0), col);
    let fill = obj
        .fill
        .map(|f| Color32::from_rgba_unmultiplied(f[0], f[1], f[2], f[3]));

    let rect = Rect::from_two_pos(p1, p2);
    match obj.kind {
        DrawKind::Line => {
            painter.line_segment([p1, p2], stroke);
        }
        DrawKind::Arrow => {
            painter.line_segment([p1, p2], stroke);
            let d = p2 - p1;
            let len = d.length().max(1.0);
            let dir = d / len;
            let norm = Vec2::new(-dir.y, dir.x);
            let h = 9.0 * vt.zoom;
            painter.line_segment([p2, p2 - dir * h + norm * (h * 0.45)], stroke);
            painter.line_segment([p2, p2 - dir * h - norm * (h * 0.45)], stroke);
        }
        DrawKind::Rectangle => {
            if let Some(fc) = fill {
                painter.rect_filled(rect, 0.0, fc);
            }
            painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Middle);
        }
        DrawKind::RoundedRect => {
            let r = CornerRadius::same((10.0 * vt.zoom) as u8);
            if let Some(fc) = fill {
                painter.rect_filled(rect, r, fc);
            }
            painter.rect_stroke(rect, r, stroke, egui::StrokeKind::Middle);
        }
        DrawKind::Ellipse => {
            let center = rect.center();
            let rx = (rect.width() * 0.5).max(1.0);
            let ry = (rect.height() * 0.5).max(1.0);
            let pts: Vec<Pos2> = (0..40)
                .map(|i| {
                    let a = (i as f32) * std::f32::consts::TAU / 40.0;
                    Pos2::new(center.x + rx * a.cos(), center.y + ry * a.sin())
                })
                .collect();
            if let Some(fc) = fill {
                painter.add(egui::Shape::convex_polygon(pts.clone(), fc, Stroke::NONE));
            }
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
        DrawKind::Text => {
            painter.text(
                p1,
                Align2::LEFT_TOP,
                &obj.text,
                FontId::proportional((obj.font_size * vt.zoom).max(8.0)),
                col,
            );
        }
        DrawKind::BracketBox => {
            let lip = 10.0 * vt.zoom;
            painter.line_segment([Pos2::new(rect.left() + lip, rect.top()), rect.left_top()], stroke);
            painter.line_segment([rect.left_top(), rect.left_bottom()], stroke);
            painter.line_segment([rect.left_bottom(), Pos2::new(rect.left() + lip, rect.bottom())], stroke);
            painter.line_segment([Pos2::new(rect.right() - lip, rect.top()), rect.right_top()], stroke);
            painter.line_segment([rect.right_top(), rect.right_bottom()], stroke);
            painter.line_segment([rect.right_bottom(), Pos2::new(rect.right() - lip, rect.bottom())], stroke);
        }
    }

    if selected {
        let sel_r = rect.expand(3.0);
        painter.rect_stroke(
            sel_r,
            1.0,
            Stroke::new(1.0_f32, Color32::from_rgb(48, 114, 210)),
            egui::StrokeKind::Outside,
        );
    }
}

/// Build a rich, balanced reference molecule showcasing every StructureStyle metric:
/// aromatic/Kekule benzene ring, phenol HO-, chiral solid UpWedge (H2N-), chiral hashed DownHash (-CH3),
/// and exocyclic carbonyl C=O + carboxylic -OH. Every bond has exact length `bond_length_px` and 120 deg angles.
pub fn build_style_preview_molecule(bond_length_px: f32) -> Page {
    let l = bond_length_px.max(12.0);
    let s3 = 0.866_025_4 * l;
    let mut page = Page::new("Style Preview");

    // Flat-top benzene ring centered at (-1.8 L, 0)
    let b0 = page.add_atom("C", -0.8 * l, 0.0);
    let b1 = page.add_atom("C", -1.3 * l, s3);
    let b2 = page.add_atom("C", -2.3 * l, s3);
    let b3 = page.add_atom("C", -2.8 * l, 0.0);
    let b4 = page.add_atom("C", -2.3 * l, -s3);
    let b5 = page.add_atom("C", -1.3 * l, -s3);

    page.add_bond(b0, b1, BondOrder::Double);
    page.add_bond(b1, b2, BondOrder::Single);
    page.add_bond(b2, b3, BondOrder::Double);
    page.add_bond(b3, b4, BondOrder::Single);
    page.add_bond(b4, b5, BondOrder::Double);
    page.add_bond(b5, b0, BondOrder::Single);

    // Left phenol -OH
    let a_oh_left = page.add_atom("O", -3.8 * l, 0.0);
    page.add_bond(b3, a_oh_left, BondOrder::Single);

    // Chiral side chain to the right of b0
    let c_alpha = page.add_atom("C", 0.2 * l, 0.0);
    page.add_bond(b0, c_alpha, BondOrder::Single);

    // Solid UpWedge to H2N- (left-aligned H so it has generous clearance from C=O)
    let n_amine = page.add_atom("N", 0.7 * l, -s3);
    if let Some(a) = page.find_atom_mut(n_amine) {
        a.h_pos = HydrogenPos::Left;
    }
    if let Some(bid) = page.add_bond(c_alpha, n_amine, BondOrder::Single) {
        if let Some(bd) = page.bonds.iter_mut().find(|b| b.id == bid) {
            bd.stereo = BondStereo::UpWedge;
        }
    }

    // Continue chain down-right -> right
    let c_beta = page.add_atom("C", 0.7 * l, s3);
    page.add_bond(c_alpha, c_beta, BondOrder::Single);

    let c_gamma = page.add_atom("C", 1.7 * l, s3);
    page.add_bond(c_beta, c_gamma, BondOrder::Single);

    // Hashed DownHash to terminal methyl CH3
    let c_methyl = page.add_atom("C", 2.2 * l, 2.0 * s3);
    if let Some(bid) = page.add_bond(c_gamma, c_methyl, BondOrder::Single) {
        if let Some(bd) = page.bonds.iter_mut().find(|b| b.id == bid) {
            bd.stereo = BondStereo::DownHash;
        }
    }

    // Carboxylic acid group (-C(=O)OH)
    let c_carb = page.add_atom("C", 2.2 * l, 0.0);
    page.add_bond(c_gamma, c_carb, BondOrder::Single);

    let o_carbonyl = page.add_atom("O", 1.7 * l, -s3);
    page.add_bond(c_carb, o_carbonyl, BondOrder::Double);

    let o_hydroxyl = page.add_atom("O", 3.2 * l, 0.0);
    page.add_bond(c_carb, o_hydroxyl, BondOrder::Single);

    page
}

/// Render a WYSIWYG chemical structure preview of `page` using `style` into `rect`.
/// - `reference_zoom`: if `Some(z)`, draws at fixed zoom `z` (clamped to fit if needed) so different
///   journal bond lengths visually scale relative to one another. If `None`, auto-fits to `rect`.
pub fn render_style_preview(
    painter: &Painter,
    rect: Rect,
    page: &Page,
    style: &StructureStyle,
    colors: &CanvasColors,
    reference_zoom: Option<f32>,
    show_scale_bar: bool,
) {
    let clipped = painter.with_clip_rect(rect.shrink(1.0));
    if page.atoms.is_empty() {
        clipped.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "No structure on current page",
            FontId::proportional(11.5),
            Color32::from_rgba_unmultiplied(colors.ink.r(), colors.ink.g(), colors.ink.b(), 140),
        );
        return;
    }

    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for a in &page.atoms {
        min_x = min_x.min(a.x);
        max_x = max_x.max(a.x);
        min_y = min_y.min(a.y);
        max_y = max_y.max(a.y);
    }
    let pad_world = (style.bond_length_px() * 0.72).max(20.0);
    let span_x = (max_x - min_x + pad_world * 2.0).max(40.0);
    let span_y = (max_y - min_y + pad_world * 2.0).max(40.0);
    let fit_zoom = ((rect.width() - 12.0) / span_x)
        .min((rect.height() - if show_scale_bar { 22.0 } else { 10.0 }) / span_y)
        .clamp(0.18, 2.2);

    let zoom = match reference_zoom {
        Some(ref_z) => ref_z.min(fit_zoom),
        None => fit_zoom,
    };

    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let target_center = if show_scale_bar {
        rect.center() + Vec2::new(0.0, -5.0)
    } else {
        rect.center()
    };

    let vt = ViewTransform {
        origin: target_center,
        pan: Vec2::new(-cx * zoom, -cy * zoom),
        zoom,
    };

    // Optional subtle margin guide frame in large preview
    if show_scale_bar && style.margin_pt > 0.5 {
        let m_px = (style.margin_px() * zoom * 0.45).clamp(3.0, 26.0);
        let m_rect = rect.shrink(m_px);
        if m_rect.width() > 30.0 && m_rect.height() > 24.0 {
            let guide_col = Color32::from_rgba_unmultiplied(
                colors.select_rect_stroke.r(),
                colors.select_rect_stroke.g(),
                colors.select_rect_stroke.b(),
                48,
            );
            clipped.rect_stroke(m_rect, 2.0, Stroke::new(0.8_f32, guide_col), egui::StrokeKind::Inside);
        }
    }

    // Rings for double-bond alignment & aromatic circles
    let rings = find_small_rings(page);
    let ring_centers: Vec<(Vec<u64>, Pos2)> = rings
        .iter()
        .filter_map(|r| {
            let mut sx = 0.0;
            let mut sy = 0.0;
            let mut n = 0.0;
            for &aid in r {
                if let Some(a) = page.find_atom(aid) {
                    sx += a.x;
                    sy += a.y;
                    n += 1.0;
                }
            }
            if n > 0.0 {
                Some((r.clone(), Pos2::new(sx / n, sy / n)))
            } else {
                None
            }
        })
        .collect();

    for (ring, center_w) in &ring_centers {
        let has_arom_bond = (0..ring.len()).all(|i| {
            let u = ring[i];
            let v = ring[(i + 1) % ring.len()];
            page.bonds.iter().any(|bd| {
                ((bd.a == u && bd.b == v) || (bd.a == v && bd.b == u))
                    && bd.order == BondOrder::Aromatic
            })
        });
        if has_arom_bond || (style.show_aromatic_circles && is_ring_aromatic(page, ring)) {
            let sc = vt.world_to_screen(center_w.x, center_w.y);
            let avg_r = ring
                .iter()
                .filter_map(|&id| page.find_atom(id))
                .map(|a| ((a.x - center_w.x).powi(2) + (a.y - center_w.y).powi(2)).sqrt())
                .sum::<f32>()
                / (ring.len().max(1) as f32);
            let rad = avg_r * 0.62 * vt.zoom;
            let ring_col = match style.color_scheme {
                ColorScheme::Shapely => colors.shapely,
                _ => colors.ink,
            };
            clipped.circle_stroke(
                sc,
                rad,
                Stroke::new((style.wireframe_width_px() * 0.85 * vt.zoom).max(0.9), ring_col),
            );
        }
    }

    for bond in &page.bonds {
        let (Some(a1), Some(a2)) = (page.find_atom(bond.a), page.find_atom(bond.b)) else {
            continue;
        };
        let suppress_kekule_double = style.show_aromatic_circles
            && bond.order == BondOrder::Double
            && ring_centers.iter().any(|(r, _)| {
                is_ring_aromatic(page, r) && r.contains(&bond.a) && r.contains(&bond.b)
            });
        draw_bond(
            &clipped,
            &vt,
            bond,
            a1,
            a2,
            style,
            &ring_centers,
            false,
            false,
            suppress_kekule_double,
            None,
            colors,
        );
    }

    for atom in &page.atoms {
        draw_atom(&clipped, &vt, page, atom, style, false, false, false, colors);
    }

    // Subtle 1-bond scale bar in the bottom-left corner of the large preview
    if show_scale_bar {
        let bar_w = (style.bond_length_px() * zoom).clamp(16.0, 90.0);
        let y = rect.bottom() - 10.0;
        let x0 = rect.left() + 12.0;
        let x1 = x0 + bar_w;
        let bar_col = Color32::from_rgba_unmultiplied(colors.ink.r(), colors.ink.g(), colors.ink.b(), 145);
        let s_bar = Stroke::new(1.1_f32, bar_col);
        clipped.line_segment([Pos2::new(x0, y), Pos2::new(x1, y)], s_bar);
        clipped.line_segment([Pos2::new(x0, y - 3.0), Pos2::new(x0, y + 3.0)], s_bar);
        clipped.line_segment([Pos2::new(x1, y - 3.0), Pos2::new(x1, y + 3.0)], s_bar);
        clipped.text(
            Pos2::new(x1 + 6.0, y),
            Align2::LEFT_CENTER,
            format!("1 bond = {:.1} pt", style.bond_length_pt),
            FontId::proportional(9.5),
            bar_col,
        );
    }
}

/// Crisp modern vector icons for all toolbars, sidebars, and panels (zero missing font glyphs).
#[derive(Clone, Copy)]
pub enum ToolIcon {
    // Row 1 & UI chrome icons
    ModeStructure,
    ModeDraw,
    FileNew,
    FileOpen,
    FileSave,
    Undo,
    Redo,
    ZoomFit,
    Grid,
    Clean,
    Optimize3D,
    Tautomer,
    AddH,
    RemoveH,
    Aromaticity,
    AtomNumber,
    Smiles,
    MolFile,
    DocStyle,
    ThemePalette,
    PanelRight,
    PeriodicTable,
    TemplateGallery,

    // Row 2 Structure tools
    SelectMove,
    RotateResize,
    Rotate3D,
    Lasso,
    DrawNormal,
    DrawContinuous,
    DrawChains,
    UpStereo,
    DownStereo,
    WavyStereo,
    AromaticBond,
    CoordBond,
    ReactionPlus,
    ReactionArrow,
    Brackets,
    AtomMap,
    ChargePlus,
    ChargeMinus,
    Radical,
    EditLabel,
    Eraser,
    BondHoriz,
    BondVert,
    FlipOnBond,

    // Right sidebar templates
    Benzene,
    Cyclohexane,
    Cyclopentane,
    Cyclobutane,
    Cyclopropane,
    Cycloheptane,
    Naphthalene,

    // Draw mode tools
    DrawLine,
    DrawArrow,
    DrawRect,
    DrawRoundRect,
    DrawEllipse,
    DrawText,
}

pub fn paint_tool_icon(painter: &Painter, rect: Rect, icon: ToolIcon, theme: &ThemePalette) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.37;
    let ink = theme.on_surface;
    let muted = theme.on_surface_muted;
    let accent = theme.primary;
    let secondary = theme.accent;
    let s = Stroke::new(1.55_f32, ink);
    let s_thin = Stroke::new(1.25_f32, ink);
    let s_acc = Stroke::new(1.6_f32, accent);
    let s_mut = Stroke::new(1.2_f32, muted);

    match icon {
        ToolIcon::ModeStructure => {
            paint_poly_icon(painter, c, r * 0.88, 6, s_thin);
            painter.circle_stroke(c, r * 0.44, Stroke::new(1.2_f32, accent));
        }
        ToolIcon::ModeDraw => {
            // Modern pen nib / bezier icon
            let tip = Pos2::new(c.x - r * 0.72, c.y + r * 0.72);
            let p1 = Pos2::new(c.x - r * 0.28, c.y - r * 0.15);
            let p2 = Pos2::new(c.x + r * 0.45, c.y - r * 0.72);
            let p3 = Pos2::new(c.x + r * 0.72, c.y - r * 0.45);
            let p4 = Pos2::new(c.x + r * 0.15, c.y + r * 0.28);
            painter.add(egui::Shape::convex_polygon(
                vec![tip, p1, p2, p3, p4],
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36),
                Stroke::new(1.35_f32, ink),
            ));
            painter.line_segment([p1, p4], Stroke::new(1.1_f32, accent));
        }
        ToolIcon::FileNew => {
            let doc = Rect::from_center_size(c, Vec2::new(r * 1.25, r * 1.55));
            let fold = r * 0.42;
            let pts = vec![
                doc.left_top(),
                Pos2::new(doc.right() - fold, doc.top()),
                Pos2::new(doc.right(), doc.top() + fold),
                doc.right_bottom(),
                doc.left_bottom(),
            ];
            painter.add(egui::Shape::closed_line(pts, s_thin));
            painter.line_segment(
                [Pos2::new(doc.right() - fold, doc.top()), Pos2::new(doc.right() - fold, doc.top() + fold)],
                s_mut,
            );
            painter.line_segment(
                [Pos2::new(doc.right() - fold, doc.top() + fold), Pos2::new(doc.right(), doc.top() + fold)],
                s_mut,
            );
            // Tiny plus inside sheet
            let pc = c + Vec2::new(0.0, r * 0.18);
            painter.line_segment([Pos2::new(pc.x - r * 0.28, pc.y), Pos2::new(pc.x + r * 0.28, pc.y)], s_acc);
            painter.line_segment([Pos2::new(pc.x, pc.y - r * 0.28), Pos2::new(pc.x, pc.y + r * 0.28)], s_acc);
        }
        ToolIcon::FileOpen => {
            // Crisp open folder icon
            let pts = vec![
                Pos2::new(c.x - r * 0.85, c.y + r * 0.65),
                Pos2::new(c.x - r * 0.85, c.y - r * 0.55),
                Pos2::new(c.x - r * 0.20, c.y - r * 0.55),
                Pos2::new(c.x - r * 0.02, c.y - r * 0.30),
                Pos2::new(c.x + r * 0.72, c.y - r * 0.30),
                Pos2::new(c.x + r * 0.72, c.y - r * 0.05),
            ];
            painter.add(egui::Shape::line(pts, s_thin));
            let flap = vec![
                Pos2::new(c.x - r * 0.85, c.y + r * 0.65),
                Pos2::new(c.x - r * 0.55, c.y - r * 0.05),
                Pos2::new(c.x + r * 0.92, c.y - r * 0.05),
                Pos2::new(c.x + r * 0.64, c.y + r * 0.65),
            ];
            painter.add(egui::Shape::convex_polygon(
                flap,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 32),
                s_thin,
            ));
        }
        ToolIcon::FileSave => {
            // Crisp save diskette icon
            let box_r = Rect::from_center_size(c, Vec2::splat(r * 1.48));
            let cut = r * 0.34;
            let outline = vec![
                box_r.left_top(),
                Pos2::new(box_r.right() - cut, box_r.top()),
                Pos2::new(box_r.right(), box_r.top() + cut),
                box_r.right_bottom(),
                box_r.left_bottom(),
            ];
            painter.add(egui::Shape::closed_line(outline, s_thin));
            let top_slot = Rect::from_min_max(
                Pos2::new(box_r.left() + r * 0.30, box_r.top()),
                Pos2::new(box_r.right() - r * 0.42, box_r.top() + r * 0.52),
            );
            painter.rect_stroke(top_slot, 1.0, s_mut, egui::StrokeKind::Inside);
            let label_r = Rect::from_min_max(
                Pos2::new(box_r.left() + r * 0.24, box_r.bottom() - r * 0.58),
                Pos2::new(box_r.right() - r * 0.24, box_r.bottom()),
            );
            painter.rect_filled(
                label_r,
                1.0,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 40),
            );
            painter.rect_stroke(label_r, 1.0, s_acc, egui::StrokeKind::Inside);
        }
        ToolIcon::Undo => {
            // Curved counter-clockwise arrow
            let mut pts = Vec::new();
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let a = -2.35 + t * 3.15;
                pts.push(Pos2::new(c.x + r * 0.12 + r * 0.62 * a.cos(), c.y + r * 0.12 + r * 0.58 * a.sin()));
            }
            painter.add(egui::Shape::line(pts, s));
            let tip = Pos2::new(c.x - r * 0.42, c.y - r * 0.30);
            painter.line_segment([tip, Pos2::new(tip.x + r * 0.42, tip.y - r * 0.08)], s);
            painter.line_segment([tip, Pos2::new(tip.x + r * 0.06, tip.y + r * 0.42)], s);
        }
        ToolIcon::Redo => {
            let mut pts = Vec::new();
            for i in 0..=10 {
                let t = i as f32 / 10.0;
                let a = -0.78 - t * 3.15;
                pts.push(Pos2::new(c.x - r * 0.12 + r * 0.62 * a.cos(), c.y + r * 0.12 + r * 0.58 * a.sin()));
            }
            painter.add(egui::Shape::line(pts, s));
            let tip = Pos2::new(c.x + r * 0.42, c.y - r * 0.30);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.42, tip.y - r * 0.08)], s);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.06, tip.y + r * 0.42)], s);
        }
        ToolIcon::ZoomFit => {
            let h = r * 0.78;
            let k = r * 0.34;
            // Four crisp corner brackets
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = Pos2::new(c.x + sx * h, c.y + sy * h);
                painter.line_segment([corner, Pos2::new(corner.x - sx * k, corner.y)], s_thin);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * k)], s_thin);
            }
            painter.circle_filled(c, 2.0, accent);
        }
        ToolIcon::Grid => {
            let step = r * 0.62;
            for gx in -1..=1 {
                for gy in -1..=1 {
                    let p = Pos2::new(c.x + (gx as f32) * step, c.y + (gy as f32) * step);
                    let col = if gx == 0 && gy == 0 { accent } else { ink };
                    painter.circle_filled(p, 1.45, col);
                }
            }
        }
        ToolIcon::Clean => {
            // Crisp four-point magic sparkle + small secondary glint
            let draw_star = |center: Pos2, rad: f32, col: Color32| {
                let q = rad * 0.28;
                let pts = vec![
                    Pos2::new(center.x, center.y - rad),
                    Pos2::new(center.x + q, center.y - q),
                    Pos2::new(center.x + rad, center.y),
                    Pos2::new(center.x + q, center.y + q),
                    Pos2::new(center.x, center.y + rad),
                    Pos2::new(center.x - q, center.y + q),
                    Pos2::new(center.x - rad, center.y),
                    Pos2::new(center.x - q, center.y - q),
                ];
                painter.add(egui::Shape::closed_line(pts, Stroke::new(1.3_f32, col)));
            };
            draw_star(c + Vec2::new(-r * 0.14, r * 0.08), r * 0.72, accent);
            draw_star(c + Vec2::new(r * 0.56, -r * 0.54), r * 0.34, theme.success);
        }
        ToolIcon::Optimize3D => {
            // Isometric 3D wireframe cube with highlighted vertex
            let pts: Vec<Pos2> = (0..6)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::TAU / 6.0;
                    Pos2::new(c.x + r * 0.82 * a.cos(), c.y + r * 0.82 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::closed_line(pts.clone(), s_thin));
            painter.line_segment([c, pts[1]], s_acc);
            painter.line_segment([c, pts[3]], s_acc);
            painter.line_segment([c, pts[5]], s_acc);
            painter.circle_filled(c, 2.2, accent);
        }
        ToolIcon::Tautomer => {
            // Modern equilibrium double harpoons
            let y1 = c.y - r * 0.28;
            let y2 = c.y + r * 0.28;
            let lx = c.x - r * 0.80;
            let rx = c.x + r * 0.80;
            painter.line_segment([Pos2::new(lx, y1), Pos2::new(rx, y1)], s_thin);
            painter.line_segment([Pos2::new(rx, y1), Pos2::new(rx - r * 0.36, y1 - r * 0.28)], s_thin);
            painter.line_segment([Pos2::new(lx, y2), Pos2::new(rx, y2)], s_acc);
            painter.line_segment([Pos2::new(lx, y2), Pos2::new(lx + r * 0.36, y2 + r * 0.28)], s_acc);
        }
        ToolIcon::AddH => {
            painter.text(c, Align2::CENTER_CENTER, "+H", FontId::proportional(11.0), theme.success);
        }
        ToolIcon::RemoveH => {
            painter.text(c, Align2::CENTER_CENTER, "−H", FontId::proportional(11.0), muted);
        }
        ToolIcon::Aromaticity => {
            paint_poly_icon(painter, c, r * 0.86, 6, s_thin);
            painter.circle_stroke(c, r * 0.45, Stroke::new(1.3_f32, accent));
        }
        ToolIcon::AtomNumber => {
            // Crisp # symbol with subtle colored vertical bars
            let d = r * 0.30;
            let ext = r * 0.72;
            painter.line_segment([Pos2::new(c.x - d, c.y - ext), Pos2::new(c.x - d - 1.2, c.y + ext)], s_acc);
            painter.line_segment([Pos2::new(c.x + d, c.y - ext), Pos2::new(c.x + d - 1.2, c.y + ext)], s_acc);
            painter.line_segment([Pos2::new(c.x - ext, c.y - d), Pos2::new(c.x + ext, c.y - d)], s_thin);
            painter.line_segment([Pos2::new(c.x - ext, c.y + d), Pos2::new(c.x + ext, c.y + d)], s_thin);
        }
        ToolIcon::Smiles => {
            // Connected nodes representing molecular notation
            let p1 = Pos2::new(c.x - r * 0.72, c.y + r * 0.35);
            let p2 = Pos2::new(c.x, c.y - r * 0.42);
            let p3 = Pos2::new(c.x + r * 0.72, c.y + r * 0.35);
            painter.line_segment([p1, p2], s_thin);
            painter.line_segment([p2, p3], s_thin);
            painter.circle_filled(p1, 2.2, accent);
            painter.circle_filled(p2, 2.2, secondary);
            painter.circle_filled(p3, 2.2, accent);
        }
        ToolIcon::MolFile => {
            // Compact document with mini hexagon inside
            let box_r = Rect::from_center_size(c, Vec2::new(r * 1.45, r * 1.45));
            painter.rect_stroke(box_r, 2.5, s_thin, egui::StrokeKind::Inside);
            paint_poly_icon(painter, c, r * 0.42, 6, s_acc);
        }
        ToolIcon::DocStyle => {
            // Typography & bond gauge icon (A + sleek ruler line)
            painter.text(
                c + Vec2::new(-r * 0.16, -r * 0.16),
                Align2::CENTER_CENTER,
                "A",
                FontId::proportional((r * 1.45).clamp(10.0, 14.0)),
                ink,
            );
            let y = c.y + r * 0.62;
            painter.line_segment([Pos2::new(c.x - r * 0.78, y), Pos2::new(c.x + r * 0.78, y)], s_acc);
            painter.line_segment([Pos2::new(c.x - r * 0.78, y - 2.2), Pos2::new(c.x - r * 0.78, y + 2.2)], s_acc);
            painter.line_segment([Pos2::new(c.x + r * 0.78, y - 2.2), Pos2::new(c.x + r * 0.78, y + 2.2)], s_acc);
        }
        ToolIcon::ThemePalette => {
            painter.circle_stroke(c, r * 0.78, s_thin);
            painter.circle_filled(c + Vec2::new(-r * 0.30, -r * 0.24), 2.1, accent);
            painter.circle_filled(c + Vec2::new(r * 0.32, -r * 0.20), 2.1, secondary);
            painter.circle_filled(c + Vec2::new(-r * 0.18, r * 0.32), 2.1, theme.success);
            painter.circle_filled(c + Vec2::new(r * 0.30, r * 0.28), 2.1, theme.warning);
        }
        ToolIcon::PanelRight => {
            let b = Rect::from_center_size(c, Vec2::new(r * 1.65, r * 1.35));
            painter.rect_stroke(b, 2.5, s_thin, egui::StrokeKind::Inside);
            let div_x = b.right() - b.width() * 0.36;
            let side = Rect::from_min_max(Pos2::new(div_x, b.top() + 1.0), Pos2::new(b.right() - 1.0, b.bottom() - 1.0));
            painter.rect_filled(
                side,
                CornerRadius { nw: 0, ne: 2, sw: 0, se: 2 },
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85),
            );
            painter.line_segment([Pos2::new(div_x, b.top()), Pos2::new(div_x, b.bottom())], s_thin);
        }
        ToolIcon::PeriodicTable => {
            // Crisp mini periodic table silhouette (tall ends, low middle)
            let w = r * 1.65;
            let h = r * 1.25;
            let x0 = c.x - w * 0.5;
            let y0 = c.y - h * 0.5;
            let cw = w / 4.0;
            let ch = h / 3.0;
            for (gx, gy, is_acc) in [
                (0, 0, true),
                (3, 0, true),
                (0, 1, false),
                (1, 1, false),
                (2, 1, false),
                (3, 1, false),
                (0, 2, false),
                (1, 2, false),
                (2, 2, false),
                (3, 2, false),
            ] {
                let cell = Rect::from_min_size(
                    Pos2::new(x0 + gx as f32 * cw + 0.7, y0 + gy as f32 * ch + 0.7),
                    Vec2::new(cw - 1.4, ch - 1.4),
                );
                painter.rect_filled(cell, 1.0, if is_acc { accent } else { ink });
            }
        }
        ToolIcon::TemplateGallery => {
            // Crisp 2x2 gallery grid icon
            let gap = 1.6;
            let s_box = r * 0.68;
            for (dx, dy, acc) in [
                (-1.0_f32, -1.0_f32, true),
                (1.0, -1.0, false),
                (-1.0, 1.0, false),
                (1.0, 1.0, false),
            ] {
                let cell = Rect::from_center_size(
                    c + Vec2::new(dx * (s_box * 0.5 + gap * 0.5), dy * (s_box * 0.5 + gap * 0.5)),
                    Vec2::splat(s_box),
                );
                if acc {
                    painter.rect_filled(cell, 1.5, accent);
                } else {
                    painter.rect_stroke(cell, 1.5, s_thin, egui::StrokeKind::Inside);
                }
            }
        }
        ToolIcon::SelectMove => {
            let pts = vec![
                Pos2::new(c.x - r * 0.55, c.y - r * 0.82),
                Pos2::new(c.x - r * 0.55, c.y + r * 0.70),
                Pos2::new(c.x - r * 0.08, c.y + r * 0.30),
                Pos2::new(c.x + r * 0.25, c.y + r * 0.80),
                Pos2::new(c.x + r * 0.45, c.y + r * 0.66),
                Pos2::new(c.x + r * 0.14, c.y + r * 0.20),
                Pos2::new(c.x + r * 0.62, c.y + r * 0.16),
            ];
            painter.add(egui::Shape::closed_line(pts, Stroke::new(1.5_f32, ink)));
            painter.circle_filled(Pos2::new(c.x - r * 0.34, c.y - r * 0.12), 1.8, accent);
        }
        ToolIcon::RotateResize => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let a = -2.3 + (i as f32) * (4.4 / 16.0);
                pts.push(Pos2::new(c.x + r * 0.76 * a.cos(), c.y + r * 0.76 * a.sin()));
            }
            painter.add(egui::Shape::line(pts, s_acc));
            let end_a: f32 = -2.3_f32 + 4.4_f32;
            let tip = Pos2::new(c.x + r * 0.76 * end_a.cos(), c.y + r * 0.76 * end_a.sin());
            painter.line_segment([tip, tip + Vec2::new(-3.8, -1.8)], s_acc);
            painter.line_segment([tip, tip + Vec2::new(1.4, -4.0)], s_acc);
            painter.circle_filled(c, 1.9, ink);
        }
        ToolIcon::Rotate3D => {
            let h = r * 0.58;
            let off = Vec2::new(r * 0.34, -r * 0.34);
            let f = Rect::from_center_size(c + Vec2::new(-r * 0.15, r * 0.15), Vec2::splat(h * 1.45));
            let b = f.translate(off);
            painter.rect_stroke(b, 1.5, s_mut, egui::StrokeKind::Middle);
            painter.rect_filled(
                f,
                1.5,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26),
            );
            painter.rect_stroke(f, 1.5, s_acc, egui::StrokeKind::Middle);
            painter.line_segment([f.left_top(), b.left_top()], s_thin);
            painter.line_segment([f.right_top(), b.right_top()], s_thin);
            painter.line_segment([f.right_bottom(), b.right_bottom()], s_thin);
        }
        ToolIcon::Lasso => {
            let pts: Vec<Pos2> = (0..20)
                .map(|i| {
                    let a = (i as f32) * std::f32::consts::TAU / 20.0;
                    Pos2::new(c.x + r * 0.80 * a.cos(), c.y - r * 0.16 + r * 0.52 * a.sin())
                })
                .collect();
            painter.add(egui::Shape::convex_polygon(
                pts.clone(),
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28),
                Stroke::NONE,
            ));
            painter.add(egui::Shape::closed_line(pts, s_acc));
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.36), 2.1, ink);
            painter.line_segment(
                [Pos2::new(c.x, c.y + r * 0.36), Pos2::new(c.x + r * 0.45, c.y + r * 0.86)],
                s_acc,
            );
        }
        ToolIcon::DrawNormal => {
            let p1 = Pos2::new(c.x - r * 0.68, c.y + r * 0.48);
            let p2 = Pos2::new(c.x + r * 0.68, c.y - r * 0.48);
            painter.line_segment([p1, p2], Stroke::new(2.0_f32, ink));
            painter.circle_filled(p1, 2.4, accent);
            painter.circle_filled(p2, 2.4, accent);
        }
        ToolIcon::DrawContinuous => {
            let p1 = Pos2::new(c.x - r * 0.80, c.y + r * 0.38);
            let p2 = Pos2::new(c.x, c.y - r * 0.42);
            let p3 = Pos2::new(c.x + r * 0.80, c.y + r * 0.38);
            painter.line_segment([p1, p2], Stroke::new(1.8_f32, ink));
            painter.line_segment([p2, p3], Stroke::new(1.8_f32, ink));
            painter.circle_filled(p2, 2.0, ink);
            painter.circle_filled(p3, 2.6, theme.danger);
        }
        ToolIcon::DrawChains => {
            let pts = [
                Pos2::new(c.x - r * 0.88, c.y + r * 0.34),
                Pos2::new(c.x - r * 0.30, c.y - r * 0.36),
                Pos2::new(c.x + r * 0.30, c.y + r * 0.34),
                Pos2::new(c.x + r * 0.88, c.y - r * 0.36),
            ];
            for w in pts.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(1.75_f32, ink));
            }
            painter.circle_filled(pts[0], 1.8, accent);
            painter.circle_filled(pts[3], 1.8, accent);
        }
        ToolIcon::UpStereo => {
            draw_wedge_screen(
                painter,
                Pos2::new(c.x - r * 0.78, c.y + r * 0.50),
                Pos2::new(c.x + r * 0.78, c.y - r * 0.50),
                3.8,
                ink,
            );
        }
        ToolIcon::DownStereo => {
            draw_hash_screen(
                painter,
                Pos2::new(c.x - r * 0.78, c.y + r * 0.50),
                Pos2::new(c.x + r * 0.78, c.y - r * 0.50),
                3.8,
                2.8,
                Stroke::new(1.35_f32, ink),
            );
        }
        ToolIcon::WavyStereo => {
            draw_wavy_screen(
                painter,
                Pos2::new(c.x - r * 0.82, c.y + r * 0.34),
                Pos2::new(c.x + r * 0.82, c.y - r * 0.34),
                2.4,
                Stroke::new(1.4_f32, ink),
            );
        }
        ToolIcon::AromaticBond => {
            painter.line_segment(
                [Pos2::new(c.x - r * 0.78, c.y - 2.3), Pos2::new(c.x + r * 0.78, c.y - 2.3)],
                Stroke::new(1.65_f32, ink),
            );
            for i in 0..3 {
                let x = c.x - r * 0.78 + (i as f32) * r * 0.58;
                painter.line_segment(
                    [Pos2::new(x, c.y + 2.5), Pos2::new(x + r * 0.36, c.y + 2.5)],
                    Stroke::new(1.5_f32, accent),
                );
            }
        }
        ToolIcon::CoordBond => {
            let p1 = Pos2::new(c.x - r * 0.80, c.y);
            let p2 = Pos2::new(c.x + r * 0.80, c.y);
            painter.line_segment([p1, p2], s);
            painter.line_segment([p2, Pos2::new(p2.x - 4.5, p2.y - 3.3)], s);
            painter.line_segment([p2, Pos2::new(p2.x - 4.5, p2.y + 3.3)], s);
        }
        ToolIcon::ReactionPlus => {
            painter.line_segment([Pos2::new(c.x - r * 0.65, c.y), Pos2::new(c.x + r * 0.65, c.y)], Stroke::new(2.1_f32, ink));
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.65), Pos2::new(c.x, c.y + r * 0.65)], Stroke::new(2.1_f32, ink));
        }
        ToolIcon::ReactionArrow => {
            let p1 = Pos2::new(c.x - r * 0.86, c.y);
            let p2 = Pos2::new(c.x + r * 0.86, c.y);
            painter.line_segment([p1, Pos2::new(p2.x - 3.0, p2.y)], Stroke::new(1.8_f32, accent));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    p2,
                    Pos2::new(p2.x - 5.6, p2.y - 3.4),
                    Pos2::new(p2.x - 5.6, p2.y + 3.4),
                ],
                accent,
                Stroke::NONE,
            ));
        }
        ToolIcon::Brackets => {
            let lx = c.x - r * 0.60;
            let rx = c.x + r * 0.50;
            let ty = c.y - r * 0.66;
            let by = c.y + r * 0.66;
            painter.line_segment([Pos2::new(lx + 3.4, ty), Pos2::new(lx, ty)], s);
            painter.line_segment([Pos2::new(lx, ty), Pos2::new(lx, by)], s);
            painter.line_segment([Pos2::new(lx, by), Pos2::new(lx + 3.4, by)], s);
            painter.line_segment([Pos2::new(rx - 3.4, ty), Pos2::new(rx, ty)], s);
            painter.line_segment([Pos2::new(rx, ty), Pos2::new(rx, by)], s);
            painter.line_segment([Pos2::new(rx, by), Pos2::new(rx - 3.4, by)], s);
            painter.text(
                Pos2::new(rx + 3.5, by),
                Align2::LEFT_CENTER,
                "n",
                FontId::proportional(8.5),
                accent,
            );
        }
        ToolIcon::AtomMap => {
            painter.rect_filled(
                Rect::from_center_size(c, Vec2::new(r * 1.55, r * 1.15)),
                3.5,
                Color32::from_rgba_unmultiplied(secondary.r(), secondary.g(), secondary.b(), 32),
            );
            painter.text(c, Align2::CENTER_CENTER, ":1", FontId::proportional(11.0), secondary);
        }
        ToolIcon::ChargePlus => {
            let col = theme.danger;
            painter.circle_filled(c, r * 0.78, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 26));
            painter.circle_stroke(c, r * 0.78, Stroke::new(1.4_f32, col));
            let h = r * 0.38;
            painter.line_segment([Pos2::new(c.x - h, c.y), Pos2::new(c.x + h, c.y)], Stroke::new(1.6_f32, col));
            painter.line_segment([Pos2::new(c.x, c.y - h), Pos2::new(c.x, c.y + h)], Stroke::new(1.6_f32, col));
        }
        ToolIcon::ChargeMinus => {
            painter.circle_filled(c, r * 0.78, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26));
            painter.circle_stroke(c, r * 0.78, Stroke::new(1.4_f32, accent));
            let h = r * 0.40;
            painter.line_segment([Pos2::new(c.x - h, c.y), Pos2::new(c.x + h, c.y)], Stroke::new(1.7_f32, accent));
        }
        ToolIcon::Radical => {
            painter.circle_stroke(
                c,
                r * 0.72,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(ink.r(), ink.g(), ink.b(), 90)),
            );
            painter.circle_filled(c, 3.0, ink);
        }
        ToolIcon::EditLabel => {
            painter.text(c + Vec2::new(0.0, -1.2), Align2::CENTER_CENTER, "Ab", FontId::proportional(11.0), ink);
            painter.line_segment(
                [Pos2::new(c.x - r * 0.62, c.y + r * 0.56), Pos2::new(c.x + r * 0.62, c.y + r * 0.56)],
                s_acc,
            );
        }
        ToolIcon::Eraser => {
            // Modern tilted two-tone eraser block
            let p1 = Pos2::new(c.x - r * 0.75, c.y + r * 0.15);
            let p2 = Pos2::new(c.x - r * 0.05, c.y - r * 0.65);
            let p3 = Pos2::new(c.x + r * 0.75, c.y + r * 0.05);
            let p4 = Pos2::new(c.x + r * 0.05, c.y + r * 0.78);
            let fill = Color32::from_rgba_unmultiplied(theme.danger.r(), theme.danger.g(), theme.danger.b(), 72);
            painter.add(egui::Shape::convex_polygon(vec![p1, p2, p3, p4], fill, s_thin));
            painter.line_segment(
                [Pos2::new(c.x - r * 0.38, c.y - r * 0.24), Pos2::new(c.x + r * 0.36, c.y + r * 0.42)],
                s_thin,
            );
            painter.line_segment(
                [Pos2::new(c.x - r * 0.15, c.y + r * 0.78), Pos2::new(c.x + r * 0.78, c.y + r * 0.78)],
                s_mut,
            );
        }
        ToolIcon::BondHoriz => {
            // Horizontal bond with crisp alignment ticks
            painter.line_segment([Pos2::new(c.x - r * 0.78, c.y), Pos2::new(c.x + r * 0.78, c.y)], Stroke::new(1.9_f32, ink));
            painter.circle_filled(Pos2::new(c.x - r * 0.78, c.y), 2.1, accent);
            painter.circle_filled(Pos2::new(c.x + r * 0.78, c.y), 2.1, accent);
            painter.line_segment([Pos2::new(c.x - r * 0.45, c.y - r * 0.58), Pos2::new(c.x + r * 0.45, c.y - r * 0.58)], s_mut);
            painter.line_segment([Pos2::new(c.x - r * 0.45, c.y + r * 0.58), Pos2::new(c.x + r * 0.45, c.y + r * 0.58)], s_mut);
        }
        ToolIcon::BondVert => {
            // Vertical bond with crisp alignment ticks
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.78), Pos2::new(c.x, c.y + r * 0.78)], Stroke::new(1.9_f32, ink));
            painter.circle_filled(Pos2::new(c.x, c.y - r * 0.78), 2.1, accent);
            painter.circle_filled(Pos2::new(c.x, c.y + r * 0.78), 2.1, accent);
            painter.line_segment([Pos2::new(c.x - r * 0.58, c.y - r * 0.45), Pos2::new(c.x - r * 0.58, c.y + r * 0.45)], s_mut);
            painter.line_segment([Pos2::new(c.x + r * 0.58, c.y - r * 0.45), Pos2::new(c.x + r * 0.58, c.y + r * 0.45)], s_mut);
        }
        ToolIcon::FlipOnBond => {
            // Vertical symmetry axis with mirrored triangles
            painter.line_segment([Pos2::new(c.x, c.y - r * 0.82), Pos2::new(c.x, c.y + r * 0.82)], s_acc);
            let left_tri = vec![
                Pos2::new(c.x - r * 0.24, c.y - r * 0.48),
                Pos2::new(c.x - r * 0.82, c.y),
                Pos2::new(c.x - r * 0.24, c.y + r * 0.48),
            ];
            let right_tri = vec![
                Pos2::new(c.x + r * 0.24, c.y - r * 0.48),
                Pos2::new(c.x + r * 0.82, c.y),
                Pos2::new(c.x + r * 0.24, c.y + r * 0.48),
            ];
            painter.add(egui::Shape::convex_polygon(
                left_tri,
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 70),
                s_thin,
            ));
            painter.add(egui::Shape::closed_line(right_tri, s_thin));
        }
        ToolIcon::Benzene => {
            paint_poly_icon(painter, c, r * 0.88, 6, Stroke::new(1.4_f32, ink));
            painter.circle_stroke(c, r * 0.47, Stroke::new(1.25_f32, accent));
        }
        ToolIcon::Cyclohexane => paint_poly_icon(painter, c, r * 0.88, 6, Stroke::new(1.4_f32, ink)),
        ToolIcon::Cyclopentane => paint_poly_icon(painter, c, r * 0.88, 5, Stroke::new(1.4_f32, ink)),
        ToolIcon::Cyclobutane => paint_poly_icon(painter, c, r * 0.84, 4, Stroke::new(1.4_f32, ink)),
        ToolIcon::Cyclopropane => paint_poly_icon(painter, c, r * 0.88, 3, Stroke::new(1.4_f32, ink)),
        ToolIcon::Cycloheptane => paint_poly_icon(painter, c, r * 0.88, 7, Stroke::new(1.4_f32, ink)),
        ToolIcon::Naphthalene => {
            paint_poly_icon(painter, c + Vec2::new(-r * 0.48, 0.0), r * 0.58, 6, Stroke::new(1.3_f32, ink));
            paint_poly_icon(painter, c + Vec2::new(r * 0.48, 0.0), r * 0.58, 6, Stroke::new(1.3_f32, ink));
        }
        ToolIcon::DrawLine => {
            let p1 = Pos2::new(c.x - r * 0.72, c.y + r * 0.62);
            let p2 = Pos2::new(c.x + r * 0.72, c.y - r * 0.62);
            painter.line_segment([p1, p2], Stroke::new(1.75_f32, ink));
            painter.circle_filled(p1, 1.8, accent);
            painter.circle_filled(p2, 1.8, accent);
        }
        ToolIcon::DrawArrow => {
            let p1 = Pos2::new(c.x - r * 0.72, c.y + r * 0.58);
            let p2 = Pos2::new(c.x + r * 0.72, c.y - r * 0.58);
            let d = (p2 - p1).normalized();
            let n = Vec2::new(-d.y, d.x);
            painter.line_segment([p1, p2 - d * 2.5], Stroke::new(1.7_f32, ink));
            painter.add(egui::Shape::convex_polygon(
                vec![p2, p2 - d * 5.8 + n * 3.2, p2 - d * 5.8 - n * 3.2],
                accent,
                Stroke::NONE,
            ));
        }
        ToolIcon::DrawRect => {
            let b = Rect::from_center_size(c, Vec2::new(r * 1.48, r * 1.05));
            painter.rect_filled(b, 0.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22));
            painter.rect_stroke(b, 0.0, s, egui::StrokeKind::Middle);
        }
        ToolIcon::DrawRoundRect => {
            let b = Rect::from_center_size(c, Vec2::new(r * 1.48, r * 1.05));
            painter.rect_filled(b, 3.5, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22));
            painter.rect_stroke(b, 3.5, s, egui::StrokeKind::Middle);
        }
        ToolIcon::DrawEllipse => {
            painter.circle_filled(c, r * 0.68, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 22));
            painter.circle_stroke(c, r * 0.68, s);
        }
        ToolIcon::DrawText => {
            painter.text(c, Align2::CENTER_CENTER, "T", FontId::proportional(13.5), ink);
        }
    }
}

fn paint_poly_icon(painter: &Painter, center: Pos2, rad: f32, sides: usize, stroke: Stroke) {
    let pts: Vec<Pos2> = (0..sides)
        .map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::TAU / (sides as f32);
            Pos2::new(center.x + rad * a.cos(), center.y + rad * a.sin())
        })
        .collect();
    painter.add(egui::Shape::closed_line(pts, stroke));
}
