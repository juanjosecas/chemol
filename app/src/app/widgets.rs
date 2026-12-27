//! Small widgets shared by the panels and dialogs.

use super::*;

pub(super) fn draw_palette_card(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    preview: &ThemePalette,
    selected: bool,
    ui_theme: &ThemePalette,
) -> bool {
    let card_size = Vec2::new(334.0, 78.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());
    let bg = if selected {
        ui_theme.highlight_bg
    } else if resp.hovered() {
        ui_theme.hover_bg
    } else {
        ui_theme.surface
    };
    let border = if selected {
        Stroke::new(1.8_f32, ui_theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.1_f32, ui_theme.focus_ring)
    } else {
        Stroke::new(0.9_f32, ui_theme.border)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(rect, 6.0, border, egui::StrokeKind::Inside);

    // Mini window preview strip on the left
    let mini = Rect::from_min_size(rect.min + Vec2::new(8.0, 9.0), Vec2::new(56.0, 60.0));
    painter.rect_filled(mini, 4.0, preview.desk_bg);
    // Mini top chrome bar
    painter.rect_filled(
        Rect::from_min_size(mini.min, Vec2::new(mini.width(), 12.0)),
        CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 },
        preview.chrome_bg,
    );
    // Mini active tab dot
    painter.rect_filled(
        Rect::from_min_size(mini.min + Vec2::new(4.0, 3.0), Vec2::new(14.0, 6.0)),
        2.0,
        preview.active_tab_bg,
    );
    // Mini sheet inside preview
    let sheet = Rect::from_min_size(mini.min + Vec2::new(7.0, 18.0), Vec2::new(42.0, 35.0));
    painter.rect_filled(sheet, 2.0, preview.surface);
    // Mini hexagon inside preview sheet
    let sc = sheet.center();
    let hex_pts: Vec<Pos2> = (0..6)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::TAU / 6.0;
            Pos2::new(sc.x + 10.0 * a.cos(), sc.y + 10.0 * a.sin())
        })
        .collect();
    painter.add(egui::Shape::closed_line(hex_pts, Stroke::new(1.2_f32, preview.on_surface)));
    painter.circle_filled(Pos2::new(sc.x + 10.0, sc.y), 2.2, preview.primary);
    painter.rect_stroke(mini, 4.0, Stroke::new(0.8_f32, preview.border_strong), egui::StrokeKind::Inside);

    // Title & wrapped description (never overflows card bounds)
    let tx = mini.right() + 10.0;
    let text_max_w = (rect.right() - tx - 10.0).max(80.0);
    painter.text(
        Pos2::new(tx, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        ui_theme.on_surface,
    );
    let desc_galley = painter.layout(
        description.to_string(),
        FontId::proportional(10.0),
        ui_theme.on_surface_muted,
        text_max_w,
    );
    painter.galley(
        Pos2::new(tx, rect.top() + 24.0),
        desc_galley,
        ui_theme.on_surface_muted,
    );

    // 7-swatch semantic color strip
    let swatches = [
        preview.surface,
        preview.chrome_bg,
        preview.on_surface,
        preview.primary,
        preview.accent,
        preview.success,
        preview.danger,
    ];
    for (idx, &scol) in swatches.iter().enumerate() {
        let sx = tx + (idx as f32) * 20.0;
        let sw_rect = Rect::from_min_size(Pos2::new(sx, rect.bottom() - 20.0), Vec2::new(16.0, 12.0));
        painter.rect_filled(sw_rect, 2.5, scol);
        painter.rect_stroke(
            sw_rect,
            2.5,
            Stroke::new(0.6_f32, ui_theme.border_strong),
            egui::StrokeKind::Inside,
        );
    }

    if selected {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.top() + 14.0),
            Align2::RIGHT_CENTER,
            "Active",
            FontId::proportional(10.0),
            ui_theme.primary,
        );
    }

    resp.clicked()
}

