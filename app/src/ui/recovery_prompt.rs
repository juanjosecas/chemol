//! Offer to recover work after an unexpected exit.

use egui::{Align2, Context, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryChoice {
    Recover,
    Discard,
    Later,
}

pub fn recovery_dialog(ctx: &Context, description: &str, remaining: usize) -> Option<RecoveryChoice> {
    let mut choice = None;
    egui::Window::new("Recover Unsaved Work")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(400.0)
        .show(ctx, |ui| {
            ui.label("CheMol closed before this document was saved:");
            ui.add_space(4.0);
            ui.strong(description);
            if remaining > 1 {
                ui.label(format!("There are {} more after this one.", remaining - 1));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Recover").clicked() {
                    choice = Some(RecoveryChoice::Recover);
                }
                if ui.button("Ask Me Next Time").clicked() {
                    choice = Some(RecoveryChoice::Later);
                }
                if ui.button("Delete This Copy").clicked() {
                    choice = Some(RecoveryChoice::Discard);
                }
            });
        });
    choice
}
