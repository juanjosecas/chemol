//! Dialog displaying the generated IUPAC systematic name or an explicit error.

use egui::{Context, RichText};

use crate::nomenclature::{IupacResult, NomenclatureError};
use crate::theme::ThemePalette;

/// User actions emitted by the IUPAC Nomenclature window.
pub enum IupacAction {
    CopyName(String),
    CopySmiles(String),
    InsertBelowStructure(String),
    Regenerate,
}

/// Show the IUPAC nomenclature dialog and return any requested action.
pub fn iupac_window(
    ctx: &Context,
    open: &mut bool,
    outcome: Option<&Result<IupacResult, NomenclatureError>>,
    theme: &ThemePalette,
) -> Option<IupacAction> {
    let mut action = None;
    egui::Window::new("Generate IUPAC Name")
        .open(open)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            match outcome {
                None => {
                    ui.label("Invoke Calculate > Generate IUPAC Name... to compute a name.");
                }
                Some(Ok(res)) => {
                    ui.label(
                        RichText::new(format!("Scope: {}", res.scope_label))
                            .size(11.5)
                            .color(theme.on_surface_muted),
                    );
                    ui.add_space(4.0);
                    ui.group(|ui| {
                        ui.set_min_width(396.0);
                        ui.label(
                            RichText::new(&res.name)
                                .strong()
                                .size(15.0)
                                .color(theme.heading),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("SMILES:").strong().size(11.5));
                        ui.monospace(&res.smiles);
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(res.note)
                            .small()
                            .color(theme.on_surface_muted),
                    );
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Copy IUPAC Name").clicked() {
                            action = Some(IupacAction::CopyName(res.name.clone()));
                        }
                        if ui.button("Insert Below").clicked() {
                            action = Some(IupacAction::InsertBelowStructure(res.name.clone()));
                        }
                        if ui.button("Copy SMILES").clicked() {
                            action = Some(IupacAction::CopySmiles(res.smiles.clone()));
                        }
                        if ui.button("Recalculate").clicked() {
                            action = Some(IupacAction::Regenerate);
                        }
                    });
                }
                Some(Err(err)) => {
                    ui.label(
                        RichText::new("Could not generate IUPAC name")
                            .strong()
                            .size(13.0)
                            .color(theme.danger),
                    );
                    ui.add_space(4.0);
                    ui.label(err.to_string());
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("Try Again").clicked() {
                            action = Some(IupacAction::Regenerate);
                        }
                    });
                }
            }
        });
    action
}
