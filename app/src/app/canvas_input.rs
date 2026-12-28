//! Mouse interaction with the canvas.

use super::*;

impl MolSketchApp {
    pub(super) fn draw_canvas_and_interact(&mut self, ctx: &Context) {
        let canvas_colors = self.ui_theme.canvas_colors();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(canvas_colors.desk_bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                if !self.initialized_view && rect.width() > 50.0 && rect.height() > 50.0 {
                    // Center the active canvas sheet inside the central viewport
                    let (cw, ch) = self.doc.canvas_size.world_size();
                    self.pan = Vec2::new(
                        (rect.width() - cw * self.zoom) * 0.5,
                        (rect.height() - ch * self.zoom) * 0.5,
                    );
                    self.initialized_view = true;
                }

                let response = ui.allocate_rect(rect, Sense::click_and_drag());
                let vt = ViewTransform {
                    origin: rect.min,
                    pan: self.pan,
                    zoom: self.zoom,
                };

                // Mouse wheel zoom centered on cursor
                if response.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 0.1 {
                        let old_zoom = self.zoom;
                        let factor = if scroll > 0.0 { 1.1 } else { 1.0 / 1.1 };
                        // Zoom bounds 10%..1400%
                        self.zoom = (self.zoom * factor).clamp(0.10, 14.0);
                        if let Some(mp) = response.hover_pos() {
                            let before = Pos2::new(
                                (mp.x - rect.min.x - self.pan.x) / old_zoom,
                                (mp.y - rect.min.y - self.pan.y) / old_zoom,
                            );
                            self.pan.x = mp.x - rect.min.x - before.x * self.zoom;
                            self.pan.y = mp.y - rect.min.y - before.y * self.zoom;
                        }
                    }
                }

                let pointer_screen = response.hover_pos().or_else(|| response.interact_pointer_pos());
                let pointer_world = pointer_screen.map(|p| vt.screen_to_world(p));

                let hit_rad = (13.0 / self.zoom).clamp(8.0, 20.0);
                let hovered_atom = pointer_world.and_then(|w| self.doc.page().hit_atom(w.x, w.y, hit_rad));
                let hovered_bond = if hovered_atom.is_none() {
                    pointer_world.and_then(|w| self.doc.page().hit_bond(w.x, w.y, (8.0 / self.zoom).clamp(5.0, 14.0)))
                } else {
                    None
                };

                self.hovered_atom = hovered_atom.filter(|_| response.hovered());
                self.hovered_bond = hovered_bond.filter(|_| response.hovered());
                self.pointer_world = pointer_world.filter(|_| response.hovered());
                self.canvas_center = vt.screen_to_world(rect.center());

                // Middle mouse or Space+drag pans canvas
                let middle_down = ui.input(|i| i.pointer.button_down(egui::PointerButton::Middle));
                if middle_down && response.dragged() {
                    self.pan += response.drag_delta();
                } else {
                    self.process_canvas_input(ui, &response, &vt, hovered_atom, hovered_bond);
                }

                // Double-click atom opens Atom Properties editor
                if response.double_clicked() {
                    if let Some(aid) = hovered_atom {
                        self.open_atom_editor(aid);
                    }
                }

                // Build interactive preview overlays
                let mut preview_line = None;
                let mut preview_chain: Vec<(f32, f32)> = Vec::new();
                let mut select_rect = None;
                let mut lasso_points: Vec<Pos2> = Vec::new();
                let mut preview_draw_owned: Option<DrawObject> = None;

                match &self.drag {
                    DragState::DrawingBond {
                        start_pos, cur_pos, ..
                    } => {
                        let (ord, st) = self.current_draw_bond_spec();
                        preview_line = Some((*start_pos, *cur_pos, ord, st));
                    }
                    DragState::DrawingChain { points, .. } => {
                        preview_chain = points.clone();
                    }
                    DragState::BoxSelect {
                        start_screen,
                        cur_screen,
                    } => {
                        select_rect = Some(Rect::from_two_pos(*start_screen, *cur_screen));
                    }
                    DragState::LassoSelect { points } => {
                        lasso_points = points.clone();
                    }
                    DragState::DrawingArrow {
                        start_world,
                        cur_world,
                    } => {
                        preview_draw_owned = Some(DrawObject {
                            id: 0,
                            kind: DrawKind::Arrow,
                            x1: start_world.x,
                            y1: start_world.y,
                            x2: cur_world.x,
                            y2: cur_world.y,
                            stroke: [36, 98, 178, 200],
                            fill: None,
                            stroke_width: 2.0,
                            text: String::new(),
                            font_size: 14.0,
                        });
                    }
                    DragState::DrawingBracket {
                        start_world,
                        cur_world,
                    } => {
                        preview_draw_owned = Some(DrawObject {
                            id: 0,
                            kind: DrawKind::BracketBox,
                            x1: start_world.x,
                            y1: start_world.y,
                            x2: cur_world.x,
                            y2: cur_world.y,
                            stroke: [36, 98, 178, 200],
                            fill: None,
                            stroke_width: 2.0,
                            text: String::new(),
                            font_size: 14.0,
                        });
                    }
                    DragState::DrawingVectorObj { obj } => {
                        preview_draw_owned = Some(obj.clone());
                    }
                    _ => {}
                }

                let preview_template = if self.mode == AppMode::Structure
                    && self.struct_tool == StructureTool::PlaceTemplate
                    && hovered_atom.is_none()
                    && hovered_bond.is_none()
                {
                    pointer_world.and_then(|w| self.active_template().map(|t| (t, self.snap_point(w))))
                } else {
                    None
                };

                let painter = ui.painter_at(rect);
                let overlay = RenderOverlay {
                    selected_atoms: &self.selected_atoms,
                    selected_bonds: &self.selected_bonds,
                    selected_objects: &self.selected_objects,
                    hovered_atom,
                    hovered_bond,
                    preview_line,
                    preview_chain: &preview_chain,
                    preview_template,
                    select_rect,
                    lasso_points: &lasso_points,
                    preview_draw: preview_draw_owned.as_ref(),
                    show_grid: self.show_grid,
                    ball_and_stick_3d: self.ball_and_stick_3d,
                    canvas_size: self.doc.canvas_size,
                };
                render_canvas(
                    &painter,
                    rect,
                    &vt,
                    self.doc.page(),
                    &self.doc.style,
                    &overlay,
                    &canvas_colors,
                );
            });
    }

    pub(super) fn current_draw_bond_spec(&self) -> (BondOrder, BondStereo) {
        match self.struct_tool {
            StructureTool::UpStereo => (BondOrder::Single, BondStereo::UpWedge),
            StructureTool::DownStereo => (BondOrder::Single, BondStereo::DownHash),
            StructureTool::UndefinedStereo => (BondOrder::Single, BondStereo::UndefinedWavy),
            StructureTool::AromaticBond => (BondOrder::Aromatic, BondStereo::None),
            StructureTool::CoordBond => (BondOrder::Coordinating, BondStereo::None),
            _ => (self.active_bond_order, BondStereo::None),
        }
    }

    pub(super) fn snap_bond_endpoint(&self, origin: Pos2, raw: Pos2) -> Pos2 {
        let bl = self.doc.style.bond_length_px();
        let dx = raw.x - origin.x;
        let dy = raw.y - origin.y;
        let dist = dx.hypot(dy);
        if dist < 4.0 {
            return raw;
        }
        let mut ang = dy.atan2(dx);
        if self.doc.style.fixed_bond_angle {
            let step = BOND_ANGLE_SNAP_DEG.to_radians();
            ang = (ang / step).round() * step;
        }
        let len = if self.doc.style.fixed_bond_length { bl } else { dist };
        Pos2::new(origin.x + ang.cos() * len, origin.y + ang.sin() * len)
    }

    pub(super) fn process_canvas_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        vt: &ViewTransform,
        hovered_atom: Option<u64>,
        hovered_bond: Option<u64>,
    ) {
        let primary_pressed = response.drag_started_by(egui::PointerButton::Primary);
        let primary_dragged = response.dragged_by(egui::PointerButton::Primary);
        let primary_stopped = response.drag_stopped_by(egui::PointerButton::Primary);
        let clicked = response.clicked_by(egui::PointerButton::Primary);
        let right_clicked = response.clicked_by(egui::PointerButton::Secondary);

        // Right-click quick delete under cursor
        if right_clicked {
            if let Some(aid) = hovered_atom {
                self.push_undo();
                self.doc.page_mut().remove_atoms(&[aid]);
                self.selected_atoms.remove(&aid);
                self.status_msg = "Removed atom".into();
                return;
            } else if let Some(bid) = hovered_bond {
                self.push_undo();
                self.doc.page_mut().remove_bonds(&[bid]);
                self.selected_bonds.remove(&bid);
                self.status_msg = "Removed bond".into();
                return;
            } else if let Some(id) = self.object_at(vt, response.interact_pointer_pos()) {
                self.push_undo();
                let objects = HashSet::from([id]);
                selection::remove(self.doc.page_mut(), &Selection { objects, ..Default::default() });
                self.selected_objects.remove(&id);
                self.status_msg = "Removed object".into();
                return;
            }
        }

        let Some(screen_pos) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
            return;
        };
        let world_pos = vt.screen_to_world(screen_pos);

        if self.mode == AppMode::Draw {
            if self.draw_tool == DrawTool::Select {
                self.process_select_input(ui, response, vt, screen_pos, hovered_atom, hovered_bond);
                return;
            }
            self.process_draw_mode_input(primary_pressed, primary_dragged, primary_stopped, clicked, world_pos);
            return;
        }

        // --- STRUCTURE MODE INTERACTION ---
        match self.struct_tool {
            StructureTool::DrawNormal
            | StructureTool::UpStereo
            | StructureTool::DownStereo
            | StructureTool::UndefinedStereo
            | StructureTool::AromaticBond
            | StructureTool::CoordBond => {
                if clicked {
                    let (order, stereo) = self.current_draw_bond_spec();
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        let cur_el = self.doc.page().find_atom(aid).map(|a| a.element.clone()).unwrap_or_default();
                        if cur_el != self.active_element && self.struct_tool == StructureTool::DrawNormal {
                            // Change existing atom element when clicking with a different element!
                            if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                                a.set_element(&self.active_element);
                                a.custom_label = None;
                            }
                            self.status_msg = format!("Changed atom to {}", self.active_element);
                        } else {
                            // Sprout a new bond at optimal 120° angle!
                            let ang = best_sprout_angle(self.doc.page(), aid);
                            let bl = self.doc.style.bond_length_px();
                            let (ax, ay) = self.doc.page().find_atom(aid).map(|a| (a.x, a.y)).unwrap();
                            let nx = ax + ang.cos() * bl;
                            let ny = ay + ang.sin() * bl;
                            let target = self
                                .doc
                                .page()
                                .hit_atom(nx, ny, 14.0)
                                .unwrap_or_else(|| self.doc.page_mut().add_atom(self.active_element.clone(), nx, ny));
                            if let Some(bid) = self.doc.page_mut().add_bond(aid, target, order) {
                                if let Some(bd) = self.doc.page_mut().find_bond_mut(bid) {
                                    bd.stereo = stereo;
                                }
                            }
                            self.status_msg = "Added bond".into();
                        }
                    } else if let Some(bid) = hovered_bond {
                        self.push_undo();
                        if let Some(bd) = self.doc.page_mut().find_bond_mut(bid) {
                            match self.struct_tool {
                                StructureTool::DrawNormal => {
                                    bd.stereo = BondStereo::None;
                                    bd.order = bd.order.next_cycle();
                                }
                                StructureTool::UpStereo => {
                                    bd.order = BondOrder::Single;
                                    if bd.stereo == BondStereo::UpWedge {
                                        std::mem::swap(&mut bd.a, &mut bd.b);
                                    } else {
                                        bd.stereo = BondStereo::UpWedge;
                                    }
                                }
                                StructureTool::DownStereo => {
                                    bd.order = BondOrder::Single;
                                    if bd.stereo == BondStereo::DownHash {
                                        std::mem::swap(&mut bd.a, &mut bd.b);
                                    } else {
                                        bd.stereo = BondStereo::DownHash;
                                    }
                                }
                                StructureTool::UndefinedStereo => {
                                    // On a double bond it means E or Z unknown
                                    if bd.order != BondOrder::Double {
                                        bd.order = BondOrder::Single;
                                    }
                                    bd.stereo = BondStereo::UndefinedWavy;
                                }
                                StructureTool::AromaticBond => {
                                    bd.stereo = BondStereo::None;
                                    bd.order = BondOrder::Aromatic;
                                }
                                StructureTool::CoordBond => {
                                    bd.stereo = BondStereo::None;
                                    bd.order = BondOrder::Coordinating;
                                }
                                _ => {}
                            }
                            let ends = [bd.a, bd.b];
                            self.doc.page_mut().reset_hydrogens(&ends);
                        }
                        self.status_msg = "Updated bond order/stereochemistry".into();
                    } else {
                        // Click empty canvas -> place single atom (or ethane bond? Single atom of active element!)
                        self.push_undo();
                        let sp = self.snap_point(world_pos);
                        self.doc.page_mut().add_atom(self.active_element.clone(), sp.x, sp.y);
                        self.status_msg = format!("Placed {} atom", self.active_element);
                    }
                } else if primary_pressed {
                    self.push_undo();
                    let (start_atom, start_pos, created_start) = if let Some(aid) = hovered_atom {
                        let a = self.doc.page().find_atom(aid).unwrap();
                        (aid, Pos2::new(a.x, a.y), false)
                    } else {
                        let sp = self.snap_point(world_pos);
                        let id = self.doc.page_mut().add_atom(self.active_element.clone(), sp.x, sp.y);
                        (id, sp, true)
                    };
                    self.drag = DragState::DrawingBond {
                        start_atom,
                        start_pos,
                        cur_pos: start_pos,
                        created_start,
                    };
                } else if primary_dragged {
                    let snapped_target = if let Some(hid) = hovered_atom {
                        self.doc.page().find_atom(hid).map(|a| Pos2::new(a.x, a.y))
                    } else {
                        None
                    };
                    if let DragState::DrawingBond {
                        start_pos, cur_pos, ..
                    } = &mut self.drag
                    {
                        *cur_pos = snapped_target.unwrap_or_else(|| {
                            let s = *start_pos;
                            let bl = self.doc.style.bond_length_px();
                            let dx = world_pos.x - s.x;
                            let dy = world_pos.y - s.y;
                            let dist = dx.hypot(dy);
                            if dist < 4.0 {
                                world_pos
                            } else {
                                let mut ang = dy.atan2(dx);
                                if self.doc.style.fixed_bond_angle {
                                    let step = BOND_ANGLE_SNAP_DEG.to_radians();
                                    ang = (ang / step).round() * step;
                                }
                                let len = if self.doc.style.fixed_bond_length { bl } else { dist };
                                Pos2::new(s.x + ang.cos() * len, s.y + ang.sin() * len)
                            }
                        });
                    }
                } else if primary_stopped {
                    if let DragState::DrawingBond {
                        start_atom,
                        start_pos,
                        cur_pos,
                        created_start,
                    } = std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if (cur_pos - start_pos).length() > 10.0 {
                            let (order, stereo) = self.current_draw_bond_spec();
                            let end_atom = self
                                .doc
                                .page()
                                .hit_atom(cur_pos.x, cur_pos.y, 14.0)
                                .filter(|&id| id != start_atom)
                                .unwrap_or_else(|| {
                                    self.doc
                                        .page_mut()
                                        .add_atom(self.active_element.clone(), cur_pos.x, cur_pos.y)
                                });
                            if let Some(bid) = self.doc.page_mut().add_bond(start_atom, end_atom, order) {
                                if let Some(bd) = self.doc.page_mut().find_bond_mut(bid) {
                                    bd.stereo = stereo;
                                }
                            }
                            self.status_msg = "Drew bond".into();
                        } else if created_start {
                            // tiny drag on empty space just keeps the atom
                        }
                    }
                }
            }

            StructureTool::DrawContinuous => {
                if clicked {
                    self.push_undo();
                    let target = if let Some(aid) = hovered_atom {
                        aid
                    } else {
                        let pos = if let Some(anchor) = self.continuous_anchor {
                            if let Some(aa) = self.doc.page().find_atom(anchor) {
                                self.snap_bond_endpoint(Pos2::new(aa.x, aa.y), world_pos)
                            } else {
                                self.snap_point(world_pos)
                            }
                        } else {
                            self.snap_point(world_pos)
                        };
                        self.doc.page_mut().add_atom(self.active_element.clone(), pos.x, pos.y)
                    };
                    if let Some(anchor) = self.continuous_anchor {
                        if anchor != target {
                            self.doc.page_mut().add_bond(anchor, target, self.active_bond_order);
                        }
                    }
                    self.continuous_anchor = Some(target);
                    self.status_msg = "Continuous drawing — click next point (Esc to stop chain)".into();
                }
            }

            StructureTool::DrawChains => {
                if primary_pressed {
                    let (start_atom, sx, sy) = if let Some(aid) = hovered_atom {
                        let a = self.doc.page().find_atom(aid).unwrap();
                        (Some(aid), a.x, a.y)
                    } else {
                        let sp = self.snap_point(world_pos);
                        (None, sp.x, sp.y)
                    };
                    self.drag = DragState::DrawingChain {
                        start_atom,
                        points: vec![(sx, sy)],
                    };
                } else if primary_dragged {
                    let bl = self.doc.style.bond_length_px();
                    if let DragState::DrawingChain { points, .. } = &mut self.drag {
                        let (x0, y0) = points[0];
                        let dx = world_pos.x - x0;
                        let dy = world_pos.y - y0;
                        let dist = dx.hypot(dy);
                        let base_ang = dy.atan2(dx);
                        let step_x = bl * (30.0_f32.to_radians()).cos();
                        let count = ((dist / step_x).round() as usize).clamp(1, 30);
                        let mut pts = vec![(x0, y0)];
                        let mut cx = x0;
                        let mut cy = y0;
                        for k in 0..count {
                            let zig = if k % 2 == 0 {
                                base_ang - 30.0_f32.to_radians()
                            } else {
                                base_ang + 30.0_f32.to_radians()
                            };
                            cx += zig.cos() * bl;
                            cy += zig.sin() * bl;
                            pts.push((cx, cy));
                        }
                        *points = pts;
                    }
                } else if primary_stopped {
                    if let DragState::DrawingChain { start_atom, points } =
                        std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if points.len() >= 2 {
                            self.push_undo();
                            let mut prev = start_atom.unwrap_or_else(|| {
                                self.doc.page_mut().add_atom(self.active_element.clone(), points[0].0, points[0].1)
                            });
                            for &(x, y) in &points[1..] {
                                let next = self.doc.page_mut().add_atom(self.active_element.clone(), x, y);
                                self.doc.page_mut().add_bond(prev, next, BondOrder::Single);
                                prev = next;
                            }
                            self.status_msg = format!("Drew C{} chain", points.len());
                        }
                    }
                }
            }

            StructureTool::PlaceTemplate => {
                if clicked {
                    if let Some(tpl) = self.active_template().cloned() {
                        self.push_undo();
                        let bl = self.doc.style.bond_length_px();
                        let added = if let Some(bid) = hovered_bond {
                            if tpl.ring_fusible {
                                fuse_template_on_bond(self.doc.page_mut(), &tpl, bid, world_pos.x, world_pos.y)
                            } else {
                                place_template_free(self.doc.page_mut(), &tpl, world_pos.x, world_pos.y, bl)
                            }
                        } else if let Some(aid) = hovered_atom {
                            attach_template_to_atom(self.doc.page_mut(), &tpl, aid, bl)
                        } else {
                            let sp = self.snap_point(world_pos);
                            place_template_free(self.doc.page_mut(), &tpl, sp.x, sp.y, bl)
                        };
                        self.status_msg = format!("Placed {} ({} atoms)", tpl.name, added.len());
                    }
                }
            }

            StructureTool::SelectMove => {
                self.process_select_input(ui, response, vt, screen_pos, hovered_atom, hovered_bond);
            }

            StructureTool::SelectRotateResize => {
                if primary_pressed {
                    self.push_undo();
                    let scope: Vec<&crate::model::Atom> = self
                        .doc
                        .page()
                        .atoms
                        .iter()
                        .filter(|a| self.selected_atoms.is_empty() || self.selected_atoms.contains(&a.id))
                        .collect();
                    if !scope.is_empty() {
                        let cx = scope.iter().map(|a| a.x).sum::<f32>() / scope.len() as f32;
                        let cy = scope.iter().map(|a| a.y).sum::<f32>() / scope.len() as f32;
                        let ang = (world_pos.y - cy).atan2(world_pos.x - cx);
                        self.drag = DragState::Rotating2D {
                            center: Pos2::new(cx, cy),
                            last_angle: ang,
                        };
                    }
                } else if primary_dragged {
                    if let DragState::Rotating2D { center, last_angle } = &mut self.drag {
                        let ang = (world_pos.y - center.y).atan2(world_pos.x - center.x);
                        let delta = ang - *last_angle;
                        *last_angle = ang;
                        let sel = self.selected_atoms.clone();
                        rotate_2d(self.doc.page_mut(), &sel, delta);
                    }
                } else if primary_stopped {
                    self.drag = DragState::None;
                }
            }

            StructureTool::Rotate3D => {
                if primary_pressed {
                    self.push_undo();
                    self.drag = DragState::Rotating3D {
                        last_screen: screen_pos,
                    };
                } else if primary_dragged {
                    if let DragState::Rotating3D { last_screen } = &mut self.drag {
                        let d = screen_pos - *last_screen;
                        *last_screen = screen_pos;
                        let sel = self.selected_atoms.clone();
                        rotate_3d(self.doc.page_mut(), &sel, d.x * 0.012, -d.y * 0.012);
                    }
                } else if primary_stopped {
                    self.drag = DragState::None;
                }
            }

            StructureTool::Lasso => {
                if primary_pressed {
                    self.drag = DragState::LassoSelect {
                        points: vec![screen_pos],
                    };
                } else if primary_dragged {
                    if let DragState::LassoSelect { points } = &mut self.drag {
                        if points.last().is_none_or(|p| p.distance(screen_pos) > 4.0) {
                            points.push(screen_pos);
                        }
                    }
                } else if primary_stopped {
                    if let DragState::LassoSelect { points } =
                        std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if points.len() >= 3 {
                            self.select(Selection::default());
                            self.select_where(|p| point_in_polygon(vt.world_to_screen(p.x, p.y), &points));
                        }
                    }
                }
            }

            StructureTool::ChargePlus => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                            a.set_charge((a.charge + 1).clamp(CHARGE_MIN, CHARGE_MAX));
                            self.status_msg = format!("Atom charge: {:+}", a.charge);
                        }
                    }
                }
            }

            StructureTool::ChargeMinus => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                            a.set_charge((a.charge - 1).clamp(CHARGE_MIN, CHARGE_MAX));
                            self.status_msg = format!("Atom charge: {:+}", a.charge);
                        }
                    }
                }
            }

            StructureTool::Radical => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                            a.set_radical(match a.radical {
                                RadicalKind::None => RadicalKind::Monoradical,
                                RadicalKind::Monoradical => RadicalKind::SingletBiradical,
                                RadicalKind::SingletBiradical => RadicalKind::TripletBiradical,
                                RadicalKind::TripletBiradical => RadicalKind::RadicalCation,
                                RadicalKind::RadicalCation => RadicalKind::RadicalAnion,
                                RadicalKind::RadicalAnion => RadicalKind::None,
                            });
                            self.status_msg = format!("Radical: {}", a.radical.label());
                        }
                    }
                }
            }

            StructureTool::EditAtomLabel => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.open_atom_editor(aid);
                    }
                }
            }

            StructureTool::Eraser => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        self.doc.page_mut().remove_atoms(&[aid]);
                        self.selected_atoms.remove(&aid);
                        self.status_msg = "Deleted atom".into();
                    } else if let Some(bid) = hovered_bond {
                        self.push_undo();
                        self.doc.page_mut().remove_bonds(&[bid]);
                        self.selected_bonds.remove(&bid);
                        self.status_msg = "Deleted bond".into();
                    } else {
                        // Also allow erasing reaction pluses / arrows / brackets near cursor
                        let mut removed = false;
                        self.push_undo();
                        let p = self.doc.page_mut();
                        let before_p = p.pluses.len();
                        p.pluses.retain(|pl| (pl.x - world_pos.x).hypot(pl.y - world_pos.y) > 16.0);
                        if p.pluses.len() < before_p {
                            removed = true;
                        }
                        let before_a = p.arrows.len();
                        p.arrows.retain(|ar| {
                            crate::model::point_to_segment_dist(
                                world_pos.x,
                                world_pos.y,
                                ar.x1,
                                ar.y1,
                                ar.x2,
                                ar.y2,
                            ) > 12.0
                        });
                        if p.arrows.len() < before_a {
                            removed = true;
                        }
                        if !removed {
                            self.undo_stack.pop();
                        }
                    }
                }
            }

            StructureTool::ReactionPlus => {
                if clicked {
                    self.push_undo();
                    let sp = self.snap_point(world_pos);
                    let id = self.doc.page_mut().alloc_id();
                    self.doc.page_mut().pluses.push(ReactionPlus {
                        id,
                        x: sp.x,
                        y: sp.y,
                    });
                    self.status_msg = "Placed Reaction Plus (+)".into();
                }
            }

            StructureTool::ReactionArrow => {
                if primary_pressed {
                    self.drag = DragState::DrawingArrow {
                        start_world: self.snap_point(world_pos),
                        cur_world: world_pos,
                    };
                } else if primary_dragged {
                    if let DragState::DrawingArrow { cur_world, .. } = &mut self.drag {
                        *cur_world = world_pos;
                    }
                } else if primary_stopped {
                    if let DragState::DrawingArrow {
                        start_world,
                        cur_world,
                    } = std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if (cur_world - start_world).length() > 14.0 {
                            self.push_undo();
                            let id = self.doc.page_mut().alloc_id();
                            self.doc.page_mut().arrows.push(ReactionArrow {
                                id,
                                x1: start_world.x,
                                y1: start_world.y,
                                x2: cur_world.x,
                                y2: cur_world.y,
                                kind: self.active_arrow_kind,
                                above_text: self.arrow_above_text.clone(),
                                below_text: self.arrow_below_text.clone(),
                            });
                            self.status_msg = "Added Reaction Arrow".into();
                        }
                    }
                }
            }

            StructureTool::PolymerBracket => {
                if primary_pressed {
                    self.drag = DragState::DrawingBracket {
                        start_world: world_pos,
                        cur_world: world_pos,
                    };
                } else if primary_dragged {
                    if let DragState::DrawingBracket { cur_world, .. } = &mut self.drag {
                        *cur_world = world_pos;
                    }
                } else if primary_stopped {
                    if let DragState::DrawingBracket {
                        start_world,
                        cur_world,
                    } = std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if (cur_world - start_world).length() > 14.0 {
                            self.push_undo();
                            let id = self.doc.page_mut().alloc_id();
                            self.doc.page_mut().brackets.push(PolymerBracket {
                                id,
                                x1: start_world.x,
                                y1: start_world.y,
                                x2: cur_world.x,
                                y2: cur_world.y,
                                subscript: "n".into(),
                            });
                            self.status_msg = "Added Polymer Brackets".into();
                        }
                    }
                }
            }

            StructureTool::AtomMap => {
                if clicked {
                    if let Some(aid) = hovered_atom {
                        self.push_undo();
                        let num = self.next_map_number;
                        if let Some(a) = self.doc.page_mut().find_atom_mut(aid) {
                            if a.map_number.is_some() {
                                a.map_number = None;
                            } else {
                                a.map_number = Some(num);
                                self.next_map_number += 1;
                            }
                        }
                    }
                }
            }

            StructureTool::SetBondHoriz => {
                if clicked {
                    if let Some(bid) = hovered_bond {
                        self.push_undo();
                        align_bond_axis(self.doc.page_mut(), bid, false);
                        self.status_msg = "Aligned bond horizontally".into();
                    }
                }
            }

            StructureTool::SetBondVert => {
                if clicked {
                    if let Some(bid) = hovered_bond {
                        self.push_undo();
                        align_bond_axis(self.doc.page_mut(), bid, true);
                        self.status_msg = "Aligned bond vertically".into();
                    }
                }
            }

            StructureTool::FlipOnBond => {
                if clicked {
                    if let Some(bid) = hovered_bond {
                        self.push_undo();
                        flip_on_bond(self.doc.page_mut(), bid);
                        self.status_msg = "Flipped structure on bond axis".into();
                    }
                }
            }
        }
    }

    fn object_at(&self, vt: &ViewTransform, screen: Option<Pos2>) -> Option<u64> {
        let tolerance = (7.0 / vt.zoom).clamp(4.0, 14.0);
        selection::hit_object(self.doc.page(), vt.screen_to_world(screen?), tolerance)
    }

    /// Select and move any content: atoms, bonds and objects.
    fn process_select_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        vt: &ViewTransform,
        screen_pos: Pos2,
        hovered_atom: Option<u64>,
        hovered_bond: Option<u64>,
    ) {
        let extend = ui.input(|i| i.modifiers.shift);
        let primary = egui::PointerButton::Primary;
        let world_pos = vt.screen_to_world(screen_pos);
        if response.clicked_by(primary) {
            let object = self.object_at(vt, Some(screen_pos));
            if !extend {
                self.select(Selection::default());
            }
            let (set, id) = match (hovered_atom, hovered_bond, object) {
                (Some(id), _, _) => (&mut self.selected_atoms, id),
                (_, Some(id), _) => (&mut self.selected_bonds, id),
                (_, _, Some(id)) => (&mut self.selected_objects, id),
                _ => return,
            };
            // Shift+click on something selected takes it out
            if !set.insert(id) {
                set.remove(&id);
            }
        } else if response.drag_started_by(primary) {
            // The drag starts where the button went down, not where the movement was noticed
            let press = ui.input(|i| i.pointer.press_origin()).unwrap_or(screen_pos);
            let start = vt.screen_to_world(press);
            let radius = (13.0 / vt.zoom).clamp(8.0, 20.0);
            let atom = self.doc.page().hit_atom(start.x, start.y, radius);
            let object = self.object_at(vt, Some(press));
            if let Some(id) = atom {
                if !self.selected_atoms.contains(&id) {
                    // Dragging an unselected atom takes its whole molecule
                    let molecule = connected_fragments(self.doc.page())
                        .into_iter()
                        .find(|f| f.contains(&id))
                        .unwrap_or_else(|| vec![id]);
                    self.select(Selection { atoms: molecule.into_iter().collect(), ..Default::default() });
                }
            } else if let Some(id) = object {
                if !self.selected_objects.contains(&id) {
                    self.select(Selection { objects: HashSet::from([id]), ..Default::default() });
                }
            } else {
                self.drag = DragState::BoxSelect { start_screen: press, cur_screen: screen_pos };
                return;
            }
            self.push_undo();
            self.drag = DragState::MovingSelection { last_world: start };
            self.move_selection_to(world_pos);
        } else if response.dragged_by(primary) {
            if let DragState::BoxSelect { cur_screen, .. } = &mut self.drag {
                *cur_screen = screen_pos;
            } else {
                self.move_selection_to(world_pos);
            }
        } else if response.drag_stopped_by(primary) {
            if let DragState::BoxSelect { start_screen, cur_screen } =
                std::mem::replace(&mut self.drag, DragState::None)
            {
                let area = Rect::from_two_pos(vt.screen_to_world(start_screen), vt.screen_to_world(cur_screen));
                if !extend {
                    self.select(Selection::default());
                }
                self.select_where(|p| area.contains(p));
            }
        }
    }

    fn move_selection_to(&mut self, world_pos: Pos2) {
        if let DragState::MovingSelection { last_world } = &mut self.drag {
            let by = world_pos - *last_world;
            *last_world = world_pos;
            selection::translate(self.doc.page_mut(), &self.selected_atoms, &self.selected_objects, by);
        }
    }

    /// Add to the selection every atom inside a region and every object whose corners all are.
    fn select_where(&mut self, inside: impl Fn(Pos2) -> bool) {
        let page = self.doc.page();
        let atoms = page.atoms.iter().filter(|a| inside(Pos2::new(a.x, a.y))).map(|a| a.id);
        self.selected_atoms.extend(atoms);
        let objects = selection::objects(page).into_iter().filter(|(_, r)| {
            [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].into_iter().all(&inside)
        });
        self.selected_objects.extend(objects.map(|(id, _)| id));
        self.status_msg = format!(
            "Selected {} atoms and {} objects",
            self.selected_atoms.len(),
            self.selected_objects.len()
        );
    }

    pub(super) fn process_draw_mode_input(
        &mut self,
        primary_pressed: bool,
        primary_dragged: bool,
        primary_stopped: bool,
        clicked: bool,
        world_pos: Pos2,
    ) {
        match self.draw_tool {
            // Handled before the drawing tools
            DrawTool::Select => {}
            DrawTool::Text => {
                if clicked {
                    self.push_undo();
                    let id = self.doc.page_mut().alloc_id();
                    let sp = self.snap_point(world_pos);
                    self.doc.page_mut().draw_objects.push(DrawObject {
                        id,
                        kind: DrawKind::Text,
                        x1: sp.x,
                        y1: sp.y,
                        x2: sp.x + 120.0,
                        y2: sp.y + 24.0,
                        stroke: self.draw_stroke_color,
                        fill: None,
                        stroke_width: self.draw_stroke_width,
                        text: self.draw_text_buf.clone(),
                        font_size: self.draw_font_size,
                    });
                    self.status_msg = "Placed text annotation".into();
                }
            }
            kind_tool => {
                let kind = match kind_tool {
                    DrawTool::Line => DrawKind::Line,
                    DrawTool::Arrow => DrawKind::Arrow,
                    DrawTool::Rectangle => DrawKind::Rectangle,
                    DrawTool::RoundedRect => DrawKind::RoundedRect,
                    DrawTool::Ellipse => DrawKind::Ellipse,
                    DrawTool::BracketBox => DrawKind::BracketBox,
                    _ => DrawKind::Line,
                };
                if primary_pressed {
                    let sp = self.snap_point(world_pos);
                    self.drag = DragState::DrawingVectorObj {
                        obj: DrawObject {
                            id: 0,
                            kind,
                            x1: sp.x,
                            y1: sp.y,
                            x2: sp.x,
                            y2: sp.y,
                            stroke: self.draw_stroke_color,
                            fill: if self.draw_use_fill { Some(self.draw_fill_color) } else { None },
                            stroke_width: self.draw_stroke_width,
                            text: String::new(),
                            font_size: self.draw_font_size,
                        },
                    };
                } else if primary_dragged {
                    if let DragState::DrawingVectorObj { obj } = &mut self.drag {
                        obj.x2 = world_pos.x;
                        obj.y2 = world_pos.y;
                    }
                } else if primary_stopped {
                    if let DragState::DrawingVectorObj { mut obj } =
                        std::mem::replace(&mut self.drag, DragState::None)
                    {
                        if (obj.x2 - obj.x1).hypot(obj.y2 - obj.y1) > 4.0 {
                            self.push_undo();
                            obj.id = self.doc.page_mut().alloc_id();
                            self.doc.page_mut().draw_objects.push(obj);
                            self.status_msg = "Added drawing shape".into();
                        }
                    }
                }
            }
        }
    }

    pub(super) fn open_atom_editor(&mut self, atom_id: u64) {
        if let Some(a) = self.doc.page().find_atom(atom_id) {
            self.editing_atom_id = Some(atom_id);
            self.atom_edit_label = a.custom_label.clone().unwrap_or_else(|| a.element.clone());
            self.atom_edit_isotope = a.isotope.map(|v| v.to_string()).unwrap_or_default();
            self.atom_edit_valence = a.explicit_valence.map(|v| v.to_string()).unwrap_or_default();
            self.atom_edit_number = a.atom_number.map(|v| v.to_string()).unwrap_or_default();
        }
    }
}
