//! List of the problems found in a structure.

use egui::{Context, RichText};

use crate::theme::ThemePalette;
use crate::validate::{Issue, Severity};

/// Show the list and return the problem that was clicked.
pub fn validation_window(ctx: &Context, open: &mut bool, issues: &[Issue], theme: &ThemePalette) -> Option<usize> {
    let mut chosen = None;
    egui::Window::new("Check Structure").open(open).default_width(340.0).show(ctx, |ui| {
        if issues.is_empty() {
            ui.label("No problems found on this page.");
            return;
        }
        let errors = issues.iter().filter(|i| i.severity == Severity::Error).count();
        ui.label(format!("{errors} error(s), {} warning(s). Click one to go to it.", issues.len() - errors));
        ui.separator();
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for (i, issue) in issues.iter().enumerate() {
                let (tag, color) = match issue.severity {
                    Severity::Error => ("Error", theme.danger),
                    Severity::Warning => ("Warning", theme.warning),
                };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(tag).strong().size(11.0).color(color));
                    if ui.selectable_label(false, &issue.message).clicked() {
                        chosen = Some(i);
                    }
                });
            }
        });
    });
    chosen
}