pub(super) fn draw_journal_style_preview_card(
    ui: &mut egui::Ui,
    style: &StructureStyle,
    selected: bool,
    ui_theme: &ThemePalette,
    canvas_colors: &crate::theme::CanvasColors,
) -> bool {
    let card_w = (ui.available_width() - 4.0).clamp(220.0, 276.0).floor();
    let card_size = Vec2::new(card_w, 96.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());

    // Skip expensive molecule construction and painting for cards scrolled out of view
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }

    let bg = if selected {
        ui_theme.highlight_bg
    } else if resp.hovered() {
        ui_theme.hover_bg
    } else {
        ui_theme.surface
    };
    let border = if selected {
        Stroke::new(1.5_f32, ui_theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, ui_theme.focus_ring)
    } else {
        Stroke::new(1.0_f32, ui_theme.border)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, 7.0, bg);
    painter.rect_stroke(rect, 7.0, border, egui::StrokeKind::Inside);

    // Header row: Style Name + Active badge
    let header_y = rect.top() + 13.0;
    let max_title_w = card_w - if selected { 62.0 } else { 18.0 };
    let title_text = if style.name.chars().count() > 34 {
        let mut s: String = style.name.chars().take(33).collect();
        s.push('…');
        s
    } else {
        style.name.clone()
    };
    let title_galley = painter.layout(
        title_text,
        FontId::proportional(11.5),
        if selected { ui_theme.heading } else { ui_theme.on_surface },
        max_title_w,
    );
    painter.galley(
        Pos2::new(rect.left() + 9.0, header_y - title_galley.size().y * 0.5),
        title_galley,
        ui_theme.on_surface,
    );

    if selected {
        let badge = Rect::from_min_size(Pos2::new(rect.right() - 50.0, rect.top() + 5.5), Vec2::new(42.0, 15.0));
        painter.rect_filled(badge, 7.5, ui_theme.primary);
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Active",
            FontId::proportional(9.5),
            ui_theme.active_tab_fg,
        );
    }

    // Mini WYSIWYG structure preview sheet using this exact journal style
    let prev_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 24.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 19.0),
    );
    painter.rect_filled(prev_rect, 4.5, canvas_colors.sheet_bg);
    painter.rect_stroke(
        prev_rect,
        4.5,
        Stroke::new(0.7_f32, ui_theme.border),
        egui::StrokeKind::Inside,
    );
    let sample_page = build_style_preview_molecule(style.bond_length_px());
    render_style_preview(painter, prev_rect, &sample_page, style, canvas_colors, Some(0.42), false);

    // Compact spec caption under the mini preview
    let spec = format!(
        "{:.1} pt bond  ·  {:.2} pt line  ·  {} {:.0} pt",
        style.bond_length_pt,
        style.wireframe_thickness_pt,
        style.atom_font.label(),
        style.atom_font_size_pt,
    );
    painter.text(
        Pos2::new(rect.left() + 9.0, rect.bottom() - 9.5),
        Align2::LEFT_CENTER,
        spec,
        FontId::proportional(9.5),
        ui_theme.on_surface_muted,
    );
    painter.text(
        Pos2::new(rect.right() - 9.0, rect.bottom() - 9.5),
        Align2::RIGHT_CENTER,
        style.color_scheme.label(),
        FontId::proportional(9.5),
        ui_theme.on_surface_muted,
    );

    resp.clicked()
}

pub(super) fn icon_tool_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    tooltip: &str,
    theme: &ThemePalette,
) -> bool {
    icon_tool_button_sized(ui, icon, active, tooltip, Vec2::new(28.0, 28.0), theme)
}

pub(super) fn icon_tool_button_sized(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    tooltip: &str,
    size: Vec2,
    theme: &ThemePalette,
) -> bool {
    icon_tool_button_enabled(ui, icon, active, true, tooltip, size, theme)
}

pub(super) fn icon_tool_button_enabled(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    enabled: bool,
    tooltip: &str,
    size: Vec2,
    theme: &ThemePalette,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let fill = if !enabled {
        Color32::TRANSPARENT
    } else if active {
        theme.highlight_bg
    } else if resp.hovered() {
        theme.hover_bg
    } else {
        theme.button_bg
    };
    let stroke = if !enabled {
        Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(theme.border.r(), theme.border.g(), theme.border.b(), 120))
    } else if active {
        Stroke::new(1.35_f32, theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, theme.focus_ring)
    } else {
        Stroke::new(0.8_f32, theme.border)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
    if enabled {
        paint_tool_icon(ui.painter(), rect, icon, theme);
    } else {
        let mut muted_theme = *theme;
        muted_theme.on_surface = Color32::from_rgba_unmultiplied(
            theme.on_surface_muted.r(),
            theme.on_surface_muted.g(),
            theme.on_surface_muted.b(),
            120,
        );
        muted_theme.primary = muted_theme.on_surface;
        muted_theme.accent = muted_theme.on_surface;
        paint_tool_icon(ui.painter(), rect, icon, &muted_theme);
    }
    resp.on_hover_text(tooltip).clicked() && enabled
}

pub(super) fn icon_label_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    label: &str,
    active: bool,
    tooltip: &str,
    theme: &ThemePalette,
) -> bool {
    let font = FontId::proportional(11.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme.on_surface).size().x;
    let size = Vec2::new((26.0 + text_w + 8.0).max(52.0), 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if active {
        theme.highlight_bg
    } else if resp.hovered() {
        theme.hover_bg
    } else {
        theme.button_bg
    };
    let stroke = if active {
        Stroke::new(1.3_f32, theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, theme.focus_ring)
    } else {
        Stroke::new(0.8_f32, theme.border)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
    let ic_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 5.0, rect.center().y - 8.5),
        Vec2::splat(17.0),
    );
    paint_tool_icon(ui.painter(), ic_rect, icon, theme);
    ui.painter().text(
        Pos2::new(ic_rect.right() + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        if active { theme.heading } else { theme.on_surface },
    );
    resp.on_hover_text(tooltip).clicked()
}

pub(super) fn prop_grid(ui: &mut egui::Ui, id: &str, rows: &[(&str, String)], theme: &ThemePalette) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(Vec2::new(8.0, 2.0))
        .show(ui, |ui| {
            for (k, v) in rows {
                ui.label(egui::RichText::new(*k).size(11.0).color(theme.on_surface_muted));
                ui.label(egui::RichText::new(v).size(11.0).strong().color(theme.on_surface));
                ui.end_row();
            }
        });
}

