use super::*;
use crate::model::{PageOrientation, PaperPreset};

fn make_test_app(ctx: &Context) -> MolSketchApp {
    let ui_theme = UiThemeConfig::default();
    let palette = ui_theme.resolve();
    palette.apply_modern_style(ctx);
    let doc = Document::new();
    let templates = build_template_library();
    let initial_style_name = doc.style.name.clone();
    let initial_style = doc.style.clone();
    MolSketchApp {
        doc,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        mode: AppMode::Structure,
        struct_tool: StructureTool::DrawNormal,
        draw_tool: DrawTool::Line,
        active_element: "C".into(),
        active_bond_order: BondOrder::Single,
        active_arrow_kind: ArrowKind::Forward,
        arrow_above_text: "cat.".into(),
        arrow_below_text: "Δ".into(),
        templates,
        active_template_id: "benzene".into(),
        template_window_open: false,
        template_category: TemplateCategory::Cycles,
        draw_stroke_color: [24, 24, 24, 255],
        draw_fill_color: [220, 238, 255, 160],
        draw_use_fill: false,
        draw_stroke_width: 2.0,
        draw_text_buf: "Reaction Scheme".into(),
        draw_font_size: 10.0 * PT_TO_PX,
        selected_atoms: HashSet::new(),
        selected_bonds: HashSet::new(),
        selected_objects: HashSet::new(),
        copied: None,
        paste_count: 0,
        hovered_atom: None,
        hovered_bond: None,
        pointer_world: None,
        canvas_center: Pos2::new(410.0, 280.0),
        derived: None,
        labelled_pages: Vec::new(),
        validation_open: false,
        iupac_dialog_open: false,
        iupac_outcome: None,
        recovery: None,
        leftover_copies: Vec::new(),
        continuous_anchor: None,
        next_map_number: 1,
        drag: DragState::None,
        pan: Vec2::new(24.0, 16.0),
        zoom: 1.0,
        show_grid: false,
        snap_grid: false,
        show_props_panel: true,
        ball_and_stick_3d: false,
        initialized_view: false,
        applied_theme: ui_theme.clone(),
        ui_theme,
        periodic_table_open: false,
        pt_hover_z: 6,
        smiles_dialog_open: false,
        smiles_input: String::new(),
        smiles_error: None,
        mol_dialog_open: false,
        mol_buffer: String::new(),
        mol_error: None,
        style_dialog_open: true,
        style_draft: initial_style.clone(),
        style_preset_selection: initial_style_name,
        style_preview_use_current_page: false,
        style_preview_true_scale: true,
        user_styles: Vec::new(),
        global_default_style: initial_style,
        global_default_canvas_size: CanvasSize::default(),
        rescale_on_style_apply: true,
        save_style_dialog_open: false,
        save_style_name_input: "My Journal Style".into(),
        canvas_size_dialog_open: false,
        canvas_size_draft: CanvasSize::default(),
        canvas_size_unit: DocumentUnit::Cm,
        prefs_dialog_open: false,
        theme_dialog_open: false,
        guidelines_dialog_open: false,
        help_dialog_open: false,
        about_open: false,
        editing_atom_id: None,
        atom_edit_label: String::new(),
        atom_edit_isotope: String::new(),
        atom_edit_valence: String::new(),
        atom_edit_number: String::new(),
        save_path_input: "project.chemol.json".into(),
        file_dialog_mode: None,
        file_dialog_format: SaveLoadFormat::MolSketchJson,
        file_open_target: OpenTargetMode::ReplaceDocument,
        file_browser_dir: PathBuf::from("."),
        file_dialog_error: None,
        png_options: PngOptions::default(),
        current_file_path: None,
        dirty: false,
        load_demo_on_startup: false,
        show_splash_on_startup: true,
        splash_until: None,
        confirm_on_close: true,
        recent_files: Vec::new(),
        pending_confirm: None,
        after_save_action: None,
        lossy_save: None,
        import_notice: None,
        allow_close: false,
        last_window_title: String::new(),
        status_msg: String::new(),
        screenshot_path: None,
        frame_count: 0,
        screenshot_requested: false,
        screenshot_saved: false,
    }
}

