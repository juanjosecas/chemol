//! Toolbars, side panels and status bar.

use super::*;

impl MolSketchApp {
    pub(super) fn draw_top_toolbars(&mut self, ctx: &Context) {
        let theme = self.theme_palette();
        // Row 1: Mode switcher (Structure / Draw) + Core actions + Chemistry commands
        TopBottomPanel::top("toolbar_row1")
            .exact_height(38.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.chrome_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 2.0);

                    // Modern segmented Structure / Draw mode pill switcher
                    egui::Frame::new()
                        .fill(theme.inactive_tab_bg)
                        .stroke(Stroke::new(0.8_f32, theme.border))
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(egui::Margin::same(2))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                            for (mode, label, icon) in [
                                (AppMode::Structure, "Structure", ToolIcon::ModeStructure),
                                (AppMode::Draw, "Draw", ToolIcon::ModeDraw),
                            ] {
                                let active = self.mode == mode;
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(if mode == AppMode::Structure { 86.0 } else { 66.0 }, 24.0),
                                    Sense::click(),
                                );
                                let fill = if active {
                                    theme.active_tab_bg
                                } else if resp.hovered() {
                                    theme.hover_bg
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let fg = if active { theme.active_tab_fg } else { theme.on_surface };
                                ui.painter().rect_filled(rect, 5.5, fill);
                                if active {
                                    ui.painter().rect_stroke(
                                        rect,
                                        5.5,
                                        Stroke::new(1.0_f32, theme.focus_ring),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                let ic_rect = Rect::from_min_size(
                                    Pos2::new(rect.left() + 5.0, rect.center().y - 8.0),
                                    Vec2::splat(16.0),
                                );
                                let mut tab_icon_theme = theme;
                                if active {
                                    tab_icon_theme.on_surface = fg;
                                    tab_icon_theme.primary = fg;
                                }
                                paint_tool_icon(ui.painter(), ic_rect, icon, &tab_icon_theme);
                                ui.painter().text(
                                    Pos2::new(ic_rect.right() + 4.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    FontId::proportional(12.0),
                                    fg,
                                );
                                let mode_tip = match mode {
                                    AppMode::Structure => "Structure Mode — draw, edit, and analyze chemical structures",
                                    AppMode::Draw => "Draw Mode — add arrows, geometric shapes, brackets, and text annotations",
                                };
                                if resp.on_hover_text(mode_tip).clicked() {
                                    self.mode = mode;
                                    self.drag = DragState::None;
                                    self.status_msg = match mode {
                                        AppMode::Structure => "Structure Mode — draw and analyze chemical structures".into(),
                                        AppMode::Draw => "Draw Mode — add annotations, boxes, arrows, and text".into(),
                                    };
                                }
                            }
                        });

                    ui.separator();

                    if icon_tool_button_sized(ui, ToolIcon::FileNew, false, "New Blank Document (Ctrl+N)", Vec2::new(28.0, 26.0), &theme) {
                        self.request_action(PendingAction::NewDocument, ctx);
                    }
                    if icon_tool_button_sized(
                        ui,
                        ToolIcon::FileOpen,
                        false,
                        "Open File (Ctrl+O) — JSON, MOL, SDF, SMILES, XYZ",
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.request_action(PendingAction::OpenDialog, ctx);
                    }
                    if icon_tool_button_sized(
                        ui,
                        ToolIcon::FileSave,
                        self.dirty,
                        if self.dirty {
                            "Save Changes (Ctrl+S) — Unsaved changes"
                        } else {
                            "Save Document (Ctrl+S)"
                        },
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.quick_save(ctx);
                    }
                    if icon_tool_button_enabled(
                        ui,
                        ToolIcon::Undo,
                        false,
                        !self.undo_stack.is_empty(),
                        "Undo (Ctrl+Z)",
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.undo();
                    }
                    if icon_tool_button_enabled(
                        ui,
                        ToolIcon::Redo,
                        false,
                        !self.redo_stack.is_empty(),
                        "Redo (Ctrl+Y)",
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.redo();
                    }

                    ui.separator();

                    // Exact 12-level zoom table
                    egui::ComboBox::from_id_salt("zoom_combo")
                        .width(66.0)
                        .selected_text(format!("{:.0}%", self.zoom * 100.0))
                        .show_ui(ui, |ui| {
                            for pct in [10, 25, 50, 100, 150, 200, 300, 400, 800, 1000, 1200, 1400] {
                                if ui
                                    .selectable_label((self.zoom * 100.0).round() as i32 == pct, format!("{}%", pct))
                                    .clicked()
                                {
                                    self.zoom = pct as f32 / 100.0;
                                }
                            }
                        })
                        .response
                        .on_hover_text("Canvas zoom level (use mouse wheel to zoom in/out)");
                    if icon_tool_button_sized(ui, ToolIcon::ZoomFit, false, "Fit / Reset view to center", Vec2::new(28.0, 26.0), &theme) {
                        self.zoom = 1.0;
                        self.initialized_view = false;
                    }
                    if icon_tool_button_sized(ui, ToolIcon::Grid, self.show_grid, "Show Grid (Ctrl+Shift+W)", Vec2::new(28.0, 26.0), &theme) {
                        self.show_grid = !self.show_grid;
                    }

                    ui.separator();

                    // Chemistry intelligence buttons (crisp modern icon + label pills)
                    if icon_label_button(ui, ToolIcon::Clean, "Clean", false, "Clean Structure Geometry (F9)", &theme) {
                        self.push_undo();
                        let bl = self.doc.style.bond_length_px();
                        let sel = self.selected_atoms.clone();
                        clean_structure(self.doc.page_mut(), bl, &sel);
                        self.status_msg = "Cleaned structure geometry".into();
                    }
                    if icon_label_button(ui, ToolIcon::Optimize3D, "3D Opt", false, "3D Structure Optimization (Ctrl+Shift+3)", &theme) {
                        self.push_undo();
                        let bl = self.doc.style.bond_length_px();
                        let sel = self.selected_atoms.clone();
                        optimize_3d(self.doc.page_mut(), bl, &sel);
                        self.struct_tool = StructureTool::Rotate3D;
                        self.status_msg = "3D Optimization complete — drag canvas to rotate in 3D!".into();
                    }
                    if icon_tool_button_sized(ui, ToolIcon::Tautomer, false, "Check Tautomeric Forms (Ctrl+Shift+T)", Vec2::new(28.0, 26.0), &theme) {
                        self.push_undo();
                        let sel = self.selected_atoms.clone();
                        if let Some(m) = toggle_tautomer(self.doc.page_mut(), &sel) {
                            self.status_msg = m;
                        } else {
                            self.status_msg = "No keto-enol or amide-imidic tautomer detected.".into();
                        }
                    }
                    if icon_tool_button_sized(ui, ToolIcon::AddH, false, "Add Explicit Hydrogens (Ctrl+Shift+Y)", Vec2::new(28.0, 26.0), &theme) {
                        self.push_undo();
                        let bl = self.doc.style.bond_length_px();
                        let sel = self.selected_atoms.clone();
                        let n = add_explicit_hydrogens(self.doc.page_mut(), bl, &sel);
                        self.status_msg = format!("Added {} explicit hydrogens", n);
                    }
                    if icon_tool_button_sized(ui, ToolIcon::RemoveH, false, "Remove Explicit Hydrogens (Ctrl+Shift+R)", Vec2::new(28.0, 26.0), &theme) {
                        self.push_undo();
                        let sel = self.selected_atoms.clone();
                        let n = remove_explicit_hydrogens(self.doc.page_mut(), &sel);
                        self.status_msg = format!("Removed {} explicit hydrogens", n);
                    }
                    if icon_tool_button_sized(
                        ui,
                        ToolIcon::Aromaticity,
                        self.doc.style.show_aromatic_circles,
                        "Toggle Aromatic Rings",
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.push_undo();
                        self.doc.style.show_aromatic_circles = !self.doc.style.show_aromatic_circles;
                        let arom = self.doc.style.show_aromatic_circles;
                        set_aromaticity(self.doc.page_mut(), arom);
                    }
                    if icon_tool_button_sized(
                        ui,
                        ToolIcon::AtomNumber,
                        self.doc.style.show_atom_numbers,
                        "Show/Hide Atom Numbers",
                        Vec2::new(28.0, 26.0),
                        &theme,
                    ) {
                        self.doc.style.show_atom_numbers = !self.doc.style.show_atom_numbers;
                        if self.doc.style.show_atom_numbers
                            && self.doc.page().atoms.iter().all(|a| a.atom_number.is_none())
                        {
                            let sel = self.selected_atoms.clone();
                            auto_renumber(self.doc.page_mut(), &sel);
                        }
                    }

                    ui.separator();

                    if icon_label_button(ui, ToolIcon::Smiles, "SMILES", self.smiles_dialog_open, "Import or Export SMILES", &theme) {
                        self.smiles_error = None;
                        self.smiles_dialog_open = true;
                    }
                    if icon_label_button(ui, ToolIcon::MolFile, "MOL", self.mol_dialog_open, "Import or Export MDL Molfile (V2000)", &theme) {
                        self.refresh_mol_buffer();
                        self.mol_dialog_open = true;
                    }
                    if icon_label_button(
                        ui,
                        ToolIcon::DocStyle,
                        "Style",
                        self.style_dialog_open,
                        "Document Style Settings (File > Document Style > Settings)",
                        &theme,
                    ) {
                        self.open_document_style_dialog();
                    }

                    ui.separator();

                    // Quick Interface Theme & Palette Picker trigger
                    let theme_tip = format!(
                        "Interface Theme: {} — Switch visualization mode (Original, Light, Dark) and color palettes",
                        self.ui_theme.display_name()
                    );
                    if icon_label_button(
                        ui,
                        ToolIcon::ThemePalette,
                        "Theme",
                        self.theme_dialog_open,
                        &theme_tip,
                        &theme,
                    ) {
                        self.theme_dialog_open = !self.theme_dialog_open;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_label_button(
                            ui,
                            ToolIcon::PanelRight,
                            "Properties",
                            self.show_props_panel,
                            "Show or hide Calculated Properties panel",
                            &theme,
                        ) {
                            self.show_props_panel = !self.show_props_panel;
                        }
                    });
                });
            });

        // Row 2: Context-sensitive Structure or Draw tools
        TopBottomPanel::top("toolbar_row2")
            .exact_height(36.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.panel_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(8, 3)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 2.0);
                    match self.mode {
                        AppMode::Structure => {
                            let tools: &[(StructureTool, ToolIcon, &str)] = &[
                                (StructureTool::SelectMove, ToolIcon::SelectMove, "Select / Move"),
                                (StructureTool::SelectRotateResize, ToolIcon::RotateResize, "Select / Rotate / Resize"),
                                (StructureTool::Rotate3D, ToolIcon::Rotate3D, "3D Rotation (drag to orbit in 3D)"),
                                (StructureTool::Lasso, ToolIcon::Lasso, "Lasso Selection"),
                                (StructureTool::DrawNormal, ToolIcon::DrawNormal, "Draw Normal (click/drag bonds; click bond to cycle order)"),
                                (StructureTool::DrawContinuous, ToolIcon::DrawContinuous, "Draw Continuous"),
                                (StructureTool::DrawChains, ToolIcon::DrawChains, "Draw Chains (drag zigzag C2..Cn)"),
                                (StructureTool::UpStereo, ToolIcon::UpStereo, "Up Stereo Bond (Solid Wedge)"),
                                (StructureTool::DownStereo, ToolIcon::DownStereo, "Down Stereo Bond (Hashed Wedge)"),
                                (StructureTool::UndefinedStereo, ToolIcon::WavyStereo, "Undefined Stereo Bond (Wavy)"),
                                (StructureTool::AromaticBond, ToolIcon::AromaticBond, "Delocalized / Aromatic Bond"),
                                (StructureTool::CoordBond, ToolIcon::CoordBond, "Coordinating Bond (Arrow)"),
                                (StructureTool::ReactionPlus, ToolIcon::ReactionPlus, "Reaction Plus (+)"),
                                (StructureTool::ReactionArrow, ToolIcon::ReactionArrow, "Reaction Arrow"),
                                (StructureTool::PolymerBracket, ToolIcon::Brackets, "Polymer Brackets Tool"),
                                (StructureTool::AtomMap, ToolIcon::AtomMap, "Atom-Atom Mapping"),
                                (StructureTool::Eraser, ToolIcon::Eraser, "Delete / Eraser"),
                            ];
                            for (idx, &(tool, icon, tip)) in tools.iter().enumerate() {
                                if idx == 4 || idx == 12 || idx == 16 {
                                    ui.separator();
                                }
                                let active = self.struct_tool == tool;
                                if icon_tool_button(ui, icon, active, tip, &theme) {
                                    self.struct_tool = tool;
                                    self.continuous_anchor = None;
                                    self.status_msg = tip.into();
                                }
                            }

                            ui.separator();

                            // Modernized bond-orientation & flip icon buttons (exact same actions)
                            if icon_tool_button(
                                ui,
                                ToolIcon::BondHoriz,
                                self.struct_tool == StructureTool::SetBondHoriz,
                                "Set Bond Horizontally (click a bond)",
                                &theme,
                            ) {
                                self.struct_tool = StructureTool::SetBondHoriz;
                                self.status_msg = "Click any bond to align horizontally".into();
                            }
                            if icon_tool_button(
                                ui,
                                ToolIcon::BondVert,
                                self.struct_tool == StructureTool::SetBondVert,
                                "Set Bond Vertically (click a bond)",
                                &theme,
                            ) {
                                self.struct_tool = StructureTool::SetBondVert;
                                self.status_msg = "Click any bond to align vertically".into();
                            }
                            if icon_tool_button(
                                ui,
                                ToolIcon::FlipOnBond,
                                self.struct_tool == StructureTool::FlipOnBond,
                                "Flip on Bond (click a bond)",
                                &theme,
                            ) {
                                self.struct_tool = StructureTool::FlipOnBond;
                                self.status_msg = "Click any bond to flip across its axis".into();
                            }

                            // Show Arrow style selector when ReactionArrow is active
                            if self.struct_tool == StructureTool::ReactionArrow {
                                ui.separator();
                                egui::ComboBox::from_id_salt("arrow_kind")
                                    .width(120.0)
                                    .selected_text(self.active_arrow_kind.label())
                                    .show_ui(ui, |ui| {
                                        for k in [
                                            ArrowKind::Forward,
                                            ArrowKind::Equilibrium,
                                            ArrowKind::Resonance,
                                            ArrowKind::Retrosynthesis,
                                        ] {
                                            ui.selectable_value(&mut self.active_arrow_kind, k, k.label());
                                        }
                                    })
                                    .response
                                    .on_hover_text("Reaction arrow style (Forward, Equilibrium, Resonance, Retrosynthesis)");
                                ui.add(egui::TextEdit::singleline(&mut self.arrow_above_text).desired_width(54.0).hint_text("Above"))
                                    .on_hover_text("Reagent or catalyst text displayed above the reaction arrow");
                                ui.add(egui::TextEdit::singleline(&mut self.arrow_below_text).desired_width(44.0).hint_text("Below"))
                                    .on_hover_text("Conditions text displayed below the reaction arrow (e.g., heat, solvent)");
                            }
                        }
                        AppMode::Draw => {
                            let dtools: &[(DrawTool, ToolIcon, &str)] = &[
                                (DrawTool::Select, ToolIcon::SelectMove, "Select / Move Draw Objects"),
                                (DrawTool::Line, ToolIcon::DrawLine, "Line — click and drag to draw a straight line"),
                                (DrawTool::Arrow, ToolIcon::DrawArrow, "Arrow — click and drag to draw a directional arrow"),
                                (DrawTool::Rectangle, ToolIcon::DrawRect, "Rectangle — click and drag to draw a box"),
                                (DrawTool::RoundedRect, ToolIcon::DrawRoundRect, "Rounded Rectangle — click and drag to draw a rounded box"),
                                (DrawTool::Ellipse, ToolIcon::DrawEllipse, "Ellipse — click and drag to draw a circle or oval"),
                                (DrawTool::BracketBox, ToolIcon::Brackets, "Brackets — draw square grouping brackets"),
                                (DrawTool::Text, ToolIcon::DrawText, "Text Box — click canvas to place a text label"),
                            ];
                            for &(dt, icon, tip) in dtools {
                                if icon_tool_button(ui, icon, self.draw_tool == dt, tip, &theme) {
                                    self.draw_tool = dt;
                                    self.status_msg = tip.into();
                                }
                            }
                            ui.separator();
                            ui.label("Width:");
                            ui.add(egui::DragValue::new(&mut self.draw_stroke_width).range(1.0..=10.0).speed(0.2))
                                .on_hover_text("Stroke line thickness in pixels");
                            ui.checkbox(&mut self.draw_use_fill, "Fill")
                                .on_hover_text("Fill drawn shapes with a translucent tint of the active color");
                            if self.draw_tool == DrawTool::Text {
                                ui.separator();
                                ui.label("Text:");
                                ui.add(egui::TextEdit::singleline(&mut self.draw_text_buf).desired_width(140.0))
                                    .on_hover_text("Text content to place when clicking the canvas");
                                let mut size_pt = self.draw_font_size / PT_TO_PX;
                                if ui
                                    .add(egui::DragValue::new(&mut size_pt).range(4.0..=72.0).speed(0.2).suffix(" pt"))
                                    .on_hover_text("Text box font size in points")
                                    .changed()
                                {
                                    self.draw_font_size = size_pt * PT_TO_PX;
                                }
                            }
                            ui.separator();
                            let palette: &[([u8; 4], &str)] = &[
                                ([20, 20, 20, 255], "Black"),
                                ([210, 32, 32, 255], "Red"),
                                ([140, 20, 20, 255], "Dark Red"),
                                ([218, 152, 16, 255], "Amber / Gold"),
                                ([36, 150, 52, 255], "Green"),
                                ([24, 156, 176, 255], "Teal"),
                                ([32, 74, 202, 255], "Blue"),
                                ([156, 36, 168, 255], "Purple"),
                                ([120, 120, 120, 255], "Gray"),
                            ];
                            for &(col, cname) in palette {
                                let c32 = Color32::from_rgba_unmultiplied(col[0], col[1], col[2], 255);
                                let sel = self.draw_stroke_color == col;
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(19.0), Sense::click());
                                ui.painter().rect_filled(r, 5.0, c32);
                                if sel {
                                    ui.painter().rect_stroke(r.expand(1.5), 6.0, Stroke::new(1.6_f32, theme.focus_ring), egui::StrokeKind::Outside);
                                }
                                if resp.on_hover_text(format!("Draw color: {}", cname)).clicked() {
                                    self.draw_stroke_color = col;
                                    self.draw_fill_color = [col[0], col[1], col[2], 70];
                                }
                            }
                        }
                    }
                });
            });
    }

    pub(super) fn draw_left_atoms_panel(&mut self, ctx: &Context) {
        let theme = self.theme_palette();
        egui::SidePanel::left("left_atoms_bar")
            .resizable(false)
            .exact_width(48.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.chrome_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(5, 7)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 3.5);

                    // Modern Periodic Table button (F7) with mini table icon
                    if icon_tool_button_sized(
                        ui,
                        ToolIcon::PeriodicTable,
                        self.periodic_table_open,
                        "Periodic Table of Elements (F7)",
                        Vec2::new(36.0, 28.0),
                        &theme,
                    ) {
                        self.periodic_table_open = !self.periodic_table_open;
                    }

                    ui.separator();

                    for &sym in QUICK_ELEMENTS {
                        let active = self.active_element == sym
                            && self.mode == AppMode::Structure
                            && matches!(
                                self.struct_tool,
                                StructureTool::DrawNormal
                                    | StructureTool::DrawContinuous
                                    | StructureTool::DrawChains
                            );
                        let el_col = lookup_element(sym)
                            .map(|e| e.color_for_bg(theme.is_dark, theme.on_surface))
                            .unwrap_or(theme.on_surface);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0, 24.0), Sense::click());
                        let fill = if active {
                            theme.highlight_bg
                        } else if resp.hovered() {
                            theme.hover_bg
                        } else {
                            theme.button_bg
                        };
                        let stroke = if active {
                            Stroke::new(1.5_f32, theme.focus_ring)
                        } else if resp.hovered() {
                            Stroke::new(1.0_f32, theme.focus_ring)
                        } else {
                            Stroke::new(0.8_f32, theme.border)
                        };
                        ui.painter().rect_filled(rect, 6.0, fill);
                        ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            sym,
                            FontId::proportional(13.0),
                            el_col,
                        );
                        let el_tip = if let Some(info) = lookup_element(sym) {
                            if sym.len() == 1 {
                                format!("Draw with {} ({}) — Hotkey: {}", info.name, sym, sym)
                            } else {
                                format!("Draw with {} ({})", info.name, sym)
                            }
                        } else {
                            format!("Draw with element {}", sym)
                        };
                        if resp.on_hover_text(el_tip).clicked() {
                            self.mode = AppMode::Structure;
                            self.active_element = sym.into();
                            if !matches!(
                                self.struct_tool,
                                StructureTool::DrawNormal
                                    | StructureTool::DrawContinuous
                                    | StructureTool::DrawChains
                            ) {
                                self.struct_tool = StructureTool::DrawNormal;
                            }
                            self.status_msg = format!("Selected element {}", sym);
                        }
                    }

                    ui.separator();

                    // Charge +, Charge -, Radical, Edit Label
                    let extras: &[(StructureTool, ToolIcon, &str)] = &[
                        (StructureTool::ChargePlus, ToolIcon::ChargePlus, "Increment (+) Formal Charge"),
                        (StructureTool::ChargeMinus, ToolIcon::ChargeMinus, "Decrement (-) Formal Charge"),
                        (StructureTool::Radical, ToolIcon::Radical, "Toggle Radical Electron (•)"),
                        (StructureTool::EditAtomLabel, ToolIcon::EditLabel, "Edit Atom Properties & Label"),
                    ];
                    for &(t, ic, tip) in extras {
                        if icon_tool_button_sized(ui, ic, self.struct_tool == t, tip, Vec2::new(34.0, 26.0), &theme) {
                            self.mode = AppMode::Structure;
                            self.struct_tool = t;
                            self.status_msg = tip.into();
                        }
                    }
                });
            });
    }

    pub(super) fn draw_right_panels(&mut self, ctx: &Context) {
        let theme = self.theme_palette();
        // Rightmost: Quick Templates & Radicals bar
        egui::SidePanel::right("right_templates_bar")
            .resizable(false)
            .exact_width(60.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.chrome_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(5, 7)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(2.0, 3.5);

                    // Modern Template Window button (F5) with gallery icon
                    let (trect, tresp) = ui.allocate_exact_size(Vec2::new(48.0, 28.0), Sense::click());
                    let tfill = if self.template_window_open {
                        theme.highlight_bg
                    } else if tresp.hovered() {
                        theme.hover_bg
                    } else {
                        theme.active_tab_bg
                    };
                    ui.painter().rect_filled(trect, 6.0, tfill);
                    ui.painter().rect_stroke(
                        trect,
                        6.0,
                        Stroke::new(1.0_f32, theme.focus_ring),
                        egui::StrokeKind::Inside,
                    );
                    let ic_r = Rect::from_min_size(
                        Pos2::new(trect.left() + 6.0, trect.center().y - 7.0),
                        Vec2::splat(14.0),
                    );
                    let f5_fg = if self.template_window_open || tresp.hovered() {
                        theme.on_surface
                    } else {
                        theme.active_tab_fg
                    };
                    let mut f5_icon_theme = theme;
                    f5_icon_theme.on_surface = f5_fg;
                    f5_icon_theme.primary = f5_fg;
                    paint_tool_icon(ui.painter(), ic_r, ToolIcon::TemplateGallery, &f5_icon_theme);
                    ui.painter().text(
                        Pos2::new(ic_r.right() + 4.0, trect.center().y),
                        Align2::LEFT_CENTER,
                        "F5",
                        FontId::proportional(11.0),
                        f5_fg,
                    );
                    if tresp.on_hover_text("Open Template Window (F5)").clicked() {
                        self.template_window_open = !self.template_window_open;
                    }

                    ui.separator();

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            for &tid in QUICK_TEMPLATE_IDS {
                                let Some(tpl) = self.templates.iter().find(|t| t.id == tid) else {
                                    continue;
                                };
                                let active = self.mode == AppMode::Structure
                                    && self.struct_tool == StructureTool::PlaceTemplate
                                    && self.active_template_id == tid;

                                let maybe_icon = match tid {
                                    "benzene" => Some(ToolIcon::Benzene),
                                    "cyclohexane" => Some(ToolIcon::Cyclohexane),
                                    "cyclopentane" => Some(ToolIcon::Cyclopentane),
                                    "cyclobutane" => Some(ToolIcon::Cyclobutane),
                                    "cyclopropane" => Some(ToolIcon::Cyclopropane),
                                    "cycloheptane" => Some(ToolIcon::Cycloheptane),
                                    "naphthalene" => Some(ToolIcon::Naphthalene),
                                    _ => None,
                                };

                                let pretty_label = match tpl.short_label {
                                    "NO2" => "NO₂",
                                    "CF3" => "CF₃",
                                    "SO3H" => "SO₃H",
                                    other => other,
                                };

                                let tip = format!(
                                    "{} — click canvas to place, click atom to attach, click bond to fuse",
                                    tpl.name
                                );
                                let clicked = if let Some(ic) = maybe_icon {
                                    icon_tool_button_sized(ui, ic, active, &tip, Vec2::new(48.0, 28.0), &theme)
                                } else {
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::click());
                                    let fill = if active {
                                        theme.highlight_bg
                                    } else if resp.hovered() {
                                        theme.hover_bg
                                    } else {
                                        theme.button_bg
                                    };
                                    let stroke = if active {
                                        Stroke::new(1.4_f32, theme.focus_ring)
                                    } else if resp.hovered() {
                                        Stroke::new(1.0_f32, theme.focus_ring)
                                    } else {
                                        Stroke::new(0.8_f32, theme.border)
                                    };
                                    ui.painter().rect_filled(rect, 6.0, fill);
                                    ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
                                    ui.painter().text(
                                        rect.center(),
                                        Align2::CENTER_CENTER,
                                        pretty_label,
                                        FontId::proportional(11.0),
                                        theme.on_surface,
                                    );
                                    resp.on_hover_text(&tip).clicked()
                                };

                                if clicked {
                                    self.mode = AppMode::Structure;
                                    self.struct_tool = StructureTool::PlaceTemplate;
                                    self.active_template_id = tid.into();
                                    self.status_msg = format!("Template active: {} (click canvas, atom, or bond)", tpl.name);
                                }
                            }
                        });
                    });
                });
            });

        // Collapsible Live Molecular Properties Inspector Panel
        if self.show_props_panel {
            let props = calculate_properties(self.doc.page(), &self.selected_atoms);
            let smi = export_smiles(self.doc.page(), &self.selected_atoms);

            egui::SidePanel::right("properties_inspector")
                .resizable(true)
                .default_width(236.0)
                .min_width(196.0)
                .max_width(310.0)
                .frame(
                    egui::Frame::new()
                        .fill(theme.panel_bg)
                        .stroke(Stroke::new(0.6_f32, theme.border))
                        .inner_margin(egui::Margin::symmetric(10, 10)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Calculated Properties")
                                .strong()
                                .size(13.5)
                                .color(theme.heading),
                        );
                    });
                    ui.add_space(2.0);
                    ui.separator();

                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if props.atom_count_heavy == 0 && props.atom_count_total == 0 {
                            ui.label(
                                egui::RichText::new("Draw or import a structure to inspect live properties.")
                                    .italics()
                                    .color(theme.on_surface_muted),
                            );
                            return;
                        }

                        let scope_lbl = if self.selected_atoms.is_empty() {
                            format!("All ({} fragment{})", props.fragment_count, if props.fragment_count == 1 { "" } else { "s" })
                        } else {
                            format!("Selected ({} atoms)", self.selected_atoms.len())
                        };
                        ui.label(egui::RichText::new(scope_lbl).size(11.0).color(theme.on_surface_muted));
                        ui.add_space(5.0);

                        // Modern elevated Formula & FW card
                        egui::Frame::new()
                            .fill(theme.surface)
                            .stroke(Stroke::new(1.0_f32, theme.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(egui::RichText::new("MOLECULAR FORMULA").size(9.5).strong().color(theme.on_surface_muted));
                                ui.label(
                                    egui::RichText::new(&props.formula_pretty)
                                        .strong()
                                        .size(16.5)
                                        .color(theme.heading),
                                );
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new("FORMULA WEIGHT").size(9.5).strong().color(theme.on_surface_muted));
                                ui.label(
                                    egui::RichText::new(format!("{:.4} g/mol", props.formula_weight))
                                        .strong()
                                        .size(13.0)
                                        .color(theme.on_surface),
                                );
                            });

                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Composition").strong().size(11.5).color(theme.heading));
                        let comp_str = props
                            .composition
                            .iter()
                            .map(|(el, pct)| format!("{} {:.2}%", el, pct))
                            .collect::<Vec<_>>()
                            .join("  ·  ");
                        ui.label(egui::RichText::new(comp_str).size(11.0).color(theme.on_surface));

                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Mass Spectrometry").strong().size(11.5).color(theme.heading));
                        prop_grid(ui, "mass_grid", &[
                            ("Monoisotopic Mass", format!("{:.6} Da", props.monoisotopic_mass)),
                            ("Nominal Mass", format!("{} Da", props.nominal_mass)),
                            ("M+", format!("{:.6} Da", props.m_plus)),
                            ("M-", format!("{:.6} Da", props.m_minus)),
                            ("[M+H]+", format!("{:.6} Da", props.m_plus_h)),
                            ("[M-H]-", format!("{:.6} Da", props.m_minus_h)),
                        ], &theme);

                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Physicochemical (Est.)").strong().size(11.5).color(theme.heading));
                        prop_grid(ui, "phys_grid", &[
                            ("Molar Refractivity", format!("{:.2} cm³", props.molar_refractivity)),
                            ("Molar Volume", format!("{:.1} cm³", props.molar_volume)),
                            ("Parachor", format!("{:.1} cm³", props.parachor)),
                            ("Index of Refraction", format!("{:.3}", props.index_of_refraction)),
                            ("Surface Tension", format!("{:.1} dyne/cm", props.surface_tension)),
                            ("Density", format!("{:.2} g/cm³", props.density)),
                            ("Polarizability", format!("{:.2} ×10^-24 cm³", props.polarizability)),
                            ("Est. Boiling Point", format!("{:.1} °C", props.boiling_point_c)),
                        ], &theme);

                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Topology").strong().size(11.5).color(theme.heading));
                        prop_grid(ui, "topo_grid", &[
                            ("Heavy / Total Atoms", format!("{} / {}", props.atom_count_heavy, props.atom_count_total)),
                            ("Bonds / Rings", format!("{} / {}", props.bond_count, props.ring_count)),
                        ], &theme);

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("SMILES").strong().size(11.5).color(theme.heading));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .small_button("Copy")
                                    .on_hover_text("Copy SMILES string to clipboard")
                                    .clicked()
                                {
                                    ctx.copy_text(smi.clone());
                                    self.status_msg = format!("Copied SMILES to clipboard{}", self.smiles_stereo_note());
                                }
                            });
                        });
                        let mut smi_view = smi;
                        ui.add(
                            egui::TextEdit::multiline(&mut smi_view)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
                });
        }
    }

    pub(super) fn draw_bottom_bars(&mut self, ctx: &Context) {
        let theme = self.theme_palette();
        let props = calculate_properties(self.doc.page(), &self.selected_atoms);

        // Status Bar + Instant Help Bar + Page Tabs
        TopBottomPanel::bottom("bottom_status_and_pages")
            .exact_height(54.0)
            .frame(
                egui::Frame::new()
                    .fill(theme.chrome_bg)
                    .stroke(Stroke::new(0.6_f32, theme.border))
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ctx, |ui| {
                // Row 1: Page tabs
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
                    let mut switch_to = None;
                    let mut delete_page_idx = None;
                    let multi_page = self.doc.pages.len() > 1;
                    for (idx, p) in self.doc.pages.iter().enumerate() {
                        let active = idx == self.doc.active_page;
                        let show_close = active && multi_page;
                        let tab_w = if show_close { 76.0 } else { 62.0 };
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(tab_w, 22.0), Sense::click());
                        let fill = if active {
                            theme.surface
                        } else if resp.hovered() {
                            theme.hover_bg
                        } else {
                            theme.inactive_tab_bg
                        };
                        let fg = if active { theme.on_surface } else { theme.on_surface_muted };
                        ui.painter().rect_filled(rect, 5.5, fill);
                        ui.painter().rect_stroke(
                            rect,
                            5.5,
                            Stroke::new(
                                if active { 1.1 } else { 0.8_f32 },
                                if active { theme.focus_ring } else { theme.border },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        if active {
                            ui.painter().rect_filled(
                                Rect::from_min_max(
                                    Pos2::new(rect.left() + 8.0, rect.bottom() - 2.5),
                                    Pos2::new(rect.right() - 8.0, rect.bottom() - 0.5),
                                ),
                                1.0,
                                theme.primary,
                            );
                        }
                        let text_x = if show_close {
                            rect.left() + (rect.width() - 16.0) * 0.5
                        } else {
                            rect.center().x
                        };
                        ui.painter().text(
                            Pos2::new(text_x, rect.center().y),
                            Align2::CENTER_CENTER,
                            &p.name,
                            FontId::proportional(11.5),
                            fg,
                        );
                        let mut closed_clicked = false;
                        if show_close {
                            let close_r = Rect::from_center_size(
                                Pos2::new(rect.right() - 10.0, rect.center().y),
                                Vec2::splat(13.0),
                            );
                            let close_resp = ui
                                .interact(close_r, ui.id().with(("page_close", idx)), Sense::click())
                                .on_hover_text(format!("Delete {}", p.name));
                            if close_resp.hovered() {
                                ui.painter().rect_filled(close_r, 3.0, theme.hover_bg);
                            }
                            ui.painter().text(
                                close_r.center(),
                                Align2::CENTER_CENTER,
                                "×",
                                FontId::proportional(12.0),
                                if close_resp.hovered() {
                                    theme.danger
                                } else {
                                    theme.on_surface_muted
                                },
                            );
                            if close_resp.clicked() {
                                delete_page_idx = Some(idx);
                                closed_clicked = true;
                            }
                        }
                        if !closed_clicked
                            && resp
                                .on_hover_text(format!(
                                    "Switch to {} ({} atoms)",
                                    p.name,
                                    p.atoms.len()
                                ))
                                .clicked()
                        {
                            switch_to = Some(idx);
                        }
                    }
                    if let Some(idx) = switch_to {
                        self.doc.active_page = idx;
                        self.selected_atoms.clear();
                        self.selected_bonds.clear();
                        self.selected_objects.clear();
                    }
                    if let Some(idx) = delete_page_idx {
                        self.request_action(PendingAction::DeletePage(idx), ctx);
                    }
                    if ui.small_button("+").on_hover_text("Add a new blank page").clicked() {
                        self.push_undo();
                        let n = self.doc.pages.len() + 1;
                        self.doc.pages.push(Page::new(format!("Page {}", n)));
                        self.doc.active_page = self.doc.pages.len() - 1;
                        self.selected_atoms.clear();
                    }

                    ui.separator();

                    // Live formula summary on bottom strip
                    if !props.formula_pretty.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}   ·   FW: {:.2}   ·   Fragments: {}",
                                props.formula_pretty, props.formula_weight, props.fragment_count
                            ))
                            .strong()
                            .size(11.5)
                            .color(theme.heading),
                        );
                    } else {
                        ui.label(egui::RichText::new("Empty Page").size(11.5).color(theme.on_surface_muted));
                    }
                });

                // Row 2: Instant help & status strip
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&self.status_msg)
                            .size(11.0)
                            .color(theme.on_surface),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let unsaved_tag = if self.dirty { "  ·  Unsaved*" } else { "" };
                        ui.label(
                            egui::RichText::new(format!(
                                "Zoom: {:.0}%  ·  Element: {}  ·  Colors: {}  ·  Style: {}  ·  Theme: {}{}",
                                self.zoom * 100.0,
                                self.active_element,
                                self.doc.style.color_scheme.label(),
                                self.doc.style.name,
                                self.ui_theme.display_name(),
                                unsaved_tag,
                            ))
                            .size(11.0)
                            .color(theme.on_surface_muted),
                        )
                        .on_hover_text("Current canvas zoom, active drawing element, atom color scheme, document style, and interface theme");
                    });
                });
            });
    }
}
