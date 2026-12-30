//! Editing commands and keyboard shortcuts.

use super::*;

impl MolSketchApp {
    pub(super) fn push_undo(&mut self) {
        self.undo_stack.push(self.doc.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.dirty = true;
    }

    pub(super) fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.doc.clone());
            self.doc = prev;
            self.selected_atoms.clear();
            self.selected_bonds.clear();
            self.selected_objects.clear();
            self.dirty = true;
            self.status_msg = "Undo".into();
        }
    }

    pub(super) fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.doc.clone());
            self.doc = next;
            self.selected_atoms.clear();
            self.selected_bonds.clear();
            self.selected_objects.clear();
            self.dirty = true;
            self.status_msg = "Redo".into();
        }
    }

    pub(super) fn selection(&self) -> Selection {
        Selection {
            atoms: self.selected_atoms.clone(),
            bonds: self.selected_bonds.clone(),
            objects: self.selected_objects.clone(),
        }
    }

    pub(super) fn select(&mut self, selection: Selection) {
        self.selected_atoms = selection.atoms;
        self.selected_bonds = selection.bonds;
        self.selected_objects = selection.objects;
    }

    pub(super) fn select_all(&mut self) {
        self.select(Selection::all(self.doc.page()));
        self.status_msg = format!(
            "Selected {} atoms and {} objects",
            self.selected_atoms.len(),
            self.selected_objects.len()
        );
    }

    /// Switch to the selection tool of the current mode, so new content can be dragged at once.
    fn use_select_tool(&mut self) {
        self.struct_tool = StructureTool::SelectMove;
        self.draw_tool = DrawTool::Select;
    }

    pub(super) fn delete_selection(&mut self) {
        let selection = self.selection();
        if selection.is_empty() {
            return;
        }
        self.push_undo();
        selection::remove(self.doc.page_mut(), &selection);
        self.select(Selection::default());
        self.status_msg = "Deleted selection".into();
    }

    /// Copy the selection. Other programs receive the structure as SMILES.
    pub(super) fn copy_selection(&mut self, ctx: &Context) -> bool {
        let part = selection::extract(self.doc.page(), &self.selection());
        if !Self::page_has_content(&part) {
            self.status_msg = "Nothing is selected".into();
            return false;
        }
        let text = if part.atoms.is_empty() {
            "[CheMol drawing]".to_string()
        } else {
            export_smiles(&part, &HashSet::new())
        };
        self.status_msg = "Copied selection".into();
        ctx.copy_text(text.clone());
        self.copied = Some((part, text));
        self.paste_count = 0;
        true
    }

    pub(super) fn cut_selection(&mut self, ctx: &Context) {
        if self.copy_selection(ctx) {
            self.delete_selection();
            self.status_msg = "Cut selection".into();
        }
    }

    pub(super) fn duplicate_selection(&mut self) {
        let part = selection::extract(self.doc.page(), &self.selection());
        if !Self::page_has_content(&part) {
            self.status_msg = "Nothing is selected".into();
            return;
        }
        self.push_undo();
        let added = selection::insert(self.doc.page_mut(), &part, Vec2::splat(DEFAULT_GRID_SPACING));
        self.select(added);
        self.use_select_tool();
        self.status_msg = "Duplicated selection".into();
    }

    /// Paste what was copied here, or a SMILES or Molfile from another program.
    pub(super) fn paste_text(&mut self, text: &str) {
        let same = |copied: &str| copied.trim() == text.trim();
        if let Some((part, _)) = self.copied.as_ref().filter(|(_, t)| same(t)) {
            let part = part.clone();
            self.paste_count += 1;
            let offset = Vec2::splat(DEFAULT_GRID_SPACING * self.paste_count as f32);
            self.push_undo();
            let added = selection::insert(self.doc.page_mut(), &part, offset);
            self.select(added);
            self.use_select_tool();
            self.status_msg = "Pasted".into();
            return;
        }

        let at = self.pointer_world.unwrap_or(self.canvas_center);
        let bond = self.doc.style.bond_length_px();
        let mut part = Page::new("");
        let is_molfile = text.contains("M  END");
        let result = if is_molfile {
            import_mol_v2000(&mut part, text, at.x, at.y, bond).map(|ids| SmilesImport { ids, lost_stereo: 0 })
        } else if text.trim().lines().count() == 1 {
            import_smiles(&mut part, text.trim(), at.x, at.y, bond)
        } else {
            Err("it is neither a SMILES nor a Molfile".into())
        };
        match result {
            Ok(read) if !read.ids.is_empty() => {
                self.push_undo();
                let added = selection::insert(self.doc.page_mut(), &part, Vec2::ZERO);
                self.select(added);
                self.use_select_tool();
                let kind = if is_molfile { "Molfile" } else { "SMILES" };
                self.status_msg = format!("Pasted {kind}: {} atoms", read.ids.len());
                self.import_notice = lost_stereo_notice(read.lost_stereo);
            }
            Ok(_) => self.status_msg = "The clipboard has no atoms".into(),
            Err(e) => self.status_msg = format!("Cannot paste the clipboard text: {e}"),
        }
    }

    /// Properties and SMILES of the selection, or of the page if nothing is selected.
    pub(super) fn derived(&mut self) -> &mut Derived {
        let key = self.doc.page().structure_key();
        if !self.derived.as_ref().is_some_and(|d| d.key == key && d.selection == self.selected_atoms) {
            self.derived = None;
        }
        let (doc, selection) = (&self.doc, &self.selected_atoms);
        self.derived.get_or_insert_with(|| Derived {
            key,
            selection: selection.clone(),
            properties: calculate_properties(doc.page(), selection),
            smiles: export_smiles(doc.page(), selection),
            issues: None,
        })
    }

    /// Keep R/S and E/Z in step with the drawing while they are shown.
    pub(super) fn refresh_descriptors(&mut self) {
        if !self.doc.style.show_stereo_descriptors {
            self.labelled_pages.clear();
            return;
        }
        self.labelled_pages.resize(self.doc.pages.len(), 0);
        for (page, seen) in self.doc.pages.iter_mut().zip(&mut self.labelled_pages) {
            let key = page.structure_key();
            if *seen != key {
                crate::stereo::label_page(page);
                *seen = key;
            }
        }
    }

    pub(super) fn draw_validation(&mut self, ctx: &Context) {
        if !self.validation_open {
            return;
        }
        if self.derived().issues.is_none() {
            let found = check(self.doc.page());
            self.derived().issues = Some(found);
        }
        let issues = self.derived().issues.clone().unwrap_or_default();
        let theme = self.theme_palette();
        let mut open = true;
        if let Some(i) = validation_window(ctx, &mut open, &issues, &theme) {
            self.go_to(&issues[i]);
        }
        self.validation_open = open;
    }

    pub(super) fn run_iupac_nomenclature(&mut self) {
        let outcome = crate::nomenclature::generate_iupac_name_for_page(
            self.doc.page(),
            &self.selected_atoms,
        );
        self.status_msg = match &outcome {
            Ok(res) => format!("IUPAC name: {}", res.name),
            Err(err) => format!("IUPAC nomenclature: {}", err),
        };
        self.iupac_outcome = Some(outcome);
        self.iupac_dialog_open = true;
    }

    pub(super) fn draw_iupac_dialog(&mut self, ctx: &Context) {
        if !self.iupac_dialog_open {
            return;
        }
        let theme = self.theme_palette();
        let mut open = true;
        let action = crate::ui::iupac::iupac_window(
            ctx,
            &mut open,
            self.iupac_outcome.as_ref(),
            &theme,
        );
        self.iupac_dialog_open = open;
        if let Some(act) = action {
            match act {
                crate::ui::iupac::IupacAction::CopyName(name) => {
                    ctx.copy_text(name.clone());
                    self.status_msg = format!("Copied IUPAC name: {name}");
                }
                crate::ui::iupac::IupacAction::CopySmiles(smi) => {
                    ctx.copy_text(smi.clone());
                    self.status_msg = format!("Copied SMILES: {smi}");
                }
                crate::ui::iupac::IupacAction::InsertBelowStructure(name) => {
                    self.push_undo();
                    let sel = self.selected_atoms.clone();
                    let font_size = self.doc.style.atom_font_size_pt * crate::model::PT_TO_PX;
                    let page = self.doc.page_mut();
                    let (mut min_x, mut max_x, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
                    for a in &page.atoms {
                        if sel.is_empty() || sel.contains(&a.id) {
                            min_x = min_x.min(a.x);
                            max_x = max_x.max(a.x);
                            max_y = max_y.max(a.y);
                        }
                    }
                    let cx = if min_x.is_finite() { (min_x + max_x) * 0.5_f32 } else { 200.0_f32 };
                    let y = if max_y.is_finite() { max_y + 28.0_f32 } else { 200.0_f32 };
                    let id = page.alloc_id();
                    page.draw_objects.push(crate::model::DrawObject {
                        id,
                        kind: crate::model::DrawKind::Text,
                        x1: cx - (name.len() as f32 * font_size * 0.25_f32),
                        y1: y,
                        x2: cx + (name.len() as f32 * font_size * 0.25_f32),
                        y2: y + font_size,
                        stroke: [0, 0, 0, 255],
                        fill: None,
                        stroke_width: 1.0_f32,
                        text: name.clone(),
                        font_size,
                    });
                    self.dirty = true;
                    self.status_msg = format!("Inserted IUPAC name: {name}");
                }
                crate::ui::iupac::IupacAction::Regenerate => {
                    self.run_iupac_nomenclature();
                }
            }
        }
    }

    pub(super) fn open_canvas_size_dialog(&mut self) {
        self.canvas_size_draft = self.doc.canvas_size;
        self.canvas_size_dialog_open = true;
    }

    pub(super) fn draw_canvas_size_dialog(&mut self, ctx: &Context) {
        if !self.canvas_size_dialog_open {
            return;
        }
        let theme = self.theme_palette();
        let mut open = true;
        let action = crate::ui::canvas_size::canvas_size_window(
            ctx,
            &mut open,
            &mut self.canvas_size_draft,
            &mut self.canvas_size_unit,
            &theme,
        );
        self.canvas_size_dialog_open = open;
        if let Some(act) = action {
            match act {
                crate::ui::canvas_size::CanvasSizeAction::ApplyToDocument => {
                    self.push_undo();
                    self.doc.canvas_size = self.canvas_size_draft;
                    self.dirty = true;
                    self.initialized_view = false;
                    self.canvas_size_dialog_open = false;
                    self.status_msg = format!(
                        "Canvas size set to {}",
                        self.doc.canvas_size.preset.label()
                    );
                }
                crate::ui::canvas_size::CanvasSizeAction::SetAsGlobalDefault => {
                    self.global_default_canvas_size = self.canvas_size_draft;
                    self.doc.canvas_size = self.canvas_size_draft;
                    self.dirty = true;
                    self.initialized_view = false;
                    self.save_display_options();
                    self.canvas_size_dialog_open = false;
                    self.status_msg = format!(
                        "Global default canvas size set to {}",
                        self.global_default_canvas_size.preset.label()
                    );
                }
                crate::ui::canvas_size::CanvasSizeAction::Cancel => {
                    self.canvas_size_dialog_open = false;
                }
            }
        }
    }

    pub fn open_about(&mut self) {
        self.about_open = true;
    }

    /// Select what a problem is about and bring it to the middle of the canvas.
    pub(super) fn go_to(&mut self, issue: &Issue) {
        self.selected_objects.clear();
        self.selected_atoms = issue.atoms.iter().copied().collect();
        self.selected_bonds = issue.bonds.iter().copied().collect();
        self.use_select_tool();
        let at: Vec<Vec2> =
            issue.atoms.iter().filter_map(|id| self.doc.page().find_atom(*id)).map(|a| Vec2::new(a.x, a.y)).collect();
        if !at.is_empty() {
            let middle = at.iter().fold(Vec2::ZERO, |sum, p| sum + *p) / at.len() as f32;
            self.pan += (self.canvas_center.to_vec2() - middle) * self.zoom;
        }
        self.status_msg = issue.message.clone();
    }

    pub(super) fn clean(&mut self) {
        self.push_undo();
        let bond = self.doc.style.bond_length_px();
        let selected = self.selected_atoms.clone();
        let missing = crate::stereo::clean(self.doc.page_mut(), bond, &selected);
        self.status_msg = if missing == 0 {
            "Cleaned structure geometry (F9)".into()
        } else {
            format!("Cleaned structure. {missing} stereo element(s) could not be drawn: check them")
        };
    }

    /// Put a picture of the selection, or of the page if nothing is selected, on the clipboard.
    pub(super) fn copy_as_image(&mut self, ctx: &Context) {
        let selection = self.selection();
        let page = if selection.is_empty() {
            self.doc.page().clone()
        } else {
            selection::extract(self.doc.page(), &selection)
        };
        let options = PngOptions { transparent: false, ..self.png_options };
        match render_image(&page, &self.doc.style, self.ball_and_stick_3d, options) {
            Ok(image) => {
                self.status_msg = format!(
                    "Copied image: {} x {} pixels at {} dpi",
                    image.size[0], image.size[1], options.dpi
                );
                ctx.copy_image(image);
            }
            Err(e) => self.status_msg = e,
        }
    }

    pub(super) fn arrange(&mut self, least: usize, change: impl FnOnce(&mut Page, &Selection)) {
        let selection = self.selection();
        if selection::item_count(self.doc.page(), &selection) < least {
            self.status_msg = format!("Select at least {least} molecules or objects");
            return;
        }
        self.push_undo();
        change(self.doc.page_mut(), &selection);
        self.status_msg = "Arranged selection".into();
    }

    /// Element and bond order keys act on what is under the pointer. Returns whether one did.
    fn edit_under_pointer(&mut self, element: Option<&str>, order: Option<BondOrder>) -> bool {
        if let (Some(id), Some(element)) = (self.hovered_atom, element) {
            if self.doc.page().find_atom(id).is_some_and(|a| a.element != element || a.custom_label.is_some()) {
                self.push_undo();
                if let Some(a) = self.doc.page_mut().find_atom_mut(id) {
                    a.custom_label = None;
                    a.set_element(element);
                }
                self.status_msg = format!("Changed atom to {element}");
            }
            return true;
        }
        if let (Some(id), Some(order)) = (self.hovered_bond, order) {
            if let Some((a, b)) = self.doc.page().find_bond(id).filter(|b| b.order != order).map(|b| (b.a, b.b)) {
                self.push_undo();
                let page = self.doc.page_mut();
                page.reset_hydrogens(&[a, b]);
                if let Some(bond) = page.find_bond_mut(id) {
                    bond.order = order;
                    if order != BondOrder::Single {
                        bond.stereo = BondStereo::None;
                    }
                }
                self.status_msg = format!("Bond order: {order:?}");
            }
            return true;
        }
        false
    }

    /// Keep the recovery copy of unsaved work up to date.
    pub(super) fn update_recovery(&mut self, ctx: &Context) {
        let Some(recovery) = &mut self.recovery else {
            return;
        };
        if let Err(e) = recovery.update(self.dirty, self.current_file_path.as_ref(), &self.doc) {
            self.status_msg = format!("Could not write the recovery copy: {e}");
        }
        if self.dirty {
            ctx.request_repaint_after(recovery.next_check() + std::time::Duration::from_millis(50));
        }
    }

    pub(super) fn recover(&mut self, copy: &Path, snapshot: Snapshot) {
        self.doc = snapshot.document;
        self.current_file_path = snapshot.path;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.select(Selection::default());
        self.dirty = true;
        // Drop the old copy only once this instance has its own
        let path = self.current_file_path.as_ref();
        if self.recovery.as_mut().is_some_and(|r| r.store(path, &self.doc).is_ok()) {
            recovery::discard(copy);
        }
        // One document per window: the others are offered next time
        self.leftover_copies.clear();
    }

    pub(super) fn draw_recovery_prompt(&mut self, ctx: &Context) {
        let Some(copy) = self.leftover_copies.first().cloned() else {
            return;
        };
        let snapshot = match recovery::load(&copy) {
            Ok(snapshot) => snapshot,
            Err(e) => {
                // Keep the file: it may be readable by hand or by a later version
                self.status_msg = format!("Could not read the recovery copy {}: {e}", copy.display());
                self.leftover_copies.remove(0);
                return;
            }
        };
        let name = snapshot
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or("Untitled document".into(), |n| n.to_string_lossy().into_owned());
        let atoms: usize = snapshot.document.pages.iter().map(|p| p.atoms.len()).sum();
        let description = format!("{name} ({} page(s), {atoms} atoms)", snapshot.document.pages.len());
        match recovery_dialog(ctx, &description, self.leftover_copies.len()) {
            Some(RecoveryChoice::Recover) => {
                self.recover(&copy, snapshot);
                self.status_msg = format!("Recovered {name}. Save it to keep it.");
            }
            Some(RecoveryChoice::Discard) => {
                recovery::discard(&copy);
                self.leftover_copies.remove(0);
            }
            Some(RecoveryChoice::Later) => self.leftover_copies.clear(),
            None => {}
        }
    }

    pub(super) fn active_template(&self) -> Option<&ChemTemplate> {
        self.templates.iter().find(|t| t.id == self.active_template_id)
    }

    pub(super) fn snap_point(&self, p: Pos2) -> Pos2 {
        if self.snap_grid {
            let g = DEFAULT_GRID_SPACING;
            Pos2::new((p.x / g).round() * g, (p.y / g).round() * g)
        } else {
            p
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        // Commands use the context, so its input cannot stay borrowed here
        let i = ctx.input(|i| i.clone());
        for event in &i.events {
            match event {
                egui::Event::Copy if i.modifiers.shift => self.copy_as_image(ctx),
                egui::Event::Copy => {
                    self.copy_selection(ctx);
                }
                egui::Event::Cut => self.cut_selection(ctx),
                egui::Event::Paste(text) => self.paste_text(text),
                _ => {}
            }
        }
        {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;

            if ctrl && i.key_pressed(Key::Z) {
                self.undo();
            } else if ctrl && !shift && i.key_pressed(Key::Y) {
                self.redo();
            } else if ctrl && shift && i.key_pressed(Key::S) {
                self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
            } else if ctrl && i.key_pressed(Key::S) {
                self.quick_save(ctx);
            } else if ctrl && i.key_pressed(Key::O) {
                self.request_action(PendingAction::OpenDialog, ctx);
            } else if ctrl && i.key_pressed(Key::A) {
                self.select_all();
            } else if ctrl && i.key_pressed(Key::D) {
                self.duplicate_selection();
            } else if ctrl && i.key_pressed(Key::N) {
                self.request_action(PendingAction::NewDocument, ctx);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                self.delete_selection();
            } else if i.key_pressed(Key::F5) {
                self.template_window_open = !self.template_window_open;
            } else if i.key_pressed(Key::F7) {
                self.periodic_table_open = !self.periodic_table_open;
            } else if i.key_pressed(Key::F9) {
                self.clean();
            } else if ctrl && shift && i.key_pressed(Key::Num3) {
                self.push_undo();
                let bl = self.doc.style.bond_length_px();
                let sel = self.selected_atoms.clone();
                optimize_3d(self.doc.page_mut(), bl, &sel);
                self.struct_tool = StructureTool::Rotate3D;
                self.status_msg = "3D Optimization complete — drag canvas to rotate in 3D!".into();
            } else if ctrl && shift && i.key_pressed(Key::T) {
                self.push_undo();
                let sel = self.selected_atoms.clone();
                if let Some(msg) = toggle_tautomer(self.doc.page_mut(), &sel) {
                    self.status_msg = msg;
                } else {
                    self.status_msg = "No keto-enol or amide-imidic tautomeric form found.".into();
                }
            } else if ctrl && shift && i.key_pressed(Key::W) {
                self.show_grid = !self.show_grid;
            } else if ctrl && i.key_pressed(Key::Q) {
                self.snap_grid = !self.snap_grid;
            } else if ctrl && shift && i.key_pressed(Key::Y) {
                self.push_undo();
                let bl = self.doc.style.bond_length_px();
                let sel = self.selected_atoms.clone();
                let n = add_explicit_hydrogens(self.doc.page_mut(), bl, &sel);
                self.status_msg = format!("Added {} explicit hydrogens", n);
            } else if ctrl && shift && i.key_pressed(Key::R) {
                self.push_undo();
                let sel = self.selected_atoms.clone();
                let n = remove_explicit_hydrogens(self.doc.page_mut(), &sel);
                self.status_msg = format!("Removed {} explicit hydrogens", n);
            } else if i.key_pressed(Key::Escape) {
                self.selected_atoms.clear();
                self.selected_bonds.clear();
                self.selected_objects.clear();
                self.continuous_anchor = None;
                self.drag = DragState::None;
            } else if !ctrl && !shift {
                // Quick element hotkeys when in Structure mode
                if self.mode == AppMode::Structure {
                    let quick_key = if i.key_pressed(Key::C) {
                        Some("C")
                    } else if i.key_pressed(Key::N) {
                        Some("N")
                    } else if i.key_pressed(Key::O) {
                        Some("O")
                    } else if i.key_pressed(Key::H) {
                        Some("H")
                    } else if i.key_pressed(Key::S) {
                        Some("S")
                    } else if i.key_pressed(Key::P) {
                        Some("P")
                    } else if i.key_pressed(Key::F) {
                        Some("F")
                    } else if i.key_pressed(Key::B) {
                        Some("B")
                    } else if i.key_pressed(Key::I) {
                        Some("I")
                    } else {
                        None
                    };
                    let order = if i.key_pressed(Key::Num1) {
                        Some(BondOrder::Single)
                    } else if i.key_pressed(Key::Num2) {
                        Some(BondOrder::Double)
                    } else if i.key_pressed(Key::Num3) {
                        Some(BondOrder::Triple)
                    } else {
                        None
                    };
                    if self.edit_under_pointer(quick_key, order) {
                        return;
                    }
                    if let Some(el) = quick_key {
                        self.active_element = el.into();
                        if matches!(
                            self.struct_tool,
                            StructureTool::SelectMove | StructureTool::PlaceTemplate
                        ) {
                            self.struct_tool = StructureTool::DrawNormal;
                        }
                        self.status_msg = format!("Active element: {}", el);
                    }
                }
            }
        }
    }
}