#[test]
fn startup_default_is_blank_and_demo_is_optional() {
    let prefs = DisplayPreferences::default();
    assert!(!prefs.load_demo_on_startup, "Demo molecule must be off by default");
    assert!(prefs.confirm_on_close, "Close confirmation should be on by default");
    let ctx = Context::default();
    let mut app = make_test_app(&ctx);
    assert!(app.doc.page().atoms.is_empty(), "Default startup page must be blank");
    app.load_sample_molecule("Caffeine");
    assert!(!app.doc.page().atoms.is_empty(), "Optional Caffeine sample should load on demand");
}

#[test]
fn save_and_load_formats_roundtrip() {
    let mut doc = Document::new();
    doc.pages[0] = build_caffeine_demo(410.0, 275.0);
    let style = doc.style.clone();

    // SDF round-trip
    let sdf = export_sdf(&doc).expect("SDF export");
    assert!(sdf.contains("$$$$"));
    let sdf_pages = import_sdf(&sdf, 410.0, 275.0, style.bond_length_px()).expect("SDF import");
    assert_eq!(sdf_pages.len(), 1);
    assert_eq!(sdf_pages[0].atoms.len(), doc.pages[0].atoms.len());

    // SMILES file round-trip
    let smi = export_smiles_file(&doc);
    assert!(!smi.trim().is_empty());
    let smi_pages = import_smiles_file(&smi, 410.0, 275.0, style.bond_length_px()).expect("SMI import").0;
    assert_eq!(smi_pages.len(), 1);
    assert!(!smi_pages[0].atoms.is_empty());

    // XYZ round-trip with automatic bond perception
    let xyz = export_xyz(&doc.pages[0], &style);
    let mut xyz_page = Page::new("XYZ");
    let xyz_ids = import_xyz(&mut xyz_page, &xyz, 410.0, 275.0, style.bond_length_px()).expect("XYZ import");
    assert_eq!(xyz_ids.len(), doc.pages[0].atoms.len());
    assert!(!xyz_page.bonds.is_empty());

    // PNG export produces valid PNG header
    let png_bytes = export_png(&doc.pages[0], &style, false, PngOptions::default()).expect("PNG export");
    assert!(png_bytes.len() > 100);
    assert_eq!(&png_bytes[0..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn close_confirmation_intercepts_close_request() {
    let ctx = Context::default();
    let mut app = make_test_app(&ctx);
    app.style_dialog_open = false;
    let mut raw_input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1240.0, 780.0))),
        ..Default::default()
    };
    raw_input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);

    let _ = ctx.run(raw_input, |ctx| {
        app.handle_close_request(ctx);
    });
    assert!(
        matches!(app.pending_confirm, Some(PendingAction::ExitApp)),
        "Closing the window should open the Exit confirmation modal"
    );
}

#[test]
fn document_style_settings_size_is_stable() {
    for &(vp_w, vp_h) in &[(1240.0_f32, 780.0_f32), (900.0_f32, 600.0_f32)] {
        for &ppp in &[1.0_f32, 1.25, 1.5, 2.0] {
            let ctx = Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut app = make_test_app(&ctx);
            let presets = app.all_available_presets();
            let mut raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(vp_w, vp_h))),
                ..Default::default()
            };

            let mut time = 0.0_f64;
            // Warm up initial window layout (first 3 frames)
            for _ in 0..3 {
                time += 1.0 / 60.0;
                raw_input.time = Some(time);
                let _ = ctx.run(raw_input.clone(), |ctx| {
                    app.draw_modals(ctx);
                });
            }

            let area_id = egui::Id::new("Document Style Settings");
            let baseline = ctx
                .memory(|m| m.area_rect(area_id))
                .expect("Document Style Settings window rect should exist");

            for (idx, preset) in presets.iter().enumerate() {
                app.style_preset_selection = preset.name.clone();
                app.style_draft = preset.clone();
                app.style_preview_use_current_page = idx % 2 == 1;
                app.style_preview_true_scale = idx % 3 != 0;
                app.style_draft.document_unit = DocumentUnit::ALL[idx % DocumentUnit::ALL.len()];

                for _ in 0..10 {
                    time += 1.0 / 60.0;
                    raw_input.time = Some(time);
                    let _ = ctx.run(raw_input.clone(), |ctx| {
                        app.draw_modals(ctx);
                    });
                    let rect = ctx
                        .memory(|m| m.area_rect(area_id))
                        .expect("window rect should persist");
                    assert!(
                        (rect.width() - baseline.width()).abs() < 0.01,
                        "Window width drifted at vp=({vp_w},{vp_h}), ppp={ppp}, preset='{}': baseline={} vs now={}",
                        preset.name,
                        baseline.width(),
                        rect.width()
                    );
                    assert!(
                        (rect.height() - baseline.height()).abs() < 0.01,
                        "Window height drifted at vp=({vp_w},{vp_h}), ppp={ppp}, preset='{}': baseline={} vs now={}",
                        preset.name,
                        baseline.height(),
                        rect.height()
                    );
                }
            }
        }
    }
}

