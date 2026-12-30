//! Dialogs that belong to the main window.

use super::*;

impl MolSketchApp {
    pub(super) fn draw_splash_banner(&mut self, ctx: &Context) {
        let Some(until) = self.splash_until else {
            return;
        };
        let now = std::time::Instant::now();
        if now >= until || ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Escape)) {
            self.splash_until = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
        let theme = self.theme_palette();
        egui::Area::new(egui::Id::new("chemol_splash_banner"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .fill(theme.surface)
                    .stroke(egui::Stroke::new(1.5_f32, theme.accent))
                    .corner_radius(10.0_f32)
                    .inner_margin(egui::Margin::symmetric(36, 24))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("CheMol")
                                    .size(28.0_f32)
                                    .strong()
                                    .color(theme.heading),
                            );
                            ui.add_space(4.0_f32);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Chemical Structure & Reaction Editor  •  v{}",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(12.5_f32)
                                .color(theme.on_surface_muted),
                            );
                            ui.add_space(10.0_f32);
                            ui.label(
                                egui::RichText::new("Click anywhere or press Esc to continue")
                                    .small()
                                    .color(theme.on_surface_muted),
                            );
                        });
                    });
            });
    }

    pub(super) fn draw_modals(&mut self, ctx: &Context) {
        self.draw_recovery_prompt(ctx);
        self.draw_validation(ctx);
        self.draw_iupac_dialog(ctx);
        self.draw_canvas_size_dialog(ctx);
        if self.about_open {
            about::about_window(ctx, &mut self.about_open);
        }
        let theme = self.theme_palette();

        // 0. Interface Theme & Palettes Modal
        if self.theme_dialog_open {
            let mut open = self.theme_dialog_open;
            let mut save_as_default = false;
            let mut close_now = false;
            egui::Window::new("Interface Theme & Color Palettes")
                .open(&mut open)
                .resizable(true)
                .default_width(720.0)
                .default_height(530.0)
                .show(ctx, |ui| {
                    // Top visualization mode selector: Original | Light | Dark
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Display Mode:").strong().size(12.5));
                        ui.add_space(6.0);
                        for &mode in UiThemeMode::ALL {
                            let active = self.ui_theme.mode == mode;
                            let label = match mode {
                                UiThemeMode::Original => "Original (Classic)",
                                UiThemeMode::Light => "Light (Claro)",
                                UiThemeMode::Dark => "Dark (Oscuro)",
                            };
                            let fill = if active {
                                theme.active_tab_bg
                            } else {
                                theme.inactive_tab_bg
                            };
                            let fg = if active {
                                theme.active_tab_fg
                            } else {
                                theme.on_surface
                            };
                            let btn = egui::Button::new(
                                egui::RichText::new(label).strong().size(12.0).color(fg),
                            )
                            .fill(fill)
                            .stroke(Stroke::new(
                                if active { 1.4 } else { 0.8_f32 },
                                if active { theme.focus_ring } else { theme.border_strong },
                            ))
                            .min_size(Vec2::new(124.0, 26.0));
                            if ui.add(btn).clicked() {
                                self.ui_theme.mode = mode;
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.separator();

                    egui::ScrollArea::vertical()
                        .max_height(330.0)
                        .show(ui, |ui| {
                            match self.ui_theme.mode {
                                UiThemeMode::Original => {
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new("Original Scientific Desktop Look")
                                            .strong()
                                            .size(13.0)
                                            .color(theme.heading),
                                    );
                                    ui.label(
                                        egui::RichText::new(
                                            "Classic neutral cool-gray toolbars with lime active-mode tabs, warm yellow tool highlights, and crisp white paper canvas.",
                                        )
                                        .size(11.5)
                                        .color(theme.on_surface_muted),
                                    );
                                    ui.add_space(8.0);
                                    let orig = ThemePalette::original();
                                    draw_palette_card(
                                        ui,
                                        "Original (Classic Desktop)",
                                        "Default scientific workspace palette",
                                        &orig,
                                        true,
                                        &theme,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(
                                            "Switch to Light (Claro) or Dark (Oscuro) above to browse Catppuccin, Nord, Gruvbox, Dracula, Solarized, Tokyo Night, One, Material/Fluent, and scientific palettes.",
                                        )
                                        .size(11.0)
                                        .italics()
                                        .color(theme.on_surface_muted),
                                    );
                                }
                                UiThemeMode::Light => {
                                    for group in [PaletteGroup::DesignSystem, PaletteGroup::Evocative] {
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new(group.label())
                                                .strong()
                                                .size(12.0)
                                                .color(theme.heading),
                                        );
                                        ui.add_space(4.0);
                                        let items: Vec<LightPalette> = LightPalette::ALL
                                            .iter()
                                            .copied()
                                            .filter(|p| p.group() == group)
                                            .collect();
                                        egui::Grid::new(format!("light_pal_grid_{:?}", group))
                                            .num_columns(2)
                                            .spacing(Vec2::new(8.0, 8.0))
                                            .show(ui, |ui| {
                                                for (i, lp) in items.iter().enumerate() {
                                                    let pal = ThemePalette::from_light(*lp);
                                                    let selected = self.ui_theme.light_palette == *lp;
                                                    if draw_palette_card(
                                                        ui,
                                                        lp.name(),
                                                        lp.description(),
                                                        &pal,
                                                        selected,
                                                        &theme,
                                                    ) {
                                                        self.ui_theme.light_palette = *lp;
                                                    }
                                                    if i % 2 == 1 {
                                                        ui.end_row();
                                                    }
                                                }
                                            });
                                        ui.add_space(6.0);
                                    }
                                }
                                UiThemeMode::Dark => {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(
                                            &mut self.ui_theme.adapt_dark_canvas,
                                            "Adapt drawing canvas to dark theme (uncheck for white paper print preview)",
                                        );
                                    });
                                    ui.add_space(4.0);
                                    for group in [PaletteGroup::DesignSystem, PaletteGroup::Evocative] {
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new(group.label())
                                                .strong()
                                                .size(12.0)
                                                .color(theme.heading),
                                        );
                                        ui.add_space(4.0);
                                        let items: Vec<DarkPalette> = DarkPalette::ALL
                                            .iter()
                                            .copied()
                                            .filter(|p| p.group() == group)
                                            .collect();
                                        egui::Grid::new(format!("dark_pal_grid_{:?}", group))
                                            .num_columns(2)
                                            .spacing(Vec2::new(8.0, 8.0))
                                            .show(ui, |ui| {
                                                for (i, dp) in items.iter().enumerate() {
                                                    let pal = ThemePalette::from_dark(*dp);
                                                    let selected = self.ui_theme.dark_palette == *dp;
                                                    if draw_palette_card(
                                                        ui,
                                                        dp.name(),
                                                        dp.description(),
                                                        &pal,
                                                        selected,
                                                        &theme,
                                                    ) {
                                                        self.ui_theme.dark_palette = *dp;
                                                    }
                                                    if i % 2 == 1 {
                                                        ui.end_row();
                                                    }
                                                }
                                            });
                                        ui.add_space(6.0);
                                    }
                                }
                            }
                        });

                    ui.separator();

                    // Live Semantic Role Tokens Strip
                    let live_pal = self.ui_theme.resolve();
                    ui.label(
                        egui::RichText::new(format!(
                            "Active Semantic Tokens — {}",
                            self.ui_theme.display_name()
                        ))
                        .strong()
                        .size(11.5)
                        .color(theme.heading),
                    );
                    ui.add_space(3.0);
                    egui::Frame::new()
                        .fill(theme.surface)
                        .stroke(Stroke::new(0.8_f32, theme.border))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::Grid::new("semantic_tokens_grid")
                                .num_columns(5)
                                .spacing(Vec2::new(10.0, 4.0))
                                .show(ui, |ui| {
                                    for (idx, (role, col)) in live_pal.semantic_tokens().iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                                            let (sw, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
                                            ui.painter().rect_filled(sw, 2.0, *col);
                                            ui.painter().rect_stroke(
                                                sw,
                                                2.0,
                                                Stroke::new(0.7_f32, theme.border_strong),
                                                egui::StrokeKind::Inside,
                                            );
                                            ui.label(
                                                egui::RichText::new(*role)
                                                    .size(10.5)
                                                    .color(theme.on_surface),
                                            )
                                            .on_hover_text(hex_color(*col));
                                        });
                                        if (idx + 1) % 5 == 0 {
                                            ui.end_row();
                                        }
                                    }
                                });
                        });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Save as Default").clicked() {
                            save_as_default = true;
                        }
                        if ui.button("Reset to Original").clicked() {
                            self.ui_theme = UiThemeConfig::default();
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                close_now = true;
                            }
                        });
                    });
                });
            if save_as_default {
                self.save_display_options();
            }
            if close_now {
                open = false;
            }
            self.theme_dialog_open = open;
        }

        // 1. Periodic Table Modal (F7)
        if self.periodic_table_open {
            let mut open = self.periodic_table_open;
            let mut close_now = false;
            let pt_text_col = if theme.is_dark { theme.on_surface } else { Color32::BLACK };
            egui::Window::new("Periodic Table of Elements")
                .open(&mut open)
                .resizable(false)
                .default_width(720.0)
                .show(ctx, |ui| {
                    // Hovered element details banner
                    if let Some(info) = ELEMENTS.iter().find(|e| e.z == self.pt_hover_z) {
                        egui::Frame::new()
                            .fill(info.category.tile_color_for_theme(theme.is_dark))
                            .stroke(Stroke::new(1.0_f32, theme.border_strong))
                            .corner_radius(CornerRadius::same(4))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(format!("{}  {}", info.z, info.symbol))
                                            .strong()
                                            .size(20.0)
                                            .color(pt_text_col),
                                    );
                                    ui.separator();
                                    ui.vertical(|ui| {
                                        ui.label(
                                            egui::RichText::new(format!("{} ({})", info.name, info.category.label()))
                                                .strong()
                                                .size(13.0)
                                                .color(pt_text_col),
                                        );
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "Atomic Mass: {:.4}   |   Valences: {:?}   |   Electronegativity: {:.2}   |   Radius: {:.2} Å",
                                                info.atomic_weight, info.valences, info.electronegativity, info.atomic_radius
                                            ))
                                            .size(11.5)
                                            .color(pt_text_col),
                                        );
                                    });
                                });
                            });
                    }
                    ui.add_space(6.0);

                    let cell_size = Vec2::new(36.0, 34.0);
                    let mut chosen: Option<&'static str> = None;
                    for row in 1..=10u8 {
                        if row == 8 {
                            ui.add_space(6.0);
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 2.0);
                            for col in 1..=18u8 {
                                if let Some(el) = ELEMENTS.iter().find(|e| e.period == row && e.group == col) {
                                    let is_cur = self.active_element == el.symbol;
                                    let btn = egui::Button::new(
                                        egui::RichText::new(format!("{}\n{}", el.z, el.symbol))
                                            .size(10.0)
                                            .strong()
                                            .color(pt_text_col),
                                    )
                                    .fill(if is_cur {
                                        theme.highlight_bg
                                    } else {
                                        el.category.tile_color_for_theme(theme.is_dark)
                                    })
                                    .stroke(Stroke::new(
                                        if is_cur { 1.6 } else { 0.6_f32 },
                                        if is_cur { theme.focus_ring } else { theme.border_strong },
                                    ))
                                    .min_size(cell_size);
                                    let resp = ui.add(btn);
                                    if resp.hovered() {
                                        self.pt_hover_z = el.z;
                                    }
                                    if resp.clicked() {
                                        chosen = Some(el.symbol);
                                    }
                                } else {
                                    ui.allocate_space(cell_size);
                                }
                            }
                        });
                    }

                    if let Some(sym) = chosen {
                        self.active_element = sym.into();
                        self.mode = AppMode::Structure;
                        self.struct_tool = StructureTool::DrawNormal;
                        self.status_msg = format!("Selected element {} from Periodic Table", sym);
                        close_now = true;
                    }
                });
            if close_now {
                open = false;
            }
            self.periodic_table_open = open;
        }

        // 2. Template Window Modal (F5) with 6 categories & live mini-render previews
        if self.template_window_open {
            let mut open = self.template_window_open;
            let mut chosen_id: Option<String> = None;
            egui::Window::new("Template Window (F5)")
                .open(&mut open)
                .default_width(540.0)
                .default_height(400.0)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for &cat in TemplateCategory::ALL {
                            if ui.selectable_label(self.template_category == cat, cat.label()).clicked() {
                                self.template_category = cat;
                            }
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        egui::Grid::new("tpl_grid").spacing(Vec2::new(8.0, 8.0)).show(ui, |ui| {
                            let items: Vec<&ChemTemplate> = self
                                .templates
                                .iter()
                                .filter(|t| t.category == self.template_category)
                                .collect();
                            for (i, tpl) in items.iter().enumerate() {
                                let selected = self.active_template_id == tpl.id;
                                let (rect, resp) = ui.allocate_exact_size(Vec2::new(118.0, 86.0), Sense::click());
                                let fill = if selected {
                                    theme.highlight_bg
                                } else if resp.hovered() {
                                    theme.hover_bg
                                } else {
                                    theme.surface
                                };
                                ui.painter().rect_filled(rect, 4.0, fill);
                                ui.painter().rect_stroke(
                                    rect,
                                    4.0,
                                    Stroke::new(
                                        if selected { 1.5 } else { 0.8_f32 },
                                        if selected { theme.focus_ring } else { theme.border_strong },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                // Mini structure preview inside card
                                paint_template_preview(
                                    ui.painter(),
                                    rect.shrink2(Vec2::new(10.0, 14.0)).translate(Vec2::new(0.0, -7.0)),
                                    tpl,
                                    &theme,
                                );
                                ui.painter().text(
                                    Pos2::new(rect.center().x, rect.bottom() - 10.0),
                                    Align2::CENTER_CENTER,
                                    tpl.name,
                                    FontId::proportional(10.5),
                                    theme.on_surface,
                                );
                                if resp.clicked() {
                                    chosen_id = Some(tpl.id.into());
                                }
                                if (i + 1) % 4 == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                    });
                });
            if let Some(tid) = chosen_id {
                self.active_template_id = tid;
                self.mode = AppMode::Structure;
                self.struct_tool = StructureTool::PlaceTemplate;
                if let Some(t) = self.active_template() {
                    self.status_msg = format!("Template selected: {} — click canvas, atom, or bond", t.name);
                }
                open = false;
            }
            self.template_window_open = open;
        }

        // 3. Atom Properties Modal (ranges: Valence 0..8, Charge -8..8, Isotope 1..999)
        if let Some(aid) = self.editing_atom_id {
            let mut open = true;
            let mut apply = false;
            let mut cur_charge = 0i8;
            let mut cur_radical = RadicalKind::None;
            let mut cur_hpos = HydrogenPos::Auto;
            if let Some(a) = self.doc.page().find_atom(aid) {
                cur_charge = a.charge;
                cur_radical = a.radical;
                cur_hpos = a.h_pos;
            } else {
                open = false;
            }

            if open {
                egui::Window::new("Atom Properties")
                    .open(&mut open)
                    .resizable(false)
                    .show(ctx, |ui| {
                        egui::Grid::new("atom_prop_grid").num_columns(2).spacing(Vec2::new(10.0, 6.0)).show(ui, |ui| {
                            ui.label("Symbol / Custom Label:");
                            ui.text_edit_singleline(&mut self.atom_edit_label);
                            ui.end_row();

                            ui.label(format!("Formal Charge ({}..{}):", CHARGE_MIN, CHARGE_MAX));
                            ui.add(egui::DragValue::new(&mut cur_charge).range(CHARGE_MIN..=CHARGE_MAX));
                            ui.end_row();

                            ui.label(format!("Isotope ({}..{}):", ISOTOPE_MIN, ISOTOPE_MAX));
                            ui.text_edit_singleline(&mut self.atom_edit_isotope);
                            ui.end_row();

                            ui.label(format!("Explicit Valence ({}..{}):", VALENCE_MIN, VALENCE_MAX));
                            ui.text_edit_singleline(&mut self.atom_edit_valence);
                            ui.end_row();

                            ui.label("Radical:");
                            egui::ComboBox::from_id_salt("atom_rad_combo")
                                .selected_text(cur_radical.label())
                                .show_ui(ui, |ui| {
                                    for rk in [
                                        RadicalKind::None,
                                        RadicalKind::Monoradical,
                                        RadicalKind::SingletBiradical,
                                        RadicalKind::TripletBiradical,
                                        RadicalKind::RadicalCation,
                                        RadicalKind::RadicalAnion,
                                    ] {
                                        ui.selectable_value(&mut cur_radical, rk, rk.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Hydrogen Position:");
                            egui::ComboBox::from_id_salt("atom_hpos_combo")
                                .selected_text(format!("{:?}", cur_hpos))
                                .show_ui(ui, |ui| {
                                    for hp in [
                                        HydrogenPos::Auto,
                                        HydrogenPos::Left,
                                        HydrogenPos::Right,
                                        HydrogenPos::Top,
                                        HydrogenPos::Bottom,
                                    ] {
                                        ui.selectable_value(&mut cur_hpos, hp, format!("{:?}", hp));
                                    }
                                });
                            ui.end_row();

                            ui.label("Atom Number:");
                            ui.text_edit_singleline(&mut self.atom_edit_number);
                            ui.end_row();
                        });

                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Apply").clicked() {
                                apply = true;
                            }
                            if ui.button("Cancel").clicked() {
                                self.editing_atom_id = None;
                            }
                        });
                    });

                // Live-sync drag/combo values on the atom when Apply is pressed
                if apply {
                    self.push_undo();
                    let lbl = self.atom_edit_label.trim().to_string();
                    let iso = self
                        .atom_edit_isotope
                        .trim()
                        .parse::<u16>()
                        .ok()
                        .map(|v| v.clamp(ISOTOPE_MIN, ISOTOPE_MAX));
                    let val = self
                        .atom_edit_valence
                        .trim()
                        .parse::<u8>()
                        .ok()
                        .map(|v| v.clamp(VALENCE_MIN, VALENCE_MAX));
                    let num = self.atom_edit_number.trim().parse::<u32>().ok();

                    if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                        if let Some(el) = lookup_element(&lbl) {
                            a.set_element(el.symbol);
                            a.custom_label = None;
                        } else if !lbl.is_empty() {
                            a.custom_label = Some(lbl);
                        }
                        a.set_charge(cur_charge.clamp(CHARGE_MIN, CHARGE_MAX));
                        a.isotope = iso;
                        a.set_explicit_valence(val);
                        a.set_radical(cur_radical);
                        a.h_pos = cur_hpos;
                        a.atom_number = num;
                    }
                    self.editing_atom_id = None;
                    self.status_msg = "Updated atom properties".into();
                } else if !open {
                    self.editing_atom_id = None;
                } else if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                    // Keep combo/drag changes live while dialog is open
                    a.set_charge(cur_charge);
                    a.set_radical(cur_radical);
                    a.h_pos = cur_hpos;
                }
            } else {
                self.editing_atom_id = None;
            }
        }

        // 4. SMILES Import / Export Modal
        if self.smiles_dialog_open {
            let mut open = self.smiles_dialog_open;
            let mut close_now = false;
            egui::Window::new("Structure from SMILES / Generate SMILES")
                .open(&mut open)
                .default_width(460.0)
                .show(ctx, |ui| {
                    ui.label("Enter SMILES string:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.smiles_input)
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Monospace),
                    );
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Examples:");
                        for (name, smi) in [
                            ("Aspirin", "CC(=O)Oc1ccccc1C(=O)O"),
                            ("Ibuprofen", "CC(C)Cc1ccc(C(C)C(=O)O)cc1"),
                            ("Paracetamol", "CC(=O)Nc1ccc(O)cc1"),
                            ("Dopamine", "NCCc1ccc(O)c(O)c1"),
                            ("Ethanol", "CCO"),
                            ("Benzene", "c1ccccc1"),
                        ] {
                            if ui.small_button(name).clicked() {
                                self.smiles_input = smi.into();
                            }
                        }
                    });
                    if let Some(ref err) = self.smiles_error {
                        ui.label(egui::RichText::new(err).color(theme.danger));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Insert onto Page").clicked() {
                            self.push_undo();
                            let bl = self.doc.style.bond_length_px();
                            match import_smiles(self.doc.page_mut(), &self.smiles_input, 410.0, 275.0, bl) {
                                Ok(read) => {
                                    self.selected_atoms = read.ids.into_iter().collect();
                                    self.smiles_error = None;
                                    self.status_msg = "Imported structure from SMILES".into();
                                    self.import_notice = lost_stereo_notice(read.lost_stereo);
                                    close_now = true;
                                }
                                Err(e) => {
                                    self.undo_stack.pop();
                                    self.smiles_error = Some(e);
                                }
                            }
                        }
                        if ui.button("Replace Page").clicked() {
                            self.push_undo();
                            let name = self.doc.page().name.clone();
                            *self.doc.page_mut() = Page::new(name);
                            let bl = self.doc.style.bond_length_px();
                            match import_smiles(self.doc.page_mut(), &self.smiles_input, 410.0, 275.0, bl) {
                                Ok(read) => {
                                    self.selected_atoms = read.ids.into_iter().collect();
                                    self.smiles_error = None;
                                    self.status_msg = "Replaced page from SMILES".into();
                                    self.import_notice = lost_stereo_notice(read.lost_stereo);
                                    close_now = true;
                                }
                                Err(e) => {
                                    self.undo();
                                    self.smiles_error = Some(e);
                                }
                            }
                        }
                        if ui.button("Generate from Current").clicked() {
                            self.smiles_input = export_smiles(self.doc.page(), &self.selected_atoms);
                            self.smiles_error = None;
                        }
                    });
                });
            if close_now {
                open = false;
            }
            self.smiles_dialog_open = open;
        }

        // 5. MOL (V2000) Import / Export Modal
        if self.mol_dialog_open {
            let mut open = self.mol_dialog_open;
            let mut close_now = false;
            egui::Window::new("MDL Molfile (V2000) Import / Export")
                .open(&mut open)
                .default_width(520.0)
                .default_height(380.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Generate MOL from Page").clicked() {
                            self.refresh_mol_buffer();
                        }
                        if ui.button("Import MOL to Page").clicked() {
                            self.push_undo();
                            let bl = self.doc.style.bond_length_px();
                            match import_mol_v2000(self.doc.page_mut(), &self.mol_buffer, 410.0, 275.0, bl) {
                                Ok(ids) => {
                                    self.selected_atoms = ids.into_iter().collect();
                                    self.mol_error = None;
                                    self.status_msg = "Imported MOL structure".into();
                                    close_now = true;
                                }
                                Err(e) => {
                                    self.undo_stack.pop();
                                    self.mol_error = Some(e);
                                }
                            }
                        }
                        if ui.button("Copy MOL").clicked() {
                            ctx.copy_text(self.mol_buffer.clone());
                            self.status_msg = "Copied MOL V2000 to clipboard".into();
                        }
                    });
                    if let Some(ref err) = self.mol_error {
                        ui.label(egui::RichText::new(err).color(theme.danger));
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.mol_buffer)
                                .desired_rows(18)
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
                });
            if close_now {
                open = false;
            }
            self.mol_dialog_open = open;
        }

        // 6. Document Style Settings Modal (File > Document Style > Settings)
        // Includes a per-style visual preview gallery for every preset + live WYSIWYG preview canvas
        if self.style_dialog_open {
            let mut open = self.style_dialog_open;
            let mut apply_now = false;
            let mut cancel_now = false;
            let mut open_save_style = false;
            let mut open_guidelines = false;
            let presets = self.all_available_presets();
            let preview_colors = self.ui_theme.canvas_colors();
            let screen = ctx.screen_rect();
            let max_win_w = (screen.width() - 32.0).max(820.0).floor();
            let max_win_h = (screen.height() - 48.0).max(460.0).floor();

            egui::Window::new("Document Style Settings")
                .open(&mut open)
                .resizable(true)
                .default_pos(Pos2::new(150.0, 52.0))
                .default_size(Vec2::new(920.0_f32.min(max_win_w), 620.0_f32.min(max_win_h)))
                .min_width(820.0)
                .min_height(460.0)
                .max_width(max_win_w)
                .max_height(max_win_h)
                .show(ctx, |ui| {
                    // Top preset dropdown bar (preserved) + active style summary
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Journal style preset:").strong());
                        egui::ComboBox::from_id_salt("journal_preset_combo")
                            .width(275.0)
                            .selected_text(&self.style_preset_selection)
                            .show_ui(ui, |ui| {
                                for preset in &presets {
                                    if ui
                                        .selectable_label(self.style_preset_selection == preset.name, &preset.name)
                                        .clicked()
                                    {
                                        self.style_preset_selection = preset.name.clone();
                                        self.style_draft = preset.clone();
                                    }
                                }
                                ui.separator();
                                if ui
                                    .selectable_label(self.style_preset_selection == "Custom", "Custom")
                                    .clicked()
                                {
                                    self.style_preset_selection = "Custom".into();
                                    self.style_draft.name = "Custom".into();
                                }
                            });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!(
                                        "{} presets available — click any preview card to apply",
                                        presets.len()
                                    ))
                                    .size(11.0)
                                    .color(theme.on_surface_muted),
                                )
                                .truncate(),
                            );
                        });
                    });

                    ui.add_space(6.0);

                    // Two-column body: Left = Per-Style Visual Previewer Gallery, Right = Live Large Preview + Font/Size Settings
                    // Compute exact floored heights/widths so Frames and ScrollAreas inside the resizable Window
                    // never overshoot available space by sub-pixel stroke/margin rounding and ratchet the window wider or taller.
                    let body_height = (ui.available_height() - 56.0).clamp(280.0, 560.0).floor();
                    let left_col_w = 302.0_f32;

                    ui.horizontal_top(|ui| {
                        // LEFT COLUMN: Scrollable per-style preview cards (every journal style gets its own live previewer)
                        ui.vertical(|ui| {
                            ui.set_width(left_col_w);
                            ui.set_max_width(left_col_w);
                            ui.label(
                                egui::RichText::new("Journal Styles Gallery (Preview)")
                                    .strong()
                                    .size(12.0)
                                    .color(theme.heading),
                            );
                            ui.add_space(3.0);
                            egui::Frame::new()
                                .fill(theme.surface_muted)
                                .stroke(Stroke::new(1.0_f32, theme.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    let gallery_inner_w = left_col_w - 14.0;
                                    ui.set_width(gallery_inner_w);
                                    egui::ScrollArea::vertical()
                                        .id_salt("journal_style_gallery_scroll")
                                        .max_width(gallery_inner_w)
                                        .max_height((body_height - 44.0).max(200.0))
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
                                            for preset in &presets {
                                                let selected = self.style_preset_selection == preset.name;
                                                if draw_journal_style_preview_card(
                                                    ui,
                                                    preset,
                                                    selected,
                                                    &theme,
                                                    &preview_colors,
                                                ) {
                                                    self.style_preset_selection = preset.name.clone();
                                                    self.style_draft = preset.clone();
                                                }
                                            }
                                            if self.style_preset_selection == "Custom" {
                                                draw_journal_style_preview_card(
                                                    ui,
                                                    &self.style_draft,
                                                    true,
                                                    &theme,
                                                    &preview_colors,
                                                );
                                            }
                                        });
                                });
                        });

                        ui.add_space(6.0);

                        // RIGHT COLUMN: Live large preview + Font & Size editors + Publisher guideline
                        // Always reserve scrollbar width and exact integer frame margins so switching
                        // presets (with/without guidelines or long titles) never expands the window.
                        let right_col_w = (ui.available_width() - 2.0).max(420.0).floor();
                        let scroll_bar_w = ui.spacing().scroll.allocated_width().ceil();
                        let card_outer_w = (right_col_w - scroll_bar_w - 6.0).max(360.0).floor();
                        let card_inner_w = (card_outer_w - 18.0).max(320.0); // 8*2 inner_margin + 1*2 stroke

                        ui.vertical(|ui| {
                            ui.set_width(right_col_w);
                            ui.set_max_width(right_col_w);
                            egui::ScrollArea::vertical()
                                .id_salt("journal_style_editor_scroll")
                                .max_width(right_col_w)
                                .max_height(body_height)
                                .auto_shrink([false, false])
                                .scroll_bar_visibility(
                                    egui::scroll_area::ScrollBarVisibility::AlwaysVisible,
                                )
                                .show(ui, |ui| {
                                    // Live Interactive Style Preview Card
                                    egui::Frame::new()
                                        .fill(theme.surface)
                                        .stroke(Stroke::new(1.0_f32, theme.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.set_width(card_inner_w);
                                            ui.horizontal(|ui| {
                                                ui.set_width(card_inner_w);
                                                let controls_w = 248.0_f32;
                                                let title_w = (card_inner_w - controls_w).max(100.0);
                                                ui.allocate_ui_with_layout(
                                                    Vec2::new(title_w, 20.0),
                                                    egui::Layout::left_to_right(egui::Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(format!(
                                                                    "Live Preview — {}",
                                                                    self.style_draft.name
                                                                ))
                                                                .strong()
                                                                .size(12.5)
                                                                .color(theme.heading),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(&self.style_draft.name);
                                                    },
                                                );
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if ui
                                                        .selectable_label(!self.style_preview_true_scale, "Fit")
                                                        .on_hover_text("Auto-fit preview molecule to panel")
                                                        .clicked()
                                                    {
                                                        self.style_preview_true_scale = false;
                                                    }
                                                    if ui
                                                        .selectable_label(self.style_preview_true_scale, "1:1 Scale")
                                                        .on_hover_text("Show true relative bond length across journal styles")
                                                        .clicked()
                                                    {
                                                        self.style_preview_true_scale = true;
                                                    }
                                                    ui.separator();
                                                    if ui
                                                        .selectable_label(self.style_preview_use_current_page, "Current Page")
                                                        .on_hover_text("Preview using the active canvas molecule")
                                                        .clicked()
                                                    {
                                                        self.style_preview_use_current_page = true;
                                                    }
                                                    if ui
                                                        .selectable_label(!self.style_preview_use_current_page, "Sample")
                                                        .on_hover_text("Preview using benchmark chiral/aromatic/carbonyl molecule")
                                                        .clicked()
                                                    {
                                                        self.style_preview_use_current_page = false;
                                                    }
                                                });
                                            });

                                            ui.add_space(4.0);
                                            let prev_w = card_inner_w;
                                            let (prev_rect, _) =
                                                ui.allocate_exact_size(Vec2::new(prev_w, 162.0), Sense::hover());
                                            ui.painter().rect_filled(prev_rect, 6.0, preview_colors.sheet_bg);
                                            ui.painter().rect_stroke(
                                                prev_rect,
                                                6.0,
                                                Stroke::new(1.0_f32, theme.border_strong),
                                                egui::StrokeKind::Inside,
                                            );

                                            if self.style_preview_use_current_page {
                                                let ref_z = if self.style_preview_true_scale {
                                                    Some(0.85)
                                                } else {
                                                    None
                                                };
                                                render_style_preview(
                                                    ui.painter(),
                                                    prev_rect,
                                                    self.doc.page(),
                                                    &self.style_draft,
                                                    &preview_colors,
                                                    ref_z,
                                                    true,
                                                );
                                            } else {
                                                let sample_page =
                                                    build_style_preview_molecule(self.style_draft.bond_length_px());
                                                let ref_z = if self.style_preview_true_scale {
                                                    Some(0.92)
                                                } else {
                                                    None
                                                };
                                                render_style_preview(
                                                    ui.painter(),
                                                    prev_rect,
                                                    &sample_page,
                                                    &self.style_draft,
                                                    &preview_colors,
                                                    ref_z,
                                                    true,
                                                );
                                            }

                                            ui.add_space(4.0);
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "Bond: {:.1} pt  ·  Line: {:.2} pt  ·  Bold: {:.1} pt (Wedge {:.1} pt)  ·  Spacing: {:.1} pt  ·  Hash: {:.1} pt  ·  {} {:.1} pt  ·  {}",
                                                    self.style_draft.bond_length_pt,
                                                    self.style_draft.wireframe_thickness_pt,
                                                    self.style_draft.bold_bond_width_pt,
                                                    self.style_draft.bold_bond_width_pt * 1.5,
                                                    self.style_draft.bond_spacing_pt,
                                                    self.style_draft.hash_spacing_pt,
                                                    self.style_draft.atom_font.label(),
                                                    self.style_draft.atom_font_size_pt,
                                                    self.style_draft.color_scheme.label(),
                                                ))
                                                .size(10.5)
                                                .color(theme.on_surface_muted),
                                            );
                                        });

                                    ui.add_space(6.0);

                                    // Font Settings pane
                                    egui::Frame::new()
                                        .fill(theme.surface)
                                        .stroke(Stroke::new(1.0_f32, theme.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.set_width(card_inner_w);
                                            ui.label(egui::RichText::new("Font Settings").strong().size(12.0).color(theme.heading));
                                            ui.add_space(4.0);
                                            egui::Grid::new("font_settings_grid")
                                                .num_columns(2)
                                                .spacing(Vec2::new(14.0, 5.0))
                                                .show(ui, |ui| {
                                                    ui.label("Atom font type:");
                                                    egui::ComboBox::from_id_salt("atom_font_type_combo")
                                                        .width(180.0)
                                                        .selected_text(self.style_draft.atom_font.label())
                                                        .show_ui(ui, |ui| {
                                                            for &ft in AtomFontType::ALL {
                                                                if ui
                                                                    .selectable_label(self.style_draft.atom_font == ft, ft.label())
                                                                    .clicked()
                                                                {
                                                                    self.style_draft.atom_font = ft;
                                                                    self.style_preset_selection = "Custom".into();
                                                                    self.style_draft.name = "Custom".into();
                                                                }
                                                            }
                                                        });
                                                    ui.end_row();

                                                    ui.label("Atom font size (pt):");
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut self.style_draft.atom_font_size_pt)
                                                                .range(4.5..=28.0)
                                                                .speed(0.2)
                                                                .suffix(" pt"),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.end_row();
                                                });
                                        });

                                    ui.add_space(6.0);

                                    // Size Settings pane
                                    egui::Frame::new()
                                        .fill(theme.surface)
                                        .stroke(Stroke::new(1.0_f32, theme.border))
                                        .corner_radius(CornerRadius::same(8))
                                        .inner_margin(egui::Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.set_width(card_inner_w);
                                            ui.label(egui::RichText::new("Size Settings").strong().size(12.0).color(theme.heading));
                                            ui.add_space(4.0);
                                            let unit = self.style_draft.document_unit;
                                            let bl_pt = self.style_draft.bond_length_pt;
                                            let suffix = format!(" {}", unit.label());
                                            let len_unit = if unit == DocumentUnit::BondLenPct {
                                                DocumentUnit::Pt
                                            } else {
                                                unit
                                            };
                                            let len_suffix = format!(" {}", len_unit.label());

                                            egui::Grid::new("size_settings_grid")
                                                .num_columns(3)
                                                .spacing(Vec2::new(12.0, 5.0))
                                                .show(ui, |ui| {
                                                    ui.label("Document Unit:");
                                                    egui::ComboBox::from_id_salt("doc_unit_combo")
                                                        .width(100.0)
                                                        .selected_text(self.style_draft.document_unit.label())
                                                        .show_ui(ui, |ui| {
                                                            for &u in DocumentUnit::ALL {
                                                                ui.selectable_value(&mut self.style_draft.document_unit, u, u.label());
                                                            }
                                                        });
                                                    ui.label(egui::RichText::new("pt, cm, inch, or bl%").size(10.5).color(theme.on_surface_muted));
                                                    ui.end_row();

                                                    // Bond Length
                                                    ui.label("Bond Length:");
                                                    let mut bl_disp = len_unit.from_pt(self.style_draft.bond_length_pt, bl_pt);
                                                    let bl_min = len_unit.from_pt(6.0, bl_pt);
                                                    let bl_max = len_unit.from_pt(36.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut bl_disp)
                                                                .range(bl_min..=bl_max)
                                                                .speed((bl_max - bl_min) / 200.0)
                                                                .max_decimals(3)
                                                                .suffix(&len_suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.bond_length_pt = len_unit.to_pt(bl_disp, bl_pt).clamp(6.0, 36.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{:.2} pt ({:.3} cm)",
                                                            self.style_draft.bond_length_pt,
                                                            DocumentUnit::Cm.from_pt(self.style_draft.bond_length_pt, bl_pt)
                                                        ))
                                                        .size(10.5)
                                                        .color(theme.on_surface_muted),
                                                    );
                                                    ui.end_row();

                                                    // Wireframe bond thickness
                                                    ui.label("Wireframe bond thickness:");
                                                    let mut wf_disp = unit.from_pt(self.style_draft.wireframe_thickness_pt, bl_pt);
                                                    let wf_min = unit.from_pt(0.10, bl_pt);
                                                    let wf_max = unit.from_pt(3.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut wf_disp)
                                                                .range(wf_min..=wf_max)
                                                                .speed((wf_max - wf_min) / 150.0)
                                                                .max_decimals(3)
                                                                .suffix(&suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.wireframe_thickness_pt = unit.to_pt(wf_disp, bl_pt).clamp(0.10, 3.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!("{:.2} pt", self.style_draft.wireframe_thickness_pt))
                                                            .size(10.5)
                                                            .color(theme.on_surface_muted),
                                                    );
                                                    ui.end_row();

                                                    // Bold bond width (wedge end = 1.5x bold width)
                                                    ui.label("Bold bond width:");
                                                    let mut bw_disp = unit.from_pt(self.style_draft.bold_bond_width_pt, bl_pt);
                                                    let bw_min = unit.from_pt(0.5, bl_pt);
                                                    let bw_max = unit.from_pt(6.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut bw_disp)
                                                                .range(bw_min..=bw_max)
                                                                .speed((bw_max - bw_min) / 150.0)
                                                                .max_decimals(3)
                                                                .suffix(&suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.bold_bond_width_pt = unit.to_pt(bw_disp, bl_pt).clamp(0.5, 6.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "Wedge end (1.5x): {:.2} pt",
                                                            self.style_draft.bold_bond_width_pt * 1.5
                                                        ))
                                                        .size(10.5)
                                                        .color(theme.on_surface_muted),
                                                    );
                                                    ui.end_row();

                                                    // Bond spacing (double/triple bond separation; quick 10% and 20% buttons)
                                                    ui.label("Bond spacing:");
                                                    let mut bs_disp = unit.from_pt(self.style_draft.bond_spacing_pt, bl_pt);
                                                    let bs_min = unit.from_pt(0.5, bl_pt);
                                                    let bs_max = unit.from_pt(8.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut bs_disp)
                                                                .range(bs_min..=bs_max)
                                                                .speed((bs_max - bs_min) / 150.0)
                                                                .max_decimals(3)
                                                                .suffix(&suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.bond_spacing_pt = unit.to_pt(bs_disp, bl_pt).clamp(0.5, 8.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.horizontal(|ui| {
                                                        if ui
                                                            .small_button("10%")
                                                            .on_hover_text("Set double/triple bond spacing to 10% of bond length")
                                                            .clicked()
                                                        {
                                                            self.style_draft.bond_spacing_pt = self.style_draft.bond_length_pt * 0.10;
                                                            self.style_preset_selection = "Custom".into();
                                                            self.style_draft.name = "Custom".into();
                                                        }
                                                        if ui
                                                            .small_button("20%")
                                                            .on_hover_text("Set double/triple bond spacing to 20% of bond length")
                                                            .clicked()
                                                        {
                                                            self.style_draft.bond_spacing_pt = self.style_draft.bond_length_pt * 0.20;
                                                            self.style_preset_selection = "Custom".into();
                                                            self.style_draft.name = "Custom".into();
                                                        }
                                                    });
                                                    ui.end_row();

                                                    // Hash spacing (down wedge / hashed bonds; quick 1, 2, 4 pt buttons)
                                                    ui.label("Hash spacing:");
                                                    let mut hs_disp = unit.from_pt(self.style_draft.hash_spacing_pt, bl_pt);
                                                    let hs_min = unit.from_pt(0.5, bl_pt);
                                                    let hs_max = unit.from_pt(8.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut hs_disp)
                                                                .range(hs_min..=hs_max)
                                                                .speed((hs_max - hs_min) / 150.0)
                                                                .max_decimals(3)
                                                                .suffix(&suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.hash_spacing_pt = unit.to_pt(hs_disp, bl_pt).clamp(0.5, 8.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.horizontal(|ui| {
                                                        for pt_val in [1.0_f32, 2.0_f32, 4.0_f32] {
                                                            if ui
                                                                .small_button(format!("{} pt", pt_val as i32))
                                                                .on_hover_text(format!("Set hashed wedge spacing to {} pt", pt_val as i32))
                                                                .clicked()
                                                            {
                                                                self.style_draft.hash_spacing_pt = pt_val;
                                                                self.style_preset_selection = "Custom".into();
                                                                self.style_draft.name = "Custom".into();
                                                            }
                                                        }
                                                    });
                                                    ui.end_row();

                                                    // Margin
                                                    ui.label("Margin:");
                                                    let mut mg_disp = unit.from_pt(self.style_draft.margin_pt, bl_pt);
                                                    let mg_min = unit.from_pt(0.0, bl_pt);
                                                    let mg_max = unit.from_pt(60.0, bl_pt);
                                                    if ui
                                                        .add(
                                                            egui::DragValue::new(&mut mg_disp)
                                                                .range(mg_min..=mg_max)
                                                                .speed((mg_max - mg_min) / 150.0)
                                                                .max_decimals(2)
                                                                .suffix(&suffix),
                                                        )
                                                        .changed()
                                                    {
                                                        self.style_draft.margin_pt = unit.to_pt(mg_disp, bl_pt).clamp(0.0, 60.0);
                                                        self.style_preset_selection = "Custom".into();
                                                        self.style_draft.name = "Custom".into();
                                                    }
                                                    ui.label(egui::RichText::new("Bounding margin (SVG/export)").size(10.5).color(theme.on_surface_muted));
                                                    ui.end_row();
                                                });
                                        });

                                    // Active publisher guideline summary (if selected preset matches one of the 5 publishers)
                                    if let Some(g) = self.style_draft.guideline() {
                                        ui.add_space(6.0);
                                        egui::Frame::new()
                                            .fill(theme.highlight_bg)
                                            .stroke(Stroke::new(1.0_f32, theme.focus_ring))
                                            .corner_radius(CornerRadius::same(8))
                                            .inner_margin(egui::Margin::same(8))
                                            .show(ui, |ui| {
                                                ui.set_width(card_inner_w);
                                                ui.label(egui::RichText::new(format!("{} Author Guidelines", g.publisher)).strong().size(11.5).color(theme.heading));
                                                ui.label(egui::RichText::new(format!("Files: {}  ·  DPI: {}", g.figure_files, g.bitmap_resolution)).size(10.5));
                                                ui.label(egui::RichText::new(format!("Columns: {}", g.column_widths)).size(10.5));
                                                ui.label(egui::RichText::new(format!("Minimums: {}  ·  Style: {}", g.min_text_and_lines, g.structure_style)).size(10.5));
                                            });
                                    }

                                    ui.add_space(6.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.checkbox(&mut self.rescale_on_style_apply, "Rescale structures to new bond length")
                                            .on_hover_text("Proportionally scale existing drawings to match the new style's bond length");
                                        if ui
                                            .small_button("All Publisher Guidelines...")
                                            .on_hover_text("Compare full publisher formatting guidelines for ACS, RSC, Elsevier, Wiley, and Nature")
                                            .clicked()
                                        {
                                            open_guidelines = true;
                                        }
                                    });
                                });
                        });
                    });

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .button("Restore to defaults")
                            .on_hover_text("Reset style settings back to Default (Standard)")
                            .clicked()
                        {
                            self.style_draft = StructureStyle::default_style();
                            self.style_preset_selection = self.style_draft.name.clone();
                        }
                        if ui
                            .button("Set style name...")
                            .on_hover_text("Save the current custom settings as a named reusable journal style")
                            .clicked()
                        {
                            self.save_style_name_input = if self.style_draft.name == "Custom" {
                                "My Custom Style".into()
                            } else {
                                self.style_draft.name.clone()
                            };
                            open_save_style = true;
                        }
                        if ui
                            .button("Set as Global Default")
                            .on_hover_text("Save this style as the global default for all new documents and future sessions")
                            .clicked()
                        {
                            self.global_default_style = self.style_draft.clone();
                            self.save_display_options();
                            self.status_msg = format!(
                                "Global default style set to '{}'",
                                self.global_default_style.name
                            );
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("Cancel")
                                .on_hover_text("Discard changes and keep the current document style")
                                .clicked()
                            {
                                cancel_now = true;
                            }
                            let ok_btn = egui::Button::new(
                                egui::RichText::new("OK").strong().color(theme.active_tab_fg),
                            )
                            .fill(theme.primary)
                            .stroke(Stroke::new(1.0_f32, theme.primary))
                            .min_size(Vec2::new(68.0, 26.0));
                            if ui
                                .add(ok_btn)
                                .on_hover_text("Apply this style to the active document")
                                .clicked()
                            {
                                apply_now = true;
                            }
                        });
                    });
                });

            if open_guidelines {
                self.guidelines_dialog_open = true;
            }
            if open_save_style {
                self.save_style_dialog_open = true;
            }
            if apply_now {
                let draft = self.style_draft.clone();
                let rescale = self.rescale_on_style_apply;
                self.apply_style_to_document(draft, rescale);
                open = false;
            } else if cancel_now {
                open = false;
            }
            self.style_dialog_open = open;
        }

        // 6b. Save Style Dialog (opened from "Set style name..." in Document Style Settings)
        if self.save_style_dialog_open {
            let mut open = self.save_style_dialog_open;
            let mut save_now = false;
            let mut cancel_now = false;
            egui::Window::new("Save Style")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Enter a name for the new journal style:");
                    ui.text_edit_singleline(&mut self.save_style_name_input);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() {
                            save_now = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel_now = true;
                        }
                    });
                });
            if save_now {
                let name = self.save_style_name_input.trim().to_string();
                if !name.is_empty() {
                    self.style_draft.name = name.clone();
                    self.style_preset_selection = name.clone();
                    if let Some(existing) = self.user_styles.iter_mut().find(|s| s.name == name) {
                        *existing = self.style_draft.clone();
                    } else {
                        self.user_styles.push(self.style_draft.clone());
                    }
                    self.save_display_options();
                    self.status_msg = format!("Saved custom style '{}'", name);
                }
                open = false;
            } else if cancel_now {
                open = false;
            }
            self.save_style_dialog_open = open;
        }

        // 6c. Display Preferences Dialog (View > Preferences)
        if self.prefs_dialog_open {
            let mut open = self.prefs_dialog_open;
            let mut save_prefs = false;
            let mut open_doc_style = false;
            let mut open_theme_picker = false;
            egui::Window::new("Preferences — Structure Display Options")
                .open(&mut open)
                .resizable(false)
                .default_width(380.0)
                .show(ctx, |ui| {
                    egui::Grid::new("prefs_display_grid")
                        .num_columns(2)
                        .spacing(Vec2::new(12.0, 6.0))
                        .show(ui, |ui| {
                            ui.label("Interface Theme:");
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(self.ui_theme.display_name()).strong());
                                if ui.small_button("Choose...").clicked() {
                                    open_theme_picker = true;
                                }
                            });
                            ui.end_row();

                            ui.label("Color Scheme:");
                            egui::ComboBox::from_id_salt("prefs_color_scheme")
                                .width(180.0)
                                .selected_text(self.doc.style.color_scheme.label())
                                .show_ui(ui, |ui| {
                                    for &cs in ColorScheme::ALL {
                                        ui.selectable_value(&mut self.doc.style.color_scheme, cs, cs.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Implicit Hydrogens:");
                            egui::ComboBox::from_id_salt("prefs_impl_h")
                                .width(180.0)
                                .selected_text(self.doc.style.implicit_h_mode.label())
                                .show_ui(ui, |ui| {
                                    for &hm in ImplicitHMode::ALL {
                                        ui.selectable_value(&mut self.doc.style.implicit_h_mode, hm, hm.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Carbon Atom Labels:");
                            egui::ComboBox::from_id_salt("prefs_carbon_lbl")
                                .width(180.0)
                                .selected_text(self.doc.style.carbon_label_mode.label())
                                .show_ui(ui, |ui| {
                                    for &cm in CarbonLabelMode::ALL {
                                        ui.selectable_value(&mut self.doc.style.carbon_label_mode, cm, cm.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Atom Numbering Format:");
                            egui::ComboBox::from_id_salt("prefs_num_style")
                                .width(180.0)
                                .selected_text(format!("{:?}", self.doc.style.numbering_style))
                                .show_ui(ui, |ui| {
                                    for ns in [
                                        NumberingStyle::Arabic,
                                        NumberingStyle::RomanUpper,
                                        NumberingStyle::RomanLower,
                                        NumberingStyle::AlphaUpper,
                                        NumberingStyle::AlphaLower,
                                    ] {
                                        ui.selectable_value(&mut self.doc.style.numbering_style, ns, format!("{:?}", ns));
                                    }
                                });
                            ui.end_row();
                        });

                    ui.add_space(6.0);
                    ui.checkbox(&mut self.doc.style.error_highlighting, "Valence Error Highlighting")
                        .on_hover_text("Highlight atoms whose bond count exceeds their standard valence");
                    ui.checkbox(&mut self.doc.style.show_aromatic_circles, "Show Aromatic Ring Circles")
                        .on_hover_text("Draw delocalized aromatic rings with an inner circle instead of alternating bonds");
                    ui.checkbox(&mut self.doc.style.show_atom_numbers, "Show Atom Numbers")
                        .on_hover_text("Display atom numbering indices next to atoms");
                    ui.checkbox(&mut self.doc.style.show_stereo_descriptors, "Show Stereo Descriptors (R/S)")
                        .on_hover_text("Show stereochemical descriptors near chiral centers");
                    ui.checkbox(&mut self.doc.style.fixed_bond_angle, "Snap Bond Angles (30° steps)")
                        .on_hover_text("Snap drawn bonds to standard 30° chemical geometry increments");
                    ui.checkbox(&mut self.doc.style.fixed_bond_length, "Fixed Standard Bond Length")
                        .on_hover_text("Keep newly drawn bonds at the active document style bond length");
                    ui.checkbox(&mut self.show_grid, "Show Grid")
                        .on_hover_text("Show alignment guide dots on the drawing sheet (Ctrl+Shift+W)");
                    ui.checkbox(&mut self.snap_grid, "Snap on Grid")
                        .on_hover_text("Snap atom placement to grid intersections (Ctrl+Q)");
                    ui.separator();
                    ui.label(egui::RichText::new("Startup & Window").strong().size(11.5).color(theme.heading));
                    ui.checkbox(
                        &mut self.load_demo_on_startup,
                        "Start with demo molecule (Caffeine)",
                    )
                    .on_hover_text("When off (default), CheMol opens with a clean blank canvas; demos remain available in File > Load Sample Molecule");
                    ui.checkbox(
                        &mut self.show_splash_on_startup,
                        "Show splash banner on startup",
                    )
                    .on_hover_text("Show a brief CheMol startup banner when launching the application");
                    ui.checkbox(
                        &mut self.confirm_on_close,
                        "Confirm before closing window",
                    )
                    .on_hover_text("Ask for confirmation when closing CheMol even if there are no unsaved changes (unsaved changes always prompt)");

                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "Global Default Style: '{}'  |  Default Canvas: {}",
                            self.global_default_style.name,
                            self.global_default_canvas_size.preset.label()
                        ))
                        .small()
                        .color(theme.on_surface_muted),
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui
                            .button("Document Style Settings...")
                            .on_hover_text("Open journal styles gallery and typographic settings")
                            .clicked()
                        {
                            open_doc_style = true;
                        }
                        if ui
                            .button("Page & Canvas Size...")
                            .on_hover_text("Configure paper/canvas preset (A4, Letter, Legal, Custom)")
                            .clicked()
                        {
                            self.open_canvas_size_dialog();
                        }
                        if ui
                            .button("Save Display Options")
                            .on_hover_text("Save preferences, startup option, and theme as defaults for future sessions")
                            .clicked()
                        {
                            save_prefs = true;
                        }
                    });
                });
            if open_theme_picker {
                self.theme_dialog_open = true;
            }
            if open_doc_style {
                self.open_document_style_dialog();
            }
            if save_prefs {
                self.save_display_options();
            }
            self.prefs_dialog_open = open;
        }

        // 6d. Publisher Figure Guidelines Reference Window
        if self.guidelines_dialog_open {
            let mut open = self.guidelines_dialog_open;
            let mut apply_pub_style: Option<&str> = None;
            egui::Window::new("Publisher Figure & Structure Style Guidelines")
                .open(&mut open)
                .default_width(780.0)
                .show(ctx, |ui| {
                    ui.label("Reference author guidelines for five major scientific publishers:");
                    ui.add_space(4.0);
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        egui::Grid::new("pub_guidelines_grid")
                            .striped(true)
                            .spacing(Vec2::new(10.0, 6.0))
                            .show(ui, |ui| {
                                for hdr in [
                                    "Publisher",
                                    "Figure files",
                                    "Bitmap resolution",
                                    "Single & double column",
                                    "Smallest text & lines",
                                    "Structure style",
                                    "Apply",
                                ] {
                                    ui.label(egui::RichText::new(hdr).strong().size(11.5));
                                }
                                ui.end_row();

                                for g in PUBLISHER_GUIDELINES {
                                    ui.label(egui::RichText::new(g.publisher).strong().size(11.0));
                                    ui.label(egui::RichText::new(g.figure_files).size(11.0));
                                    ui.label(egui::RichText::new(g.bitmap_resolution).size(11.0));
                                    ui.label(egui::RichText::new(g.column_widths).size(11.0));
                                    ui.label(egui::RichText::new(g.min_text_and_lines).size(11.0));
                                    ui.label(egui::RichText::new(g.structure_style).size(11.0));
                                    let preset_name = match g.publisher {
                                        "ACS" => "ACS",
                                        "RSC (Chemical Science)" => "Royal Society of Chemistry",
                                        "Elsevier" => "Elsevier",
                                        "Wiley; Angewandte Chemie" => "Angewandte Chemie International Edition",
                                        "Nature" => "Nature",
                                        _ => "Default (Standard)",
                                    };
                                    if ui.small_button("Use").clicked() {
                                        apply_pub_style = Some(preset_name);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                });
            if let Some(pname) = apply_pub_style {
                if let Some(st) = StructureStyle::builtin_presets().into_iter().find(|s| s.name == pname) {
                    self.apply_style_to_document(st, true);
                }
            }
            self.guidelines_dialog_open = open;
        }

        // 7. Enhanced File Save / Open / Import / Export Dialog (with native Browse + built-in folder browser)
        if let Some(fmode) = self.file_dialog_mode {
            let mut open = true;
            let is_save = fmode == FileDialogMode::SaveAs;
            let title = if is_save {
                "Save / Export File"
            } else {
                "Open / Import File"
            };
            let mut close_dialog = false;
            let mut trigger_confirm = false;

            egui::Window::new(title)
                .open(&mut open)
                .resizable(true)
                .default_width(560.0)
                .min_width(480.0)
                .show(ctx, |ui| {
                    // Format selector row
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Format:").strong());
                        let formats = if is_save {
                            SaveLoadFormat::SAVE_ALL
                        } else {
                            SaveLoadFormat::OPEN_ALL
                        };
                        let prev_fmt = self.file_dialog_format;
                        egui::ComboBox::from_id_salt("file_dialog_format_combo")
                            .width(270.0)
                            .selected_text(self.file_dialog_format.label())
                            .show_ui(ui, |ui| {
                                for &fmt in formats {
                                    ui.selectable_value(&mut self.file_dialog_format, fmt, fmt.label());
                                }
                            })
                            .response
                            .on_hover_text(if is_save {
                                "Choose file format for saving or exporting"
                            } else {
                                "Filter by format or auto-detect from file extension"
                            });
                        if is_save && self.file_dialog_format != prev_fmt {
                            // Update filename extension smoothly when user switches save format
                            let p = PathBuf::from(&self.save_path_input);
                            let dir = p
                                .parent()
                                .filter(|d| !d.as_os_str().is_empty())
                                .map(|d| d.to_path_buf())
                                .unwrap_or_else(|| self.file_browser_dir.clone());
                            let raw_stem = p
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("structure");
                            let stem = raw_stem
                                .strip_suffix(".chemol.json")
                                .or_else(|| raw_stem.strip_suffix(".molsketch.json"))
                                .or_else(|| raw_stem.rsplit_once('.').map(|(a, _)| a))
                                .filter(|s| !s.is_empty())
                                .unwrap_or("structure");
                            self.save_path_input = dir
                                .join(format!("{}.{}", stem, self.file_dialog_format.extension()))
                                .to_string_lossy()
                                .into_owned();
                        }

                        if is_save && self.file_dialog_format == SaveLoadFormat::Png {
                            ui.add_space(6.0);
                            ui.label("Resolution:");
                            egui::ComboBox::from_id_salt("png_dpi_combo")
                                .width(84.0)
                                .selected_text(format!("{} dpi", self.png_options.dpi))
                                .show_ui(ui, |ui| {
                                    for dpi in PngOptions::RESOLUTIONS {
                                        ui.selectable_value(&mut self.png_options.dpi, dpi, format!("{dpi} dpi"));
                                    }
                                })
                                .response
                                .on_hover_text("Resolution at the physical size of the drawing");
                            ui.checkbox(&mut self.png_options.transparent, "Transparent")
                                .on_hover_text("Leave the background transparent instead of white");
                        }
                    });

                    // Open mode selector (Replace / New Page / Append)
                    if !is_save {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Load into:").strong());
                            for target in [
                                OpenTargetMode::ReplaceDocument,
                                OpenTargetMode::ImportNewPage,
                                OpenTargetMode::AppendCurrentPage,
                            ] {
                                let tip = match target {
                                    OpenTargetMode::ReplaceDocument => "Close current document and open the selected file",
                                    OpenTargetMode::ImportNewPage => "Keep current pages and import file into new page(s)",
                                    OpenTargetMode::AppendCurrentPage => "Add the imported molecule onto the current page",
                                };
                                ui.selectable_value(&mut self.file_open_target, target, target.label())
                                    .on_hover_text(tip);
                            }
                        });
                    }

                    ui.add_space(6.0);

                    // File path input + Native Browse button
                    ui.horizontal(|ui| {
                        ui.label("File path:");
                        let edit_w = (ui.available_width() - 96.0).max(200.0);
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.save_path_input)
                                .desired_width(edit_w)
                                .hint_text("Enter path or pick a file below..."),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            trigger_confirm = true;
                        }
                        if ui
                            .button("Browse...")
                            .on_hover_text("Open system file picker dialog")
                            .clicked()
                        {
                            if let Some(chosen) = Self::try_native_file_dialog(
                                is_save,
                                self.file_dialog_format,
                                &self.save_path_input,
                            ) {
                                if let Some(parent) = PathBuf::from(&chosen).parent() {
                                    if parent.exists() {
                                        self.file_browser_dir = parent.to_path_buf();
                                    }
                                }
                                self.save_path_input = chosen;
                                self.file_dialog_error = None;
                            }
                        }
                    });

                    ui.add_space(6.0);

                    // Built-in interactive folder & file browser (works on every platform without external tools)
                    egui::Frame::new()
                        .fill(theme.surface_muted)
                        .stroke(Stroke::new(1.0_f32, theme.border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .small_button("⬆ Up")
                                    .on_hover_text("Go to parent folder")
                                    .clicked()
                                {
                                    if let Some(p) = self.file_browser_dir.parent() {
                                        self.file_browser_dir = p.to_path_buf();
                                    }
                                }
                                if ui
                                    .small_button("🏠 Home")
                                    .on_hover_text("Jump to your home folder")
                                    .clicked()
                                {
                                    if let Some(h) = std::env::var_os("HOME")
                                        .or_else(|| std::env::var_os("USERPROFILE"))
                                    {
                                        self.file_browser_dir = PathBuf::from(h);
                                    }
                                }
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(self.file_browser_dir.to_string_lossy())
                                            .size(11.0)
                                            .color(theme.on_surface_muted),
                                    )
                                    .truncate(),
                                );
                            });
                            ui.separator();

                            let mut entries: Vec<(bool, String, PathBuf)> = Vec::new();
                            if let Ok(rd) = std::fs::read_dir(&self.file_browser_dir) {
                                for ent in rd.flatten() {
                                    let p = ent.path();
                                    let name = ent.file_name().to_string_lossy().into_owned();
                                    if name.starts_with('.') {
                                        continue;
                                    }
                                    let is_dir = p.is_dir();
                                    if is_dir || self.file_dialog_format.matches_filename(&name) {
                                        entries.push((is_dir, name, p));
                                    }
                                }
                            }
                            entries.sort_by(|a, b| {
                                b.0.cmp(&a.0)
                                    .then_with(|| a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()))
                            });

                            egui::ScrollArea::vertical()
                                .id_salt("file_dialog_browser_scroll")
                                .max_height(155.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if entries.is_empty() {
                                        ui.label(
                                            egui::RichText::new("No matching files or folders here.")
                                                .italics()
                                                .size(11.0)
                                                .color(theme.on_surface_muted),
                                        );
                                    }
                                    let mut next_dir = None;
                                    for (is_dir, name, path) in entries {
                                        let label = if is_dir {
                                            format!("📁  {}/", name)
                                        } else {
                                            format!("📄  {}", name)
                                        };
                                        let selected = self.save_path_input == path.to_string_lossy();
                                        let resp = ui.selectable_label(selected, label);
                                        if resp.clicked() {
                                            if is_dir {
                                                next_dir = Some(path.clone());
                                            } else {
                                                self.save_path_input = path.to_string_lossy().into_owned();
                                                self.file_dialog_error = None;
                                            }
                                        }
                                        if !is_dir && resp.double_clicked() {
                                            self.save_path_input = path.to_string_lossy().into_owned();
                                            trigger_confirm = true;
                                        }
                                    }
                                    if let Some(nd) = next_dir {
                                        self.file_browser_dir = nd;
                                        if is_save {
                                            let fname = PathBuf::from(&self.save_path_input)
                                                .file_name()
                                                .and_then(|n| n.to_str())
                                                .map(|s| s.to_string())
                                                .unwrap_or_else(|| {
                                                    self.file_dialog_format.default_filename().to_string()
                                                });
                                            self.save_path_input = self
                                                .file_browser_dir
                                                .join(fname)
                                                .to_string_lossy()
                                                .into_owned();
                                        }
                                    }
                                });
                        });

                    if let Some(err) = &self.file_dialog_error {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new(err).color(theme.danger).size(11.5));
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let action_lbl = if is_save { "Save" } else { "Open" };
                        let primary_btn = egui::Button::new(
                            egui::RichText::new(action_lbl)
                                .strong()
                                .color(theme.active_tab_fg),
                        )
                        .fill(theme.primary)
                        .stroke(Stroke::new(1.0_f32, theme.primary))
                        .min_size(Vec2::new(78.0, 26.0));
                        if ui
                            .add(primary_btn)
                            .on_hover_text(if is_save {
                                "Write file to the selected path"
                            } else {
                                "Load the selected file"
                            })
                            .clicked()
                        {
                            trigger_confirm = true;
                        }
                        if ui
                            .button("Cancel")
                            .on_hover_text("Close dialog without saving or opening")
                            .clicked()
                        {
                            self.after_save_action = None;
                            close_dialog = true;
                        }
                    });
                });

            if trigger_confirm {
                let p = self.save_path_input.clone();
                let fmt = self.file_dialog_format;
                if is_save && self.ask_before_lossy_save(&p, fmt) {
                    self.file_dialog_mode = None;
                    return;
                }
                let res = if is_save {
                    self.perform_save(&p, fmt)
                } else {
                    self.perform_open(&p, fmt, self.file_open_target)
                };
                match res {
                    Ok(()) => {
                        let saved_path = self.save_path_input.clone();
                        self.status_msg = if is_save {
                            format!("Saved: {}", saved_path)
                        } else {
                            format!("Opened: {}", saved_path)
                        };
                        self.file_dialog_error = None;
                        close_dialog = true;
                        if is_save {
                            if let Some(next_act) = self.after_save_action.take() {
                                self.execute_pending_action(next_act, ctx);
                            }
                        }
                    }
                    Err(e) => {
                        self.file_dialog_error = Some(e.clone());
                        self.status_msg = format!("File error: {}", e);
                    }
                }
            }

            if !open || close_dialog {
                self.file_dialog_mode = None;
                if !trigger_confirm {
                    self.after_save_action = None;
                }
            }
        }

        if let Some(request) = &self.lossy_save {
            let name = std::path::Path::new(&request.path)
                .file_name()
                .map_or_else(|| request.path.clone(), |n| n.to_string_lossy().into_owned());
            if let Some(choice) = loss_dialog(ctx, &theme, &name, &request.lost) {
                self.finish_lossy_save(choice);
            }
        }
        if let Some(message) = &self.import_notice {
            if notice_dialog(ctx, message) {
                self.import_notice = None;
            }
        }

        // 7b. Close & Unsaved-Changes Confirmation Modal
        if let Some(action) = self.pending_confirm.clone() {
            let mut open = true;
            let mut do_save_first = false;
            let mut do_proceed = false;
            let mut do_cancel = false;

            let (win_title, headline, detail, show_save_btn, proceed_lbl) = match &action {
                PendingAction::ExitApp if self.dirty => (
                    "Unsaved Changes — Exit CheMol",
                    "You have unsaved changes.",
                    "Do you want to save your document before closing CheMol?",
                    true,
                    "Discard & Exit",
                ),
                PendingAction::ExitApp => (
                    "Confirm Exit",
                    "Close CheMol?",
                    "Are you sure you want to close the application?",
                    false,
                    "Exit",
                ),
                PendingAction::NewDocument => (
                    "Unsaved Changes — New Document",
                    "You have unsaved changes.",
                    "Save your current document before creating a new blank document?",
                    true,
                    "Discard & New",
                ),
                PendingAction::ClearPage => (
                    "Unsaved Changes — Clear Page",
                    "Clear all content on this page?",
                    "You have unsaved changes. Save before clearing the active page?",
                    true,
                    "Clear Without Saving",
                ),
                PendingAction::OpenDialog | PendingAction::OpenRecent(_) => (
                    "Unsaved Changes — Open File",
                    "You have unsaved changes.",
                    "Save your current document before opening another file?",
                    true,
                    "Discard & Open",
                ),
                PendingAction::LoadDemo(name) => (
                    "Unsaved Changes — Load Sample",
                    "Replace current page with sample molecule?",
                    match *name {
                        "Caffeine" => "You have unsaved changes. Save before loading Caffeine?",
                        _ => "You have unsaved changes. Save before loading this sample molecule?",
                    },
                    true,
                    "Replace Without Saving",
                ),
                PendingAction::DeletePage(idx) => {
                    let pname = self
                        .doc
                        .pages
                        .get(*idx)
                        .map(|p| p.name.as_str())
                        .unwrap_or("this page");
                    (
                        "Confirm Delete Page",
                        "Delete this page?",
                        if pname == "Page 1" {
                            "Page 1 contains structures or drawings. Are you sure you want to delete it?"
                        } else {
                            "This page contains structures or drawings. Are you sure you want to delete it?"
                        },
                        false,
                        "Delete Page",
                    )
                }
            };

            egui::Window::new(win_title)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(390.0)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(headline)
                            .strong()
                            .size(13.5)
                            .color(theme.heading),
                    );
                    ui.add_space(4.0);
                    ui.label(detail);

                    if matches!(action, PendingAction::ExitApp) && !self.dirty {
                        ui.add_space(6.0);
                        if ui
                            .checkbox(
                                &mut self.confirm_on_close,
                                "Ask for confirmation even without unsaved changes",
                            )
                            .on_hover_text("Uncheck to close immediately when there are no unsaved changes")
                            .changed()
                        {
                            self.persist_prefs_silently();
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if show_save_btn {
                            let save_lbl = if matches!(action, PendingAction::ExitApp) {
                                "Save & Exit"
                            } else {
                                "Save & Continue"
                            };
                            let save_btn = egui::Button::new(
                                egui::RichText::new(save_lbl)
                                    .strong()
                                    .color(theme.active_tab_fg),
                            )
                            .fill(theme.primary)
                            .stroke(Stroke::new(1.0_f32, theme.primary))
                            .min_size(Vec2::new(108.0, 26.0));
                            if ui
                                .add(save_btn)
                                .on_hover_text("Save your changes first, then complete this action")
                                .clicked()
                            {
                                do_save_first = true;
                            }
                        }

                        let proceed_btn = egui::Button::new(
                            egui::RichText::new(proceed_lbl).color(if show_save_btn || matches!(action, PendingAction::DeletePage(_)) {
                                theme.danger
                            } else {
                                theme.active_tab_fg
                            }),
                        )
                        .fill(if show_save_btn || matches!(action, PendingAction::DeletePage(_)) {
                            theme.button_bg
                        } else {
                            theme.primary
                        })
                        .min_size(Vec2::new(88.0, 26.0));
                        if ui
                            .add(proceed_btn)
                            .on_hover_text("Proceed immediately without saving")
                            .clicked()
                        {
                            do_proceed = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button("Cancel")
                                .on_hover_text("Return to editing")
                                .clicked()
                            {
                                do_cancel = true;
                            }
                        });
                    });
                });

            if do_save_first {
                self.pending_confirm = None;
                self.after_save_action = Some(action);
                self.quick_save(ctx);
            } else if do_proceed {
                self.pending_confirm = None;
                self.execute_pending_action(action, ctx);
            } else if do_cancel || !open {
                self.pending_confirm = None;
            }
        }

        // 8. Help Modal
        if self.help_dialog_open {
            let mut open = self.help_dialog_open;
            egui::Window::new("CheMol — Shortcuts & Tips")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("• Click canvas to place atoms; drag from any atom to draw snapped bonds.");
                    ui.label("• Click an existing atom with a different element to replace it.");
                    ui.label("• Click an existing bond to cycle Single → Double → Triple.");
                    ui.label("• Pick any ring/group on the right toolbar and click a bond to fuse rings!");
                    ui.label("• Double-click any atom to edit charge, isotope, valence, radical, or custom label.");
                    ui.label("• Right-click any atom or bond to delete it quickly.");
                    ui.label("• Middle-drag to pan; Mouse wheel to zoom.");
                    ui.separator();
                    ui.label("Ctrl+N: New Document   |   Ctrl+O: Open   |   Ctrl+S: Save   |   Ctrl+Shift+S: Save As");
                    ui.label("F5: Template Window   |   F7: Periodic Table   |   F9: Clean Structure");
                    ui.label("Ctrl+Shift+3: 3D Optimization   |   Ctrl+Shift+T: Check Tautomers");
                    ui.label("Ctrl+Shift+Y / R: Add / Remove Explicit Hydrogens   |   Ctrl+Z / Y: Undo / Redo");
                    ui.label("Element Hotkeys: C, H, N, O, S, P, F, B, I");
                });
            self.help_dialog_open = open;
        }
    }
}