/// Calculated isotope pattern of the molecular ion, as bars with their m/z and height.
pub(super) fn isotope_chart(ui: &mut egui::Ui, props: &MolecularProperties, theme: &ThemePalette) {
    let small = |text: String| egui::RichText::new(text).size(10.5).color(theme.on_surface_muted);
    let Some(peaks) = &props.pattern else {
        ui.label(small("No isotope pattern: an element has no natural isotopic composition.".into()));
        return;
    };
    ui.label(small(format!("Isotope pattern of {} (calculated)", props.ions.first().map_or("M", |i| i.0))));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let (Some(first), Some(last)) = (peaks.first(), peaks.last()) else { return };
    let span = (last.mass - first.mass).max(3.0);
    let base = rect.bottom() - 1.0;
    painter.line_segment(
        [Pos2::new(rect.left(), base), Pos2::new(rect.right(), base)],
        Stroke::new(1.0_f32, theme.border),
    );
    for p in peaks {
        let x = rect.left() + 8.0 + (rect.width() - 16.0) * ((p.mass - first.mass) / span) as f32;
        let top = base - (rect.height() - 4.0) * (p.height / 100.0) as f32;
        painter.line_segment([Pos2::new(x, base), Pos2::new(x, top)], Stroke::new(2.5_f32, theme.primary));
    }
    let mut shown: Vec<&Peak> = peaks.iter().filter(|p| p.height >= 1.0).collect();
    shown.sort_by(|a, b| b.height.total_cmp(&a.height));
    shown.truncate(6);
    shown.sort_by(|a, b| a.mass.total_cmp(&b.mass));
    let rows: Vec<(String, String)> =
        shown.iter().map(|p| (format!("m/z {:.4}", p.mass), format!("{:.1}%", p.height))).collect();
    let rows: Vec<(&str, String)> = rows.iter().map(|(a, b)| (a.as_str(), b.clone())).collect();
    prop_grid(ui, "isotope_grid", &rows, theme);
}

pub(super) fn paint_template_preview(
    painter: &egui::Painter,
    rect: Rect,
    tpl: &ChemTemplate,
    theme: &ThemePalette,
) {
    if tpl.atoms.is_empty() {
        return;
    }
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for a in &tpl.atoms {
        min_x = min_x.min(a.x);
        max_x = max_x.max(a.x);
        min_y = min_y.min(a.y);
        max_y = max_y.max(a.y);
    }
    let span_x = (max_x - min_x).max(0.8);
    let span_y = (max_y - min_y).max(0.8);
    let scale = (rect.width() / span_x).min(rect.height() / span_y) * 0.82;
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let map = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.center().x + (x - cx) * scale,
            rect.center().y + (y - cy) * scale,
        )
    };
    let s = Stroke::new(1.3_f32, theme.on_surface);
    for bd in &tpl.bonds {
        let p1 = map(tpl.atoms[bd.a].x, tpl.atoms[bd.a].y);
        let p2 = map(tpl.atoms[bd.b].x, tpl.atoms[bd.b].y);
        match bd.order {
            BondOrder::Double => {
                let d = (p2 - p1).normalized();
                let n = Vec2::new(-d.y, d.x) * 1.8;
                painter.line_segment([p1 + n, p2 + n], s);
                painter.line_segment([p1 - n, p2 - n], s);
            }
            BondOrder::Triple => {
                let d = (p2 - p1).normalized();
                let n = Vec2::new(-d.y, d.x) * 2.2;
                painter.line_segment([p1, p2], s);
                painter.line_segment([p1 + n, p2 + n], s);
                painter.line_segment([p1 - n, p2 - n], s);
            }
            _ => {
                painter.line_segment([p1, p2], s);
            }
        }
    }
    for a in &tpl.atoms {
        if a.element != "C" {
            let p = map(a.x, a.y);
            let col = lookup_element(a.element)
                .map(|e| e.color_for_bg(theme.is_dark, theme.on_surface))
                .unwrap_or(theme.on_surface);
            painter.circle_filled(p, 5.0, theme.surface);
            painter.text(p, Align2::CENTER_CENTER, a.element, FontId::proportional(9.5), col);
        }
    }
}

pub(super) fn point_in_polygon(p: Pos2, poly: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        if ((pi.y > p.y) != (pj.y > p.y))
            && (p.x < (pj.x - pi.x) * (p.y - pi.y) / ((pj.y - pi.y) + 1e-6) + pi.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}