fn press(ctx: &Context, app: &mut MolSketchApp, key: Key, modifiers: egui::Modifiers) {
    let raw_input = egui::RawInput {
        modifiers,
        events: vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }],
        ..Default::default()
    };
    let _ = ctx.run(raw_input, |ctx| app.handle_shortcuts(ctx));
}

fn app_with_ethane() -> MolSketchApp {
    let mut app = make_test_app(&Context::default());
    app.push_undo();
    let page = app.doc.page_mut();
    let a = page.add_atom("C", 0.0, 0.0);
    let b = page.add_atom("C", 46.0, 0.0);
    page.add_bond(a, b, BondOrder::Single);
    app
}

/// Empty scratch directory, unique per test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("chemol-test-{}-{}", std::process::id(), name));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn redo_and_add_hydrogens_have_separate_shortcuts() {
    let ctx = Context::default();
    let mut app = app_with_ethane();
    let ctrl_shift = egui::Modifiers { shift: true, ..egui::Modifiers::CTRL };
    press(&ctx, &mut app, Key::Y, ctrl_shift);
    assert_eq!(app.doc.page().atoms.len(), 8, "Ctrl+Shift+Y adds six hydrogens");
    press(&ctx, &mut app, Key::Z, egui::Modifiers::CTRL);
    assert_eq!(app.doc.page().atoms.len(), 2);
    press(&ctx, &mut app, Key::Y, egui::Modifiers::CTRL);
    assert_eq!(app.doc.page().atoms.len(), 8, "Ctrl+Y still redoes");
}

