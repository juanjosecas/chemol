//! Dialogs shown when a file format cannot hold everything in the document.

use egui::{Align2, Context, RichText, Vec2};

use crate::theme::ThemePalette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossChoice {
    SaveProject,
    ExportAnyway,
    Cancel,
}

/// Ask what to do before writing a file that would drop `lost` content.
pub fn loss_dialog(
    ctx: &Context,
    theme: &ThemePalette,
    file_name: &str,
    lost: &[&str],
) -> Option<LossChoice> {
    let mut open = true;
    let mut choice = None;
    egui::Window::new("This Format Cannot Store Everything")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("{} will not include:", file_name))
                    .strong()
                    .size(13.5)
                    .color(theme.heading),
            );
            ui.add_space(4.0);
            for item in lost {
                ui.label(format!("•  {}", item));
            }
            ui.add_space(6.0);
            ui.label("Save a CheMol project to keep everything. An exported copy leaves the document marked as unsaved.");
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Save CheMol Project...").clicked() {
                    choice = Some(LossChoice::SaveProject);
                }
                if ui.button("Export Copy Anyway").clicked() {
                    choice = Some(LossChoice::ExportAnyway);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(LossChoice::Cancel);
                }
            });
        });
    if open {
        choice
    } else {
        Some(LossChoice::Cancel)
    }
}

/// Show a one-off notice. Returns true once the user dismisses it.
pub fn notice_dialog(ctx: &Context, message: &str) -> bool {
    let mut open = true;
    let mut dismissed = false;
    egui::Window::new("Import Notice")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.label(message);
            ui.add_space(8.0);
            dismissed = ui.button("OK").clicked();
        });
    dismissed || !open
}
