//! Menu bar.

use super::*;

impl MolSketchApp {
    pub(super) fn draw_menu_bar(&mut self, ctx: &Context) {
        let theme = self.theme_palette();
        TopBottomPanel::top("menu_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.panel_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    about::icon(ui, 18.0);
                    ui.menu_button("File", |ui| {
                        if ui
                            .button("New Document   Ctrl+N")
                            .on_hover_text("Start a fresh blank document (asks to save if you have unsaved changes)")
                            .clicked()
                        {
                            self.request_action(PendingAction::NewDocument, ctx);
                            ui.close_menu();
                        }
                        if ui
                            .button("Clear Current Page")
                            .on_hover_text("Clear all structures and drawings on the current page")
                            .clicked()
                        {
                            self.request_action(PendingAction::ClearPage, ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button("Open...   Ctrl+O")
                            .on_hover_text("Open a project or chemistry file (.chemol.json, .molsketch.json, .mol, .sdf, .smi, .xyz)")
                            .clicked()
                        {
                            self.request_action(PendingAction::OpenDialog, ctx);
                            ui.close_menu();
                        }
                        ui.menu_button("Open Recent", |ui| {
                            if self.recent_files.is_empty() {
                                ui.label(
                                    egui::RichText::new("No recent files yet")
                                        .italics()
                                        .color(theme.on_surface_muted),
                                );
                            } else {
                                let recents = self.recent_files.clone();
                                for path in recents {
                                    let short = PathBuf::from(&path)
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or(&path)
                                        .to_string();
                                    if ui
                                        .button(&short)
                                        .on_hover_text(&path)
                                        .clicked()
                                    {
                                        self.request_action(PendingAction::OpenRecent(path), ctx);
                                        ui.close_menu();
                                    }
                                }
                                ui.separator();
                                if ui
                                    .button("Clear Recent Files")
                                    .on_hover_text("Remove all entries from the recent files list")
                                    .clicked()
                                {
                                    self.recent_files.clear();
                                    self.persist_prefs_silently();
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        if ui
                            .button("Save   Ctrl+S")
                            .on_hover_text("Save changes to the current file (or choose a file if untitled)")
                            .clicked()
                        {
                            self.quick_save(ctx);
                            ui.close_menu();
                        }
                        if ui
                            .button("Save As...   Ctrl+Shift+S")
                            .on_hover_text("Save document or export to JSON, MOL, SDF, SMILES, XYZ, SVG, or PNG")
                            .clicked()
                        {
                            self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button("Import", |ui| {
                            if ui
                                .button("MDL Molfile (.mol)...")
                                .on_hover_text("Import an MDL Molfile V2000 (.mol) from disk")
                                .clicked()
                            {
                                self.open_file_dialog(SaveLoadFormat::MolV2000, OpenTargetMode::ImportNewPage);
                                ui.close_menu();
                            }
                            if ui
                                .button("MDL SDfile (.sdf)...")
                                .on_hover_text("Import a multi-structure MDL SDfile (.sdf) as new pages")
                                .clicked()
                            {
                                self.open_file_dialog(SaveLoadFormat::Sdf, OpenTargetMode::ImportNewPage);
                                ui.close_menu();
                            }
                            if ui
                                .button("SMILES File (.smi)...")
                                .on_hover_text("Import one or more structures from a .smi / .smiles file")
                                .clicked()
                            {
                                self.open_file_dialog(SaveLoadFormat::Smiles, OpenTargetMode::ImportNewPage);
                                ui.close_menu();
                            }
                            if ui
                                .button("XYZ Coordinates (.xyz)...")
                                .on_hover_text("Import 2D/3D atomic coordinates from an .xyz file with automatic bond perception")
                                .clicked()
                            {
                                self.open_file_dialog(SaveLoadFormat::Xyz, OpenTargetMode::ImportNewPage);
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .button("Structure from SMILES Text...")
                                .on_hover_text("Paste or type a SMILES string directly to generate a 2D structure")
                                .clicked()
                            {
                                self.smiles_error = None;
                                self.smiles_dialog_open = true;
                                ui.close_menu();
                            }
                            if ui
                                .button("Paste / Edit MOL (V2000) Text...")
                                .on_hover_text("Import or inspect raw MDL Molfile V2000 text")
                                .clicked()
                            {
                                self.refresh_mol_buffer();
                                self.mol_dialog_open = true;
                                ui.close_menu();
                            }
                        });
                        ui.menu_button("Export", |ui| {
                            if ui
                                .button("SVG Vector Image (.svg)...")
                                .on_hover_text("Export the current page as a scalable vector graphic for publications")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Svg);
                                ui.close_menu();
                            }
                            if ui
                                .button("PDF Vector Document (.pdf)...")
                                .on_hover_text("Export every page that has content as a vector PDF")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Pdf);
                                ui.close_menu();
                            }
                            if ui
                                .button("PNG Image (.png)...")
                                .on_hover_text("Export the current page as a crisp high-resolution PNG image")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Png);
                                ui.close_menu();
                            }
                            ui.separator();
                            if ui
                                .button("MDL Molfile V2000 (.mol)...")
                                .on_hover_text("Export the current page to standard MDL Molfile V2000 format")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::MolV2000);
                                ui.close_menu();
                            }
                            if ui
                                .button("MDL SDfile All Pages (.sdf)...")
                                .on_hover_text("Export all pages with formula and molecular weight metadata to .sdf")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Sdf);
                                ui.close_menu();
                            }
                            if ui
                                .button("SMILES File (.smi)...")
                                .on_hover_text("Export all pages as SMILES strings into a .smi file")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Smiles);
                                ui.close_menu();
                            }
                            if ui
                                .button("XYZ Coordinates (.xyz)...")
                                .on_hover_text("Export atomic coordinates of the current page to .xyz format")
                                .clicked()
                            {
                                self.open_save_as_dialog(SaveLoadFormat::Xyz);
                                ui.close_menu();
                            }
                        });
                        ui.menu_button("Load Sample Molecule", |ui| {
                            for &(name, desc, _) in SAMPLE_MOLECULES {
                                if ui
                                    .button(name)
                                    .on_hover_text(format!("Load optional sample: {}", desc))
                                    .clicked()
                                {
                                    self.request_action(PendingAction::LoadDemo(name), ctx);
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        ui.menu_button("Document Style", |ui| {
                            if ui
                                .button("Settings...")
                                .on_hover_text("Customize journal style presets, bond lengths, line widths, and fonts")
                                .clicked()
                            {
                                self.open_document_style_dialog();
                                ui.close_menu();
                            }
                            ui.separator();
                            let presets = self.all_available_presets();
                            for preset in presets {
                                let is_cur = self.doc.style.name == preset.name;
                                if ui
                                    .selectable_label(is_cur, &preset.name)
                                    .on_hover_text(format!(
                                        "Apply '{}' ({:.1} pt bond, {:.2} pt line, {} {:.0} pt)",
                                        preset.name,
                                        preset.bond_length_pt,
                                        preset.wireframe_thickness_pt,
                                        preset.atom_font.label(),
                                        preset.atom_font_size_pt
                                    ))
                                    .clicked()
                                {
                                    self.apply_style_to_document(preset, true);
                                    ui.close_menu();
                                }
                            }
                        });
                        if ui
                            .button("Page & Canvas Size...")
                            .on_hover_text("Choose paper/canvas size (A4, Letter, Legal, Custom) and orientation")
                            .clicked()
                        {
                            self.open_canvas_size_dialog();
                            ui.close_menu();
                        }
                        if ui
                            .button("Publisher Figure Guidelines...")
                            .on_hover_text("View author formatting guidelines for ACS, RSC, Elsevier, Wiley, and Nature")
                            .clicked()
                        {
                            self.guidelines_dialog_open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button("Exit")
                            .on_hover_text("Close CheMol (asks for confirmation before exiting)")
                            .clicked()
                        {
                            self.request_action(PendingAction::ExitApp, ctx);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Edit", |ui| {
                        if ui.button("Undo   Ctrl+Z").on_hover_text("Undo the last edit").clicked() {
                            self.undo();
                            ui.close_menu();
                        }
                        if ui.button("Redo   Ctrl+Y").on_hover_text("Redo the previously undone edit").clicked() {
                            self.redo();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Cut   Ctrl+X").on_hover_text("Move the selection to the clipboard").clicked() {
                            self.cut_selection(ctx);
                            ui.close_menu();
                        }
                        if ui.button("Copy   Ctrl+C").on_hover_text("Copy the selection. Other programs receive it as SMILES").clicked() {
                            self.copy_selection(ctx);
                            ui.close_menu();
                        }
                        if ui.button("Copy as Image   Ctrl+Shift+C").on_hover_text("Copy a picture of the selection, or of the whole page if nothing is selected").clicked() {
                            self.copy_as_image(ctx);
                            ui.close_menu();
                        }
                        if ui.button("Paste   Ctrl+V").on_hover_text("Paste copied content, a SMILES or a Molfile").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::RequestPaste);
                            ui.close_menu();
                        }
                        if ui.button("Duplicate   Ctrl+D").on_hover_text("Add a copy of the selection next to it").clicked() {
                            self.duplicate_selection();
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button("Arrange", |ui| {
                            for (to, label) in selection::Align::ALL {
                                if ui.button(label).clicked() {
                                    self.arrange(2, |page, s| selection::align(page, s, to));
                                    ui.close_menu();
                                }
                            }
                            ui.separator();
                            for (horizontal, label) in [(true, "Distribute Horizontally"), (false, "Distribute Vertically")] {
                                if ui.button(label).on_hover_text("Leave equal gaps between molecules and objects").clicked() {
                                    self.arrange(3, |page, s| selection::distribute(page, s, horizontal));
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        if ui.button("Select All   Ctrl+A").on_hover_text("Select everything on the current page").clicked() {
                            self.select_all();
                            ui.close_menu();
                        }
                        if ui.button("Delete   Del").on_hover_text("Delete currently selected atoms, bonds, or shapes").clicked() {
                            self.delete_selection();
                            ui.close_menu();
                        }
                        if ui.button("Clear Selection   Esc").on_hover_text("Deselect everything").clicked() {
                            self.selected_atoms.clear();
                            self.selected_bonds.clear();
                            self.selected_objects.clear();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("View", |ui| {
                        ui.menu_button("Interface Theme", |ui| {
                            if ui
                                .selectable_label(
                                    self.ui_theme.mode == UiThemeMode::Original,
                                    "Original (Classic)",
                                )
                                .clicked()
                            {
                                self.ui_theme.mode = UiThemeMode::Original;
                                ui.close_menu();
                            }
                            ui.menu_button("Light Palettes (Claro)", |ui| {
                                for &lp in LightPalette::ALL {
                                    let sel = self.ui_theme.mode == UiThemeMode::Light
                                        && self.ui_theme.light_palette == lp;
                                    if ui.selectable_label(sel, lp.name()).clicked() {
                                        self.ui_theme.mode = UiThemeMode::Light;
                                        self.ui_theme.light_palette = lp;
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.menu_button("Dark Palettes (Oscuro)", |ui| {
                                for &dp in DarkPalette::ALL {
                                    let sel = self.ui_theme.mode == UiThemeMode::Dark
                                        && self.ui_theme.dark_palette == dp;
                                    if ui.selectable_label(sel, dp.name()).clicked() {
                                        self.ui_theme.mode = UiThemeMode::Dark;
                                        self.ui_theme.dark_palette = dp;
                                        ui.close_menu();
                                    }
                                }
                            });
                            ui.separator();
                            ui.checkbox(
                                &mut self.ui_theme.adapt_dark_canvas,
                                "Dark Canvas Sheet (Dark Mode)",
                            );
                            if ui.button("Theme & Palette Picker...").clicked() {
                                self.theme_dialog_open = true;
                                ui.close_menu();
                            }
                        });
                        ui.separator();
                        ui.menu_button("Colors", |ui| {
                            for &scheme in ColorScheme::ALL {
                                if ui
                                    .selectable_label(self.doc.style.color_scheme == scheme, scheme.label())
                                    .clicked()
                                {
                                    self.doc.style.color_scheme = scheme;
                                    self.status_msg = format!("Color scheme: {}", scheme.label());
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button("Implicit Hydrogens", |ui| {
                            for &hm in ImplicitHMode::ALL {
                                if ui
                                    .selectable_label(self.doc.style.implicit_h_mode == hm, hm.label())
                                    .clicked()
                                {
                                    self.doc.style.implicit_h_mode = hm;
                                    self.status_msg = format!("Implicit hydrogens: {}", hm.label());
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.menu_button("Carbon Labels", |ui| {
                            for &cm in CarbonLabelMode::ALL {
                                if ui
                                    .selectable_label(self.doc.style.carbon_label_mode == cm, cm.label())
                                    .clicked()
                                {
                                    self.doc.style.carbon_label_mode = cm;
                                    self.status_msg = format!("Carbon labels: {}", cm.label());
                                    ui.close_menu();
                                }
                            }
                        });
                        ui.separator();
                        ui.checkbox(&mut self.doc.style.error_highlighting, "Valence Error Highlighting");
                        ui.checkbox(&mut self.doc.style.show_aromatic_circles, "Show Aromaticity Circles");
                        ui.checkbox(&mut self.doc.style.show_atom_numbers, "Show Atom Numbers");
                        ui.checkbox(&mut self.doc.style.show_stereo_descriptors, "Show Stereo Descriptors");
                        ui.separator();
                        ui.checkbox(&mut self.show_grid, "Show Grid   Ctrl+Shift+W");
                        ui.checkbox(&mut self.snap_grid, "Snap on Grid   Ctrl+Q");
                        ui.checkbox(&mut self.ball_and_stick_3d, "3D Ball & Stick Rendering");
                        ui.checkbox(&mut self.show_props_panel, "Calculated Properties Panel");
                        ui.separator();
                        if ui.button("Save Display Options").clicked() {
                            self.save_display_options();
                            ui.close_menu();
                        }
                        if ui.button("Preferences...").clicked() {
                            self.prefs_dialog_open = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Pages", |ui| {
                        if ui.button("New Page").on_hover_text("Add a new blank page to this document").clicked() {
                            self.push_undo();
                            let n = self.doc.pages.len() + 1;
                            self.doc.pages.push(Page::new(format!("Page {}", n)));
                            self.doc.active_page = self.doc.pages.len() - 1;
                            self.selected_atoms.clear();
                            ui.close_menu();
                        }
                        if ui.button("Duplicate Current Page").on_hover_text("Create a copy of the active page").clicked() {
                            self.push_undo();
                            let mut clone = self.doc.page().clone();
                            clone.name = format!("{} (Copy)", clone.name);
                            self.doc.pages.push(clone);
                            self.doc.active_page = self.doc.pages.len() - 1;
                            ui.close_menu();
                        }
                        if ui
                            .add_enabled(self.doc.pages.len() > 1, egui::Button::new("Delete Current Page"))
                            .on_hover_text("Remove the current page (asks confirmation if it contains structures)")
                            .clicked()
                        {
                            let idx = self.doc.active_page;
                            self.request_action(PendingAction::DeletePage(idx), ctx);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button("Canvas Size...")
                            .on_hover_text("Choose paper/canvas size (A4, Letter, Legal, Custom) and orientation")
                            .clicked()
                        {
                            self.open_canvas_size_dialog();
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Tools", |ui| {
                        if ui.button("Clean Structure   F9").clicked() {
                            self.clean();
                            ui.close_menu();
                        }
                        if ui.button("3D Structure Optimization   Ctrl+Shift+3").clicked() {
                            self.push_undo();
                            let bl = self.doc.style.bond_length_px();
                            let sel = self.selected_atoms.clone();
                            optimize_3d(self.doc.page_mut(), bl, &sel);
                            self.struct_tool = StructureTool::Rotate3D;
                            self.status_msg = "3D Optimization done — drag canvas to rotate in 3D".into();
                            ui.close_menu();
                        }
                        if ui.button("Check Tautomeric Forms   Ctrl+Shift+T").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            if let Some(m) = toggle_tautomer(self.doc.page_mut(), &sel) {
                                self.status_msg = m;
                            } else {
                                self.status_msg = "No tautomeric switch available.".into();
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Show Aromaticity (Circles)").clicked() {
                            self.push_undo();
                            self.doc.style.show_aromatic_circles = true;
                            let n = set_aromaticity(self.doc.page_mut(), true);
                            self.status_msg = format!("Aromaticity shown ({} bonds)", n);
                            ui.close_menu();
                        }
                        if ui.button("Hide Aromaticity (Kekulé)").clicked() {
                            self.push_undo();
                            self.doc.style.show_aromatic_circles = false;
                            let n = set_aromaticity(self.doc.page_mut(), false);
                            self.status_msg = format!("Kekulé form restored ({} bonds)", n);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Add Explicit Hydrogens   Ctrl+Shift+Y").clicked() {
                            self.push_undo();
                            let bl = self.doc.style.bond_length_px();
                            let sel = self.selected_atoms.clone();
                            let n = add_explicit_hydrogens(self.doc.page_mut(), bl, &sel);
                            self.status_msg = format!("Added {} explicit hydrogens", n);
                            ui.close_menu();
                        }
                        if ui.button("Remove Explicit Hydrogens   Ctrl+Shift+R").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            let n = remove_explicit_hydrogens(self.doc.page_mut(), &sel);
                            self.status_msg = format!("Removed {} explicit hydrogens", n);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Generate Stereo Descriptors (R/S, E/Z)")
                            .on_hover_text("CIP rules 1 and 2. Centres and double bonds that need the later rules are left without a descriptor.").clicked() {
                            self.push_undo();
                            let found = crate::stereo::label_page(self.doc.page_mut());
                            self.doc.style.show_stereo_descriptors = true;
                            self.status_msg = format!(
                                "R/S and E/Z: {} assigned, {} left undetermined",
                                found.assigned, found.undetermined
                            );
                            ui.close_menu();
                        }
                        if ui.button("Auto Renumbering").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            auto_renumber(self.doc.page_mut(), &sel);
                            self.doc.style.show_atom_numbers = true;
                            self.status_msg = "Auto-numbered atoms".into();
                            ui.close_menu();
                        }
                        if ui.button("Clear Numbering").clicked() {
                            self.push_undo();
                            clear_numbering(self.doc.page_mut());
                            self.doc.style.show_atom_numbers = false;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Flip Left to Right").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            flip_atoms(self.doc.page_mut(), &sel, true);
                            ui.close_menu();
                        }
                        if ui.button("Flip Top to Bottom").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            flip_atoms(self.doc.page_mut(), &sel, false);
                            ui.close_menu();
                        }
                        if ui.button("Rotate 90°").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            rotate_2d(self.doc.page_mut(), &sel, std::f32::consts::FRAC_PI_2);
                            ui.close_menu();
                        }
                        if ui.button("Scale +15%").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            scale_2d(self.doc.page_mut(), &sel, 1.15);
                            ui.close_menu();
                        }
                        if ui.button("Scale -15%").clicked() {
                            self.push_undo();
                            let sel = self.selected_atoms.clone();
                            scale_2d(self.doc.page_mut(), &sel, 0.87);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button("Periodic Table of Elements...   F7").clicked() {
                            self.periodic_table_open = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Templates", |ui| {
                        if ui.button("Template Window...   F5").clicked() {
                            self.template_window_open = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        for cat in TemplateCategory::ALL {
                            if ui.button(cat.label()).clicked() {
                                self.template_category = *cat;
                                self.template_window_open = true;
                                ui.close_menu();
                            }
                        }
                    });

                    ui.menu_button("Calculate", |ui| {
                        if ui.button("Toggle Molecular Properties Panel").clicked() {
                            self.show_props_panel = !self.show_props_panel;
                            ui.close_menu();
                        }
                        if ui.button("Check Structure...")
                            .on_hover_text("List valence, charge, stereochemistry and overlap problems").clicked() {
                            self.validation_open = true;
                            ui.close_menu();
                        }
                        if ui.button("Generate IUPAC Name...")
                            .on_hover_text("Generate systematic IUPAC name for the active or selected molecule (offline)")
                            .clicked()
                        {
                            self.run_iupac_nomenclature();
                            ui.close_menu();
                        }
                        if ui.button("Copy Molecular Formula").clicked() {
                            let p = calculate_properties(self.doc.page(), &self.selected_atoms);
                            ctx.copy_text(p.formula_plain.clone());
                            self.status_msg = format!("Copied formula: {}", p.formula_plain);
                            ui.close_menu();
                        }
                        if ui.button("Copy SMILES").clicked() {
                            let smi = export_smiles(self.doc.page(), &self.selected_atoms);
                            ctx.copy_text(smi.clone());
                            self.status_msg = format!("Copied SMILES: {}", smi);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Options", |ui| {
                        ui.checkbox(&mut self.show_grid, "Show Grid   Ctrl+Shift+W");
                        ui.checkbox(&mut self.snap_grid, "Snap on Grid   Ctrl+Q");
                        ui.checkbox(&mut self.ball_and_stick_3d, "3D Ball & Stick Rendering");
                        ui.separator();
                        if ui.button("Interface Theme & Palettes...").clicked() {
                            self.theme_dialog_open = true;
                            ui.close_menu();
                        }
                        if ui.button("Document Style Settings...").clicked() {
                            self.open_document_style_dialog();
                            ui.close_menu();
                        }
                        if ui.button("Preferences...").clicked() {
                            self.prefs_dialog_open = true;
                            ui.close_menu();
                        }
                        if ui.button("Publisher Figure Guidelines...").clicked() {
                            self.guidelines_dialog_open = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button("Help", |ui| {
                        if ui.button("Keyboard Shortcuts & Guide").clicked() {
                            self.help_dialog_open = true;
                            ui.close_menu();
                        }
                        if ui.button("About CheMol").clicked() {
                            self.open_about();
                            ui.close_menu();
                        }
                    });
                });
            });
    }
}
