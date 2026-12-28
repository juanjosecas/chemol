//! Dialog for configuring the active document's canvas/paper size and global default.

use egui::{Context, RichText, Stroke, Vec2};

use crate::model::{CanvasSize, DocumentUnit, PT_TO_PX, PageOrientation, PaperPreset};
use crate::theme::ThemePalette;

/// User action emitted by the Page & Canvas Size modal.
pub enum CanvasSizeAction {
    ApplyToDocument,
    SetAsGlobalDefault,
    Cancel,
}

/// Show the Page & Canvas Size configuration window.
pub fn canvas_size_window(
    ctx: &Context,
    open: &mut bool,
    draft: &mut CanvasSize,
    unit: &mut DocumentUnit,
    theme: &ThemePalette,
) -> Option<CanvasSizeAction> {
    let mut action = None;
    egui::Window::new("Page & Canvas Size")
        .open(open)
        .resizable(false)
        .default_width(430.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Paper / Canvas Preset")
                    .strong()
                    .size(12.0)
                    .color(theme.heading),
            );
            ui.add_space(4.0);

            egui::ComboBox::from_id_salt("canvas_size_preset_combo")
                .width(260.0)
                .selected_text(draft.preset.label())
                .show_ui(ui, |ui| {
                    for &preset in PaperPreset::ALL {
                        if ui
                            .selectable_label(draft.preset == preset, preset.label())
                            .clicked()
                        {
                            *draft = CanvasSize::from_preset(preset, draft.orientation);
                        }
                    }
                });

            ui.add_space(8.0);
            ui.add_enabled_ui(draft.preset != PaperPreset::DefaultCompact, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Orientation:");
                    for &orient in &[PageOrientation::Portrait, PageOrientation::Landscape] {
                        if ui
                            .selectable_label(draft.orientation == orient, orient.label())
                            .clicked()
                        {
                            draft.orientation = orient;
                        }
                    }
                });
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label("Display Units:");
                for &u in &[DocumentUnit::Cm, DocumentUnit::Inch, DocumentUnit::Pt] {
                    if ui.selectable_label(*unit == u, u.label()).clicked() {
                        *unit = u;
                    }
                }
            });

            ui.add_space(6.0);
            let (w_pt, h_pt) = draft.size_pt();
            let (w_px, h_px) = draft.world_size();

            if draft.preset == PaperPreset::Custom {
                let mut w_disp = unit.from_pt(draft.custom_width_pt, 15.33);
                let mut h_disp = unit.from_pt(draft.custom_height_pt, 15.33);
                let step = match unit {
                    DocumentUnit::Cm => 0.5_f64,
                    DocumentUnit::Inch => 0.25_f64,
                    DocumentUnit::Pt | DocumentUnit::BondLenPct => 5.0_f64,
                };
                let (min_v, max_v) = match unit {
                    DocumentUnit::Cm => (2.5_f64, 200.0_f64),
                    DocumentUnit::Inch => (1.0_f64, 80.0_f64),
                    DocumentUnit::Pt | DocumentUnit::BondLenPct => (72.0_f64, 6000.0_f64),
                };
                egui::Grid::new("canvas_custom_size_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(format!("Width ({}):", unit.label()));
                        if ui
                            .add(
                                egui::DragValue::new(&mut w_disp)
                                    .speed(step * 0.2)
                                    .range(min_v..=max_v)
                                    .max_decimals(2),
                            )
                            .changed()
                        {
                            draft.custom_width_pt = unit.to_pt(w_disp, 15.33).clamp(72.0, 6000.0);
                        }
                        ui.end_row();

                        ui.label(format!("Height ({}):", unit.label()));
                        if ui
                            .add(
                                egui::DragValue::new(&mut h_disp)
                                    .speed(step * 0.2)
                                    .range(min_v..=max_v)
                                    .max_decimals(2),
                            )
                            .changed()
                        {
                            draft.custom_height_pt = unit.to_pt(h_disp, 15.33).clamp(72.0, 6000.0);
                        }
                        ui.end_row();
                    });
            } else {
                let w_disp = unit.from_pt(w_pt, 15.33);
                let h_disp = unit.from_pt(h_pt, 15.33);
                ui.label(
                    RichText::new(format!(
                        "Dimensions: {:.2} × {:.2} {}  ({:.0} × {:.0} world px @ {} px/pt)",
                        w_disp,
                        h_disp,
                        unit.label(),
                        w_px,
                        h_px,
                        PT_TO_PX
                    ))
                    .size(11.5)
                    .color(theme.on_surface_muted),
                );
            }

            if draft.preset == PaperPreset::Custom {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(format!(
                        "Effective sheet: {:.0} × {:.0} pt  ({:.0} × {:.0} world px)",
                        w_pt, h_pt, w_px, h_px
                    ))
                    .size(11.0)
                    .color(theme.on_surface_muted),
                );
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .button("Set as Global Default")
                    .on_hover_text("Save this canvas size as the default for new documents and startup")
                    .clicked()
                {
                    action = Some(CanvasSizeAction::SetAsGlobalDefault);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        action = Some(CanvasSizeAction::Cancel);
                    }
                    let apply_btn = egui::Button::new(
                        RichText::new("Apply").strong().color(theme.active_tab_fg),
                    )
                    .fill(theme.primary)
                    .stroke(Stroke::new(1.0_f32, theme.primary))
                    .min_size(Vec2::new(68.0, 26.0));
                    if ui
                        .add(apply_btn)
                        .on_hover_text("Apply this canvas size to the active document")
                        .clicked()
                    {
                        action = Some(CanvasSizeAction::ApplyToDocument);
                    }
                });
            });
        });
    action
}