#[test]
fn undo_and_redo_after_saving_mark_the_document_unsaved() {
    let dir = scratch("undo");
    let mut app = app_with_ethane();
    let path = dir.join("a.chemol.json").to_string_lossy().into_owned();
    app.perform_save(&path, SaveLoadFormat::Auto).unwrap();
    assert!(!app.dirty);
    app.undo();
    assert!(app.dirty);
    app.perform_save(&path, SaveLoadFormat::Auto).unwrap();
    app.redo();
    assert!(app.dirty);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn saving_one_page_of_several_asks_first_and_stays_unsaved() {
    let ctx = Context::default();
    let dir = scratch("lossy");
    let path = dir.join("a.mol");
    let mut app = app_with_ethane();

    // A single plain structure fits in a MOL file
    assert!(!app.ask_before_lossy_save(&path.to_string_lossy(), SaveLoadFormat::Auto));
    app.perform_save(&path.to_string_lossy(), SaveLoadFormat::Auto).unwrap();
    assert!(!app.dirty);
    let before = std::fs::read(&path).unwrap();

    // Exiting with a second page must not write or close without an answer
    app.push_undo();
    app.doc.pages.push(Page::new("Page 2"));
    app.after_save_action = Some(PendingAction::ExitApp);
    assert!(!app.quick_save(&ctx));
    assert!(app.lossy_save.is_some());
    assert_eq!(std::fs::read(&path).unwrap(), before);

    app.finish_lossy_save(LossChoice::ExportAnyway);
    assert!(app.dirty, "a partial export is not a save");
    assert!(!app.allow_close);
    assert!(matches!(app.pending_confirm, Some(PendingAction::ExitApp)));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn projects_saved_before_declared_hydrogens_still_open() {
    let app = app_with_ethane();
    let mut json = serde_json::to_value(&app.doc).unwrap();
    for atom in json["pages"][0]["atoms"].as_array_mut().unwrap() {
        atom.as_object_mut().unwrap().remove("explicit_h").expect("field is written");
    }
    let doc: Document = serde_json::from_value(json).unwrap();
    assert_eq!(doc.page().atoms.len(), 2);
}

/// Send events to the shortcut handler and return the text it put on the clipboard.
fn send(ctx: &Context, app: &mut MolSketchApp, events: Vec<egui::Event>) -> Option<String> {
    let input = egui::RawInput { events, ..Default::default() };
    let output = ctx.run(input, |ctx| app.handle_shortcuts(ctx));
    output.platform_output.commands.into_iter().find_map(|c| match c {
        egui::OutputCommand::CopyText(text) => Some(text),
        _ => None,
    })
}

#[test]
fn copy_cut_paste_and_duplicate() {
    let ctx = Context::default();
    let mut app = app_with_ethane();
    let id = app.doc.page_mut().alloc_id();
    app.doc.page_mut().pluses.push(ReactionPlus { id, x: 100.0, y: 0.0 });
    app.select_all();
    let text = send(&ctx, &mut app, vec![egui::Event::Copy]).unwrap();
    assert_eq!(text, "CC");
    send(&ctx, &mut app, vec![egui::Event::Paste(text.clone())]);
    let counts = |app: &MolSketchApp| (app.doc.page().atoms.len(), app.doc.page().pluses.len());
    assert_eq!(counts(&app), (4, 2));
    // The pasted copy is what stays selected
    assert_eq!((app.selected_atoms.len(), app.selected_objects.len()), (2, 1));
    press(&ctx, &mut app, Key::D, egui::Modifiers::CTRL);
    assert_eq!(counts(&app), (6, 3));
    send(&ctx, &mut app, vec![egui::Event::Cut]);
    assert_eq!(counts(&app), (4, 2));
    press(&ctx, &mut app, Key::Z, egui::Modifiers::CTRL);
    assert_eq!(counts(&app), (6, 3));
}

#[test]
fn pasting_text_from_other_programs() {
    let ctx = Context::default();
    let mut app = make_test_app(&ctx);
    let paste = |app: &mut MolSketchApp, text: &str| {
        send(&ctx, app, vec![egui::Event::Paste(text.into())]);
    };
    paste(&mut app, "c1ccccc1O\n");
    assert_eq!(app.doc.page().atoms.len(), 7);
    let mol = export_mol_v2000(app.doc.page()).unwrap();
    paste(&mut app, &mol);
    assert_eq!(app.doc.page().atoms.len(), 14);

    // Text that is not a structure changes nothing, not even the undo history
    let steps = app.undo_stack.len();
    paste(&mut app, "see Table 2 for details");
    paste(&mut app, "two\nlines");
    assert_eq!((app.doc.page().atoms.len(), app.undo_stack.len()), (14, steps));
    assert!(app.status_msg.starts_with("Cannot paste"), "{}", app.status_msg);
}

#[test]
fn keys_edit_what_is_under_the_pointer() {
    let ctx = Context::default();
    let mut app = app_with_ethane();
    let (atom, bond) = (app.doc.page().atoms[0].id, app.doc.page().bonds[0].id);
    app.hovered_atom = Some(atom);
    press(&ctx, &mut app, Key::N, egui::Modifiers::NONE);
    assert_eq!(app.doc.page().atoms[0].element, "N");
    assert_eq!(app.active_element, "C");
    app.hovered_atom = None;
    app.hovered_bond = Some(bond);
    press(&ctx, &mut app, Key::Num2, egui::Modifiers::NONE);
    assert_eq!(app.doc.page().bonds[0].order, BondOrder::Double);
    app.hovered_bond = None;
    press(&ctx, &mut app, Key::O, egui::Modifiers::NONE);
    assert_eq!(app.active_element, "O");
}

/// Drag with the primary button, as the canvas sees it.
fn drag(ctx: &Context, app: &mut MolSketchApp, from: Pos2, to: Pos2) {
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let frames = [
        vec![],
        vec![egui::Event::PointerMoved(from)],
        vec![button(from, true)],
        vec![egui::Event::PointerMoved(from + (to - from) * 0.5)],
        vec![egui::Event::PointerMoved(to)],
        vec![button(to, false)],
        vec![],
    ];
    for events in frames {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_canvas_and_interact(ctx));
    }
}

#[test]
fn dragging_moves_objects_and_boxes_select_them() {
    let ctx = Context::default();
    let mut app = app_with_ethane();
    app.initialized_view = true;
    app.pan = Vec2::new(200.0, 200.0);
    app.zoom = 1.0;
    app.struct_tool = StructureTool::SelectMove;
    let id = app.doc.page_mut().alloc_id();
    app.doc.page_mut().arrows.push(ReactionArrow {
        id,
        x1: 100.0,
        y1: 50.0,
        x2: 200.0,
        y2: 50.0,
        kind: ArrowKind::Forward,
        above_text: String::new(),
        below_text: String::new(),
    });
    let origin = ctx.screen_rect().min + app.pan;
    drag(&ctx, &mut app, origin + Vec2::new(150.0, 50.0), origin + Vec2::new(180.0, 90.0));
    let arrow = &app.doc.page().arrows[0];
    assert!((arrow.x1 - 130.0).abs() < 9.0 && (arrow.y1 - 90.0).abs() < 9.0, "{arrow:?}");
    assert_eq!(app.selected_objects.len(), 1);
    assert!(app.selected_atoms.is_empty());

    drag(&ctx, &mut app, origin + Vec2::new(-60.0, -60.0), origin + Vec2::new(300.0, 160.0));
    assert_eq!((app.selected_atoms.len(), app.selected_objects.len()), (2, 1));
    app.delete_selection();
    assert!(!MolSketchApp::page_has_content(app.doc.page()));
}

#[test]
fn opening_a_file_does_not_change_the_default_style() {
    let dir = scratch("default-style");
    let mut app = app_with_ethane();
    app.doc.style.show_atom_numbers = true;
    app.doc.style.name = "From a file".into();
    let path = dir.join("a.chemol.json").to_string_lossy().into_owned();
    app.perform_save(&path, SaveLoadFormat::MolSketchJson).unwrap();
    app.perform_open(&path, SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument).unwrap();
    let saved = MolSketchApp::load_prefs_file().unwrap();
    assert_ne!(saved.default_style.name, "From a file");
    assert!(!saved.recent_files.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unsaved_work_survives_an_unexpected_exit() {
    let dir = scratch("crash");
    let mut app = app_with_ethane();
    app.recovery = Some(Recovery::start(&dir).unwrap());
    app.recovery.as_mut().unwrap().store(None, &app.doc).unwrap();
    drop(app);

    let mut app = make_test_app(&Context::default());
    app.recovery = Some(Recovery::start(&dir).unwrap());
    let copies = recovery::leftovers(&dir);
    app.recover(&copies[0], recovery::load(&copies[0]).unwrap());
    assert_eq!(app.doc.page().atoms.len(), 2);
    assert!(app.dirty);
    assert!(!copies[0].exists());

    // Saving makes the copy unnecessary
    app.dirty = false;
    app.update_recovery(&Context::default());
    app.recovery.take().unwrap().finish();
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir(&dir).unwrap();
}

#[test]
fn clicking_a_problem_selects_and_centers_it() {
    let bl = 46.0;
    let mut app = make_test_app(&Context::default());
    import_smiles(app.doc.page_mut(), "CC(N)C(=O)O", 900.0, 700.0, bl).unwrap();
    let issues = check(app.doc.page());
    app.go_to(&issues[0]);
    let id = app.doc.page().atoms[1].id;
    assert_eq!(app.selected_atoms, HashSet::from([id]));
    // The window opens and survives a frame, and the results follow the drawing
    app.validation_open = true;
    let ctx = Context::default();
    let _ = ctx.run(Default::default(), |ctx| app.draw_validation(ctx));
    assert_eq!(app.derived().issues.as_ref().unwrap().len(), 1);
    app.doc.page_mut().atoms.clear();
    app.doc.page_mut().bonds.clear();
    assert!(app.derived().issues.is_none());
}

#[test]
fn descriptors_follow_the_drawing_while_shown() {
    let mut app = make_test_app(&Context::default());
    import_smiles(app.doc.page_mut(), "C[C@H](N)C(=O)O", 400.0, 300.0, 46.0).unwrap();
    app.refresh_descriptors();
    assert!(app.doc.page().atoms[1].stereo_descriptor.is_none());
    app.doc.style.show_stereo_descriptors = true;
    app.refresh_descriptors();
    let first = app.doc.page().atoms[1].stereo_descriptor.clone().unwrap();
    for b in &mut app.doc.page_mut().bonds {
        b.stereo = b.stereo.turned_over();
    }
    app.refresh_descriptors();
    assert_ne!(app.doc.page().atoms[1].stereo_descriptor.clone().unwrap(), first);
}

#[test]
fn iupac_nomenclature_dialog_handles_blank_and_drawn_molecules() {
    let ctx = Context::default();
    let mut app = make_test_app(&ctx);

    // Blank page reports EmptyDocument without mutating state
    app.run_iupac_nomenclature();
    assert!(app.iupac_dialog_open);
    assert!(matches!(
        app.iupac_outcome,
        Some(Err(crate::nomenclature::NomenclatureError::EmptyDocument))
    ));
    let _ = ctx.run(Default::default(), |ctx| app.draw_iupac_dialog(ctx));

    // Drawn molecule generates name and leaves page intact
    import_smiles(app.doc.page_mut(), "CCO", 400.0, 300.0, 46.0).unwrap();
    let before_atoms = app.doc.page().atoms.len();
    let before_bonds = app.doc.page().bonds.len();
    app.run_iupac_nomenclature();
    assert!(app.iupac_dialog_open);
    match &app.iupac_outcome {
        Some(Ok(res)) => assert_eq!(res.name, "ethanol"),
        other => panic!("unexpected IUPAC outcome: {other:?}"),
    }
    assert_eq!(app.doc.page().atoms.len(), before_atoms);
    assert_eq!(app.doc.page().bonds.len(), before_bonds);
    let _ = ctx.run(Default::default(), |ctx| app.draw_iupac_dialog(ctx));
}

#[test]
fn global_default_style_and_canvas_size_presets_work() {
    let ctx = Context::default();
    let mut app = make_test_app(&ctx);

    // Verify standard paper presets and orientations
    let a4_p = CanvasSize::from_preset(PaperPreset::A4, PageOrientation::Portrait);
    let a4_l = CanvasSize::from_preset(PaperPreset::A4, PageOrientation::Landscape);
    assert!(a4_p.world_size().0 < a4_p.world_size().1);
    assert_eq!(a4_p.world_size().0, a4_l.world_size().1);
    assert_eq!(a4_p.world_size().1, a4_l.world_size().0);

    let letter = CanvasSize::from_preset(PaperPreset::Letter, PageOrientation::Portrait);
    let legal = CanvasSize::from_preset(PaperPreset::Legal, PageOrientation::Portrait);
    assert_eq!(letter.size_pt().0, 8.5 * 72.0);
    assert_eq!(letter.size_pt().1, 11.0 * 72.0);
    assert_eq!(legal.size_pt().1, 14.0 * 72.0);

    // Set global default style and canvas size, then create a new document
    let mut custom_style = StructureStyle::default_style();
    custom_style.name = "Global ACS".into();
    app.global_default_style = custom_style;
    app.global_default_canvas_size = a4_p;
    app.save_display_options();

    app.execute_pending_action(PendingAction::NewDocument, &ctx);
    assert_eq!(app.doc.style.name, "Global ACS");
    assert_eq!(app.doc.canvas_size.preset, PaperPreset::A4);

    // Headless UI smoke test for Page & Canvas Size dialog
    app.open_canvas_size_dialog();
    assert!(app.canvas_size_dialog_open);
    let _ = ctx.run(Default::default(), |ctx| app.draw_canvas_size_dialog(ctx));
}

#[test]
fn all_internal_windows_have_stable_size() {
    type WindowCase = (&'static str, fn(&mut MolSketchApp));
    let mut drifted = Vec::new();
    for &ppp in &[1.0_f32, 1.25, 1.5, 2.0] {
        let windows: &[WindowCase] = &[
            ("Interface Theme & Color Palettes", |a| a.theme_dialog_open = true),
            ("Periodic Table of Elements", |a| a.periodic_table_open = true),
            ("Template Window (F5)", |a| a.template_window_open = true),
            ("Structure from SMILES / Generate SMILES", |a| a.smiles_dialog_open = true),
            ("MDL Molfile (V2000) Import / Export", |a| a.mol_dialog_open = true),
            ("Save Style", |a| a.save_style_dialog_open = true),
            ("Preferences — Structure Display Options", |a| a.prefs_dialog_open = true),
            ("Publisher Figure & Structure Style Guidelines", |a| a.guidelines_dialog_open = true),
            ("CheMol — Shortcuts & Tips", |a| a.help_dialog_open = true),
            ("Page & Canvas Size", |a| a.open_canvas_size_dialog()),
            ("Generate IUPAC Name", |a| {
                import_smiles(a.doc.page_mut(), "CCO", 400.0, 300.0, 46.0).unwrap();
                a.run_iupac_nomenclature();
            }),
            ("Check Structure", |a| a.validation_open = true),
            ("About CheMol", |a| a.about_open = true),
            ("Atom Properties", |a| {
                let id = a.doc.page_mut().add_atom("C", 100.0, 100.0);
                a.open_atom_editor(id);
            }),
            ("Save / Export File", |a| a.file_dialog_mode = Some(FileDialogMode::SaveAs)),
            ("Confirm Exit", |a| a.pending_confirm = Some(PendingAction::ExitApp)),
        ];

        for &(title, setup) in windows {
            let ctx = Context::default();
            ctx.set_pixels_per_point(ppp);
            let mut app = make_test_app(&ctx);
            app.style_dialog_open = false;
            setup(&mut app);

            let mut raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1240.0, 780.0))),
                ..Default::default()
            };
            let mut time = 0.0_f64;
            for _ in 0..5 {
                time += 1.0 / 60.0;
                raw_input.time = Some(time);
                let _ = ctx.run(raw_input.clone(), |ctx| app.draw_modals(ctx));
            }
            let area_id = egui::Id::new(title);
            let baseline = ctx
                .memory(|m| m.area_rect(area_id))
                .unwrap_or_else(|| panic!("window '{title}' rect should exist at ppp={ppp}"));

            for frame in 0..25 {
                time += 1.0 / 60.0;
                raw_input.time = Some(time);
                let _ = ctx.run(raw_input.clone(), |ctx| app.draw_modals(ctx));
                let rect = ctx.memory(|m| m.area_rect(area_id)).unwrap();
                let dw = (rect.width() - baseline.width()).abs();
                let dh = (rect.height() - baseline.height()).abs();
                if dw > 0.05 || dh > 0.05 {
                    drifted.push(format!(
                        "'{title}' ppp={ppp} frame={frame}: baseline=({:.2}x{:.2}) -> now=({:.2}x{:.2})",
                        baseline.width(),
                        baseline.height(),
                        rect.width(),
                        rect.height()
                    ));
                    break;
                }
            }
        }
    }
    assert!(drifted.is_empty(), "Window size drift detected:\n{}", drifted.join("\n"));
}
