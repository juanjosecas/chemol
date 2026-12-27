use std::collections::HashSet;
use std::path::PathBuf;

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke,
    TopBottomPanel, Vec2, ViewportCommand,
};

use crate::aromaticity::set_aromaticity;
use crate::chemistry::{
    add_explicit_hydrogens, align_bond_axis, auto_renumber, best_sprout_angle, build_caffeine_demo,
    calculate_properties, clean_structure, clear_numbering, connected_fragments, flip_atoms,
    flip_on_bond, generate_stereo_descriptors, optimize_3d, remove_explicit_hydrogens, rotate_2d,
    rotate_3d, scale_2d, toggle_tautomer,
};
use crate::data_loss::{has_stereochemistry, lost_content, smiles_has_stereo, InterchangeFormat};
use crate::elements::{lookup_element, ELEMENTS, QUICK_ELEMENTS};
use crate::formats::{
    export_mol_v2000, export_png, export_sdf, export_smiles, export_smiles_file, export_svg,
    export_xyz, import_mol_v2000, import_sdf, import_smiles, import_smiles_file, import_xyz,
};
use crate::model::{
    AppMode, ArrowKind, AtomFontType, BondOrder, BondStereo, CarbonLabelMode, ColorScheme,
    DisplayPreferences, Document, DocumentUnit, DrawKind, DrawObject, HydrogenPos, ImplicitHMode,
    NumberingStyle, Page, PolymerBracket, RadicalKind, ReactionArrow, ReactionPlus, StructureStyle,
    BOND_ANGLE_SNAP_DEG, CHARGE_MAX, CHARGE_MIN, DEFAULT_GRID_SPACING, ISOTOPE_MAX, ISOTOPE_MIN,
    PUBLISHER_GUIDELINES, VALENCE_MAX, VALENCE_MIN,
};
use crate::render::{
    build_style_preview_molecule, paint_tool_icon, render_canvas, render_style_preview,
    RenderOverlay, ToolIcon, ViewTransform,
};
use crate::storage::write_atomic;
use crate::templates::{
    attach_template_to_atom, build_template_library, fuse_template_on_bond, place_template_free,
    ChemTemplate, TemplateCategory, QUICK_TEMPLATE_IDS,
};
use crate::theme::{
    hex_color, DarkPalette, LightPalette, PaletteGroup, ThemePalette, UiThemeConfig, UiThemeMode,
};
use crate::ui::save_prompts::{loss_dialog, notice_dialog, LossChoice};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureTool {
    SelectMove,
    SelectRotateResize,
    Rotate3D,
    Lasso,
    DrawNormal,
    DrawContinuous,
    DrawChains,
    UpStereo,
    DownStereo,
    UndefinedStereo,
    AromaticBond,
    CoordBond,
    ReactionPlus,
    ReactionArrow,
    PolymerBracket,
    AtomMap,
    ChargePlus,
    ChargeMinus,
    Radical,
    EditAtomLabel,
    Eraser,
    SetBondHoriz,
    SetBondVert,
    FlipOnBond,
    PlaceTemplate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawTool {
    Select,
    Line,
    Arrow,
    Rectangle,
    RoundedRect,
    Ellipse,
    BracketBox,
    Text,
}

enum DragState {
    None,
    DrawingBond {
        start_atom: u64,
        start_pos: Pos2,
        cur_pos: Pos2,
        created_start: bool,
    },
    DrawingChain {
        start_atom: Option<u64>,
        points: Vec<(f32, f32)>,
    },
    MovingSelection {
        last_world: Pos2,
    },
    Rotating2D {
        center: Pos2,
        last_angle: f32,
    },
    Rotating3D {
        last_screen: Pos2,
    },
    BoxSelect {
        start_screen: Pos2,
        cur_screen: Pos2,
    },
    LassoSelect {
        points: Vec<Pos2>,
    },
    DrawingArrow {
        start_world: Pos2,
        cur_world: Pos2,
    },
    DrawingBracket {
        start_world: Pos2,
        cur_world: Pos2,
    },
    DrawingVectorObj {
        obj: DrawObject,
    },
}

pub struct MolSketchApp {
    doc: Document,
    undo_stack: Vec<Document>,
    redo_stack: Vec<Document>,

    mode: AppMode,
    struct_tool: StructureTool,
    draw_tool: DrawTool,
    active_element: String,
    active_bond_order: BondOrder,
    active_arrow_kind: ArrowKind,
    arrow_above_text: String,
    arrow_below_text: String,

    // Templates
    templates: Vec<ChemTemplate>,
    active_template_id: String,
    template_window_open: bool,
    template_category: TemplateCategory,

    // Draw mode properties
    draw_stroke_color: [u8; 4],
    draw_fill_color: [u8; 4],
    draw_use_fill: bool,
    draw_stroke_width: f32,
    draw_text_buf: String,
    draw_font_size: f32,

    // Selection & interaction
    selected_atoms: HashSet<u64>,
    selected_bonds: HashSet<u64>,
    selected_draw: HashSet<u64>,
    continuous_anchor: Option<u64>,
    next_map_number: u32,
    drag: DragState,

    // Viewport & Interface Theme
    pan: Vec2,
    zoom: f32,
    show_grid: bool,
    snap_grid: bool,
    show_props_panel: bool,
    ball_and_stick_3d: bool,
    initialized_view: bool,
    ui_theme: UiThemeConfig,
    applied_theme: UiThemeConfig,

    // Modals
    periodic_table_open: bool,
    pt_hover_z: u8,
    smiles_dialog_open: bool,
    smiles_input: String,
    smiles_error: Option<String>,
    mol_dialog_open: bool,
    mol_buffer: String,
    mol_error: Option<String>,
    style_dialog_open: bool,
    style_draft: StructureStyle,
    style_preset_selection: String,
    style_preview_use_current_page: bool,
    style_preview_true_scale: bool,
    user_styles: Vec<StructureStyle>,
    rescale_on_style_apply: bool,
    save_style_dialog_open: bool,
    save_style_name_input: String,
    prefs_dialog_open: bool,
    theme_dialog_open: bool,
    guidelines_dialog_open: bool,
    help_dialog_open: bool,
    editing_atom_id: Option<u64>,
    atom_edit_label: String,
    atom_edit_isotope: String,
    atom_edit_valence: String,
    atom_edit_number: String,
    save_path_input: String,
    file_dialog_mode: Option<FileDialogMode>,
    file_dialog_format: SaveLoadFormat,
    file_open_target: OpenTargetMode,
    file_browser_dir: PathBuf,
    file_dialog_error: Option<String>,
    png_export_scale: f32,

    // Document persistence, preferences, and close confirmations
    current_file_path: Option<PathBuf>,
    dirty: bool,
    load_demo_on_startup: bool,
    confirm_on_close: bool,
    recent_files: Vec<String>,
    pending_confirm: Option<PendingAction>,
    after_save_action: Option<PendingAction>,
    /// Save waiting for the user to accept that the format drops some content.
    lossy_save: Option<LossySave>,
    import_notice: Option<String>,
    allow_close: bool,
    last_window_title: String,

    // Status message
    status_msg: String,

    // Headless/unfocused --screenshot capture support
    screenshot_path: Option<PathBuf>,
    frame_count: u32,
    screenshot_requested: bool,
    screenshot_saved: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileDialogMode {
    SaveAs,
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SaveLoadFormat {
    Auto,
    MolSketchJson,
    MolV2000,
    Sdf,
    Smiles,
    Xyz,
    Svg,
    Png,
}

impl SaveLoadFormat {
    const SAVE_ALL: &'static [SaveLoadFormat] = &[
        SaveLoadFormat::MolSketchJson,
        SaveLoadFormat::MolV2000,
        SaveLoadFormat::Sdf,
        SaveLoadFormat::Smiles,
        SaveLoadFormat::Xyz,
        SaveLoadFormat::Svg,
        SaveLoadFormat::Png,
    ];

    const OPEN_ALL: &'static [SaveLoadFormat] = &[
        SaveLoadFormat::Auto,
        SaveLoadFormat::MolSketchJson,
        SaveLoadFormat::MolV2000,
        SaveLoadFormat::Sdf,
        SaveLoadFormat::Smiles,
        SaveLoadFormat::Xyz,
    ];

    fn label(self) -> &'static str {
        match self {
            SaveLoadFormat::Auto => "Auto-detect by extension",
            SaveLoadFormat::MolSketchJson => "CheMol Project (.chemol.json)",
            SaveLoadFormat::MolV2000 => "MDL Molfile V2000 (.mol)",
            SaveLoadFormat::Sdf => "MDL SDfile Multi-Page (.sdf)",
            SaveLoadFormat::Smiles => "SMILES File (.smi)",
            SaveLoadFormat::Xyz => "XYZ Coordinates (.xyz)",
            SaveLoadFormat::Svg => "SVG Vector Image (.svg)",
            SaveLoadFormat::Png => "PNG Image (.png)",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => "chemol.json",
            SaveLoadFormat::MolV2000 => "mol",
            SaveLoadFormat::Sdf => "sdf",
            SaveLoadFormat::Smiles => "smi",
            SaveLoadFormat::Xyz => "xyz",
            SaveLoadFormat::Svg => "svg",
            SaveLoadFormat::Png => "png",
        }
    }

    fn default_filename(self) -> &'static str {
        match self {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => "project.chemol.json",
            SaveLoadFormat::MolV2000 => "structure.mol",
            SaveLoadFormat::Sdf => "structures.sdf",
            SaveLoadFormat::Smiles => "structures.smi",
            SaveLoadFormat::Xyz => "structure.xyz",
            SaveLoadFormat::Svg => "structure.svg",
            SaveLoadFormat::Png => "structure.png",
        }
    }

    fn from_path(path: &str) -> SaveLoadFormat {
        let low = path.trim().to_ascii_lowercase();
        if low.ends_with(".mol") {
            SaveLoadFormat::MolV2000
        } else if low.ends_with(".sdf") {
            SaveLoadFormat::Sdf
        } else if low.ends_with(".smi") || low.ends_with(".smiles") {
            SaveLoadFormat::Smiles
        } else if low.ends_with(".xyz") {
            SaveLoadFormat::Xyz
        } else if low.ends_with(".svg") {
            SaveLoadFormat::Svg
        } else if low.ends_with(".png") {
            SaveLoadFormat::Png
        } else {
            SaveLoadFormat::MolSketchJson
        }
    }

    /// The interchange format this writes, or `None` for the native project and image exports.
    fn interchange(self) -> Option<InterchangeFormat> {
        match self {
            SaveLoadFormat::MolV2000 => Some(InterchangeFormat::Mol),
            SaveLoadFormat::Sdf => Some(InterchangeFormat::Sdf),
            SaveLoadFormat::Smiles => Some(InterchangeFormat::Smiles),
            SaveLoadFormat::Xyz => Some(InterchangeFormat::Xyz),
            _ => None,
        }
    }

    fn matches_filename(self, name: &str) -> bool {
        let low = name.to_ascii_lowercase();
        match self {
            SaveLoadFormat::Auto => {
                low.ends_with(".json")
                    || low.ends_with(".mol")
                    || low.ends_with(".sdf")
                    || low.ends_with(".smi")
                    || low.ends_with(".smiles")
                    || low.ends_with(".xyz")
            }
            SaveLoadFormat::MolSketchJson => low.ends_with(".json"),
            SaveLoadFormat::MolV2000 => low.ends_with(".mol"),
            SaveLoadFormat::Sdf => low.ends_with(".sdf"),
            SaveLoadFormat::Smiles => low.ends_with(".smi") || low.ends_with(".smiles"),
            SaveLoadFormat::Xyz => low.ends_with(".xyz"),
            SaveLoadFormat::Svg => low.ends_with(".svg"),
            SaveLoadFormat::Png => low.ends_with(".png"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OpenTargetMode {
    ReplaceDocument,
    ImportNewPage,
    AppendCurrentPage,
}

impl OpenTargetMode {
    fn label(self) -> &'static str {
        match self {
            OpenTargetMode::ReplaceDocument => "Replace current document",
            OpenTargetMode::ImportNewPage => "Import into new page(s)",
            OpenTargetMode::AppendCurrentPage => "Add onto current page",
        }
    }
}

#[derive(Clone, Debug)]
struct LossySave {
    path: String,
    format: SaveLoadFormat,
    lost: Vec<&'static str>,
}

const SMILES_STEREO_NOTICE: &str = "Stereochemistry in SMILES (@, / and \\) is not supported yet. \
    The structure was imported without it: check the stereocentres and double bonds before using it.";

#[derive(Clone, Debug)]
enum PendingAction {
    ExitApp,
    NewDocument,
    ClearPage,
    OpenDialog,
    OpenRecent(String),
    LoadDemo(&'static str),
    DeletePage(usize),
}

const SAMPLE_MOLECULES: &[(&str, &str, &str)] = &[
    ("Caffeine", "C₈H₁₀N₄O₂ — Methylxanthine stimulant", "CAFFEINE_BUILTIN"),
    ("Aspirin", "C₉H₈O₄ — Acetylsalicylic acid", "CC(=O)Oc1ccccc1C(=O)O"),
    ("Ibuprofen", "C₁₃H₁₈O₂ — Anti-inflammatory", "CC(C)Cc1ccc(C(C)C(=O)O)cc1"),
    ("Paracetamol", "C₈H₉NO₂ — Acetaminophen", "CC(=O)Nc1ccc(O)cc1"),
    ("Glucose (Ring)", "C₆H₁₂O₆ — Pyranose ring", "OCC1OC(O)C(O)C(O)C1O"),
];

impl MolSketchApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot_path: Option<PathBuf>,
        theme_override: Option<UiThemeConfig>,
        open_theme_picker: bool,
        open_style_settings: bool,
    ) -> Self {
        let prefs = Self::load_prefs_file().unwrap_or_default();
        let ui_theme = theme_override.unwrap_or_else(|| prefs.ui_theme.clone());
        let palette = ui_theme.resolve();
        palette.apply_modern_style(&cc.egui_ctx);

        let mut doc = Document::new();
        doc.style = prefs.default_style.clone();
        // Start blank by default; optionally load the Caffeine demo only if enabled in Preferences
        if prefs.load_demo_on_startup {
            doc.pages[0] = build_caffeine_demo(410.0, 275.0);
        }

        let templates = build_template_library();
        let initial_style_name = doc.style.name.clone();
        let initial_style = doc.style.clone();
        let default_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        Self {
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
            draw_font_size: 16.0,
            selected_atoms: HashSet::new(),
            selected_bonds: HashSet::new(),
            selected_draw: HashSet::new(),
            continuous_anchor: None,
            next_map_number: 1,
            drag: DragState::None,
            pan: Vec2::new(24.0, 16.0),
            zoom: 1.0,
            show_grid: prefs.show_grid,
            snap_grid: prefs.snap_grid,
            show_props_panel: prefs.show_props_panel,
            ball_and_stick_3d: prefs.ball_and_stick_3d,
            initialized_view: false,
            applied_theme: ui_theme.clone(),
            ui_theme,
            periodic_table_open: false,
            pt_hover_z: 6,
            smiles_dialog_open: false,
            smiles_input: "CC(=O)Oc1ccccc1C(=O)O".into(),
            smiles_error: None,
            mol_dialog_open: false,
            mol_buffer: String::new(),
            mol_error: None,
            style_dialog_open: open_style_settings,
            style_draft: initial_style,
            style_preset_selection: initial_style_name,
            style_preview_use_current_page: false,
            style_preview_true_scale: true,
            user_styles: prefs.user_styles,
            rescale_on_style_apply: true,
            save_style_dialog_open: false,
            save_style_name_input: "My Journal Style".into(),
            prefs_dialog_open: false,
            theme_dialog_open: open_theme_picker,
            guidelines_dialog_open: false,
            help_dialog_open: false,
            editing_atom_id: None,
            atom_edit_label: String::new(),
            atom_edit_isotope: String::new(),
            atom_edit_valence: String::new(),
            atom_edit_number: String::new(),
            save_path_input: "project.chemol.json".into(),
            file_dialog_mode: None,
            file_dialog_format: SaveLoadFormat::MolSketchJson,
            file_open_target: OpenTargetMode::ReplaceDocument,
            file_browser_dir: default_dir,
            file_dialog_error: None,
            png_export_scale: 2.0,
            current_file_path: None,
            dirty: false,
            load_demo_on_startup: prefs.load_demo_on_startup,
            confirm_on_close: prefs.confirm_on_close,
            recent_files: prefs.recent_files,
            pending_confirm: None,
            after_save_action: None,
            lossy_save: None,
            import_notice: None,
            allow_close: false,
            last_window_title: String::new(),
            status_msg: "Ready — Click canvas to draw bonds, pick a template on the right, or open a file (Ctrl+O).".into(),
            screenshot_path,
            frame_count: 0,
            screenshot_requested: false,
            screenshot_saved: false,
        }
    }

    fn sync_theme_visuals(&mut self, ctx: &Context) {
        if self.applied_theme != self.ui_theme {
            let pal = self.ui_theme.resolve();
            pal.apply_modern_style(ctx);
            self.applied_theme = self.ui_theme.clone();
            self.status_msg = format!("Interface theme: {}", self.ui_theme.display_name());
        }
    }

    fn theme_palette(&self) -> ThemePalette {
        self.ui_theme.resolve()
    }

    fn prefs_file_path() -> PathBuf {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return PathBuf::from(xdg).join("chemol").join("display_prefs.json");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home).join(".config").join("chemol").join("display_prefs.json");
            }
        }
        PathBuf::from("chemol_prefs.json")
    }

    fn load_prefs_file() -> Option<DisplayPreferences> {
        let p = Self::prefs_file_path();
        let data = std::fs::read_to_string(p).ok()?;
        serde_json::from_str(&data).ok()
    }

    fn save_display_options(&mut self) {
        let prefs = DisplayPreferences {
            default_style: self.doc.style.clone(),
            user_styles: self.user_styles.clone(),
            show_grid: self.show_grid,
            snap_grid: self.snap_grid,
            ball_and_stick_3d: self.ball_and_stick_3d,
            show_props_panel: self.show_props_panel,
            ui_theme: self.ui_theme.clone(),
            load_demo_on_startup: self.load_demo_on_startup,
            confirm_on_close: self.confirm_on_close,
            recent_files: self.recent_files.clone(),
        };
        let path = Self::prefs_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&prefs)
            .map_err(|e| e.to_string())
            .and_then(|s| write_atomic(&path, s.as_bytes()).map_err(|e| e.to_string()))
        {
            Ok(()) => {
                self.status_msg = "Saved display options and preferences.".into();
            }
            Err(e) => {
                self.status_msg = format!("Could not save display options: {}", e);
            }
        }
    }

    fn persist_prefs_silently(&self) {
        let prefs = DisplayPreferences {
            default_style: self.doc.style.clone(),
            user_styles: self.user_styles.clone(),
            show_grid: self.show_grid,
            snap_grid: self.snap_grid,
            ball_and_stick_3d: self.ball_and_stick_3d,
            show_props_panel: self.show_props_panel,
            ui_theme: self.ui_theme.clone(),
            load_demo_on_startup: self.load_demo_on_startup,
            confirm_on_close: self.confirm_on_close,
            recent_files: self.recent_files.clone(),
        };
        let path = Self::prefs_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(s) = serde_json::to_string_pretty(&prefs) {
            let _ = write_atomic(&path, s.as_bytes());
        }
    }

    fn record_recent_file(&mut self, path: &str) {
        let norm = path.trim().to_string();
        if norm.is_empty() {
            return;
        }
        self.recent_files.retain(|p| p != &norm);
        self.recent_files.insert(0, norm);
        if self.recent_files.len() > 8 {
            self.recent_files.truncate(8);
        }
        self.persist_prefs_silently();
    }

    fn page_has_content(page: &Page) -> bool {
        !page.atoms.is_empty()
            || !page.bonds.is_empty()
            || !page.draw_objects.is_empty()
            || !page.arrows.is_empty()
            || !page.pluses.is_empty()
            || !page.brackets.is_empty()
    }

    fn document_has_content(&self) -> bool {
        self.doc.pages.iter().any(Self::page_has_content)
    }

    fn sync_window_title(&mut self, ctx: &Context) {
        let file_part = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("Untitled");
        let star = if self.dirty { "*" } else { "" };
        let title = if self.current_file_path.is_none() && !self.dirty {
            "CheMol — Chemical Structure Editor".to_string()
        } else {
            format!("CheMol — {}{}", file_part, star)
        };
        if title != self.last_window_title {
            self.last_window_title = title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(title));
        }
    }

    fn handle_close_request(&mut self, ctx: &Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.screenshot_path.is_some() || self.allow_close {
            return;
        }
        if self.dirty || self.confirm_on_close {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pending_confirm = Some(PendingAction::ExitApp);
        }
    }

    fn open_save_as_dialog(&mut self, format: SaveLoadFormat) {
        self.file_dialog_format = format;
        self.file_dialog_error = None;
        let base_dir = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|d| d.exists())
            .map(|d| d.to_path_buf())
            .unwrap_or_else(|| self.file_browser_dir.clone());
        self.file_browser_dir = base_dir.clone();
        let default_name = if format == SaveLoadFormat::MolSketchJson {
            self.current_file_path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|name| match name.rsplit_once('.') {
                    Some((stem, ext)) if !ext.eq_ignore_ascii_case("json") => {
                        format!("{}.{}", stem, format.extension())
                    }
                    _ => name.to_string(),
                })
                .unwrap_or_else(|| format.default_filename().to_string())
        } else {
            format.default_filename().to_string()
        };
        self.save_path_input = base_dir.join(default_name).to_string_lossy().into_owned();
        self.file_dialog_mode = Some(FileDialogMode::SaveAs);
    }

    fn open_file_dialog(&mut self, format: SaveLoadFormat, target: OpenTargetMode) {
        self.file_dialog_format = format;
        self.file_open_target = target;
        self.file_dialog_error = None;
        if let Some(parent) = self
            .current_file_path
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|d| d.exists())
        {
            self.file_browser_dir = parent.to_path_buf();
        }
        self.save_path_input = self
            .file_browser_dir
            .join(format.default_filename())
            .to_string_lossy()
            .into_owned();
        self.file_dialog_mode = Some(FileDialogMode::Open);
    }

    fn quick_save(&mut self, ctx: &Context) -> bool {
        if let Some(path) = self.current_file_path.clone() {
            let path_str = path.to_string_lossy().into_owned();
            let fmt = SaveLoadFormat::from_path(&path_str);
            if matches!(fmt, SaveLoadFormat::Svg | SaveLoadFormat::Png) {
                self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
                return false;
            }
            if self.ask_before_lossy_save(&path_str, fmt) {
                return false;
            }
            match self.perform_save(&path_str, fmt) {
                Ok(()) => {
                    self.status_msg = format!("Saved {}", path_str);
                    if let Some(action) = self.after_save_action.take() {
                        self.execute_pending_action(action, ctx);
                    }
                    true
                }
                Err(e) => {
                    self.status_msg = format!("Save error: {}", e);
                    self.open_save_as_dialog(fmt);
                    self.file_dialog_error = Some(e);
                    false
                }
            }
        } else {
            self.open_save_as_dialog(SaveLoadFormat::MolSketchJson);
            false
        }
    }

    fn ensure_extension(path_str: &str, format: SaveLoadFormat) -> String {
        let trimmed = path_str.trim();
        if trimmed.is_empty() {
            return format.default_filename().to_string();
        }
        if format == SaveLoadFormat::Auto {
            return trimmed.to_string();
        }
        let low = trimmed.to_ascii_lowercase();
        let ext = format.extension();
        let has_ext = match format {
            SaveLoadFormat::MolSketchJson => low.ends_with(".json"),
            SaveLoadFormat::Smiles => low.ends_with(".smi") || low.ends_with(".smiles"),
            _ => low.ends_with(&format!(".{}", ext)),
        };
        if has_ext {
            trimmed.to_string()
        } else {
            format!("{}.{}", trimmed, ext)
        }
    }

    fn resolve_save_format(raw_path: &str, format: SaveLoadFormat) -> SaveLoadFormat {
        if format == SaveLoadFormat::Auto {
            SaveLoadFormat::from_path(raw_path)
        } else {
            format
        }
    }

    fn content_lost_by(&self, format: SaveLoadFormat) -> Vec<&'static str> {
        format
            .interchange()
            .map(|f| lost_content(&self.doc, f))
            .unwrap_or_default()
    }

    /// Open the content-loss dialog when saving in `format` would drop something.
    fn ask_before_lossy_save(&mut self, path: &str, format: SaveLoadFormat) -> bool {
        let format = Self::resolve_save_format(path, format);
        let lost = self.content_lost_by(format);
        if lost.is_empty() {
            return false;
        }
        self.lossy_save = Some(LossySave { path: path.to_string(), format, lost });
        true
    }

    /// Write the document. It only counts as saved when the format keeps all of its content.
    fn perform_save(&mut self, raw_path: &str, format: SaveLoadFormat) -> Result<(), String> {
        let resolved_fmt = Self::resolve_save_format(raw_path, format);
        let path_str = Self::ensure_extension(raw_path, resolved_fmt);
        let path = PathBuf::from(&path_str);
        let data = match resolved_fmt {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => {
                serde_json::to_string_pretty(&self.doc).map_err(|e| e.to_string())?.into_bytes()
            }
            SaveLoadFormat::MolV2000 => export_mol_v2000(self.doc.page())?.into_bytes(),
            SaveLoadFormat::Sdf => export_sdf(&self.doc)?.into_bytes(),
            SaveLoadFormat::Smiles => export_smiles_file(&self.doc).into_bytes(),
            SaveLoadFormat::Xyz => export_xyz(self.doc.page(), &self.doc.style).into_bytes(),
            SaveLoadFormat::Svg => export_svg(self.doc.page(), &self.doc.style).into_bytes(),
            SaveLoadFormat::Png => {
                export_png(self.doc.page(), &self.doc.style, self.png_export_scale)?
            }
        };
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        write_atomic(&path, &data).map_err(|e| e.to_string())?;

        if !matches!(resolved_fmt, SaveLoadFormat::Svg | SaveLoadFormat::Png) {
            if self.content_lost_by(resolved_fmt).is_empty() {
                self.current_file_path = Some(path);
                self.dirty = false;
            }
            self.record_recent_file(&path_str);
        }
        self.save_path_input = path_str;
        Ok(())
    }

    fn finish_lossy_save(&mut self, choice: LossChoice) {
        let Some(request) = self.lossy_save.take() else {
            return;
        };
        match choice {
            LossChoice::SaveProject => self.open_save_as_dialog(SaveLoadFormat::MolSketchJson),
            LossChoice::ExportAnyway => {
                match self.perform_save(&request.path, request.format) {
                    Ok(()) => self.status_msg = format!("Exported copy: {}", self.save_path_input),
                    Err(e) => self.status_msg = format!("Save error: {}", e),
                }
                // The document is still unsaved, so ask again before closing or replacing it
                self.pending_confirm = self.after_save_action.take();
            }
            LossChoice::Cancel => self.after_save_action = None,
        }
    }

    /// Fill the MOL text dialog from the current page.
    fn refresh_mol_buffer(&mut self) {
        match export_mol_v2000(self.doc.page()) {
            Ok(mol) => {
                self.mol_buffer = mol;
                self.mol_error = None;
            }
            Err(e) => {
                self.mol_buffer.clear();
                self.mol_error = Some(e);
            }
        }
    }

    /// Reminder to append to status messages after copying a SMILES string.
    fn smiles_stereo_note(&self) -> &'static str {
        if has_stereochemistry(self.doc.page()) {
            " — stereochemistry is not included"
        } else {
            ""
        }
    }

    fn perform_open(
        &mut self,
        raw_path: &str,
        format: SaveLoadFormat,
        target: OpenTargetMode,
    ) -> Result<(), String> {
        let path_str = raw_path.trim().to_string();
        if path_str.is_empty() {
            return Err("Please enter or choose a file path.".into());
        }
        let resolved_fmt = if format == SaveLoadFormat::Auto {
            SaveLoadFormat::from_path(&path_str)
        } else {
            format
        };
        let content = std::fs::read_to_string(&path_str).map_err(|e| e.to_string())?;
        let bl = self.doc.style.bond_length_px();

        match resolved_fmt {
            SaveLoadFormat::Auto | SaveLoadFormat::MolSketchJson => {
                let loaded: Document = serde_json::from_str(&content)
                    .map_err(|e| format!("Invalid CheMol JSON file: {}", e))?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        self.doc = loaded;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage | OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        for p in loaded.pages {
                            self.doc.pages.push(p);
                        }
                        self.doc.active_page = start_idx;
                    }
                }
            }
            SaveLoadFormat::MolV2000 => match target {
                OpenTargetMode::ReplaceDocument => {
                    let mut doc = Document::new();
                    doc.style = self.doc.style.clone();
                    import_mol_v2000(&mut doc.pages[0], &content, 410.0, 275.0, bl)?;
                    self.doc = doc;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.current_file_path = Some(PathBuf::from(&path_str));
                    self.dirty = false;
                }
                OpenTargetMode::ImportNewPage => {
                    self.push_undo();
                    let n = self.doc.pages.len() + 1;
                    let mut page = Page::new(format!("Page {}", n));
                    import_mol_v2000(&mut page, &content, 410.0, 275.0, bl)?;
                    self.doc.pages.push(page);
                    self.doc.active_page = self.doc.pages.len() - 1;
                }
                OpenTargetMode::AppendCurrentPage => {
                    self.push_undo();
                    import_mol_v2000(self.doc.page_mut(), &content, 410.0, 275.0, bl)?;
                }
            },
            SaveLoadFormat::Sdf => {
                let pages = import_sdf(&content, 410.0, 275.0, bl)?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        let mut doc = Document::new();
                        doc.style = self.doc.style.clone();
                        doc.pages = pages;
                        doc.active_page = 0;
                        self.doc = doc;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage | OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        self.doc.pages.extend(pages);
                        self.doc.active_page = start_idx;
                    }
                }
            }
            SaveLoadFormat::Smiles => {
                let pages = import_smiles_file(&content, 410.0, 275.0, bl)?;
                match target {
                    OpenTargetMode::ReplaceDocument => {
                        let mut doc = Document::new();
                        doc.style = self.doc.style.clone();
                        doc.pages = pages;
                        doc.active_page = 0;
                        self.doc = doc;
                        self.undo_stack.clear();
                        self.redo_stack.clear();
                        self.current_file_path = Some(PathBuf::from(&path_str));
                        self.dirty = false;
                    }
                    OpenTargetMode::ImportNewPage => {
                        self.push_undo();
                        let start_idx = self.doc.pages.len();
                        self.doc.pages.extend(pages);
                        self.doc.active_page = start_idx;
                    }
                    OpenTargetMode::AppendCurrentPage => {
                        self.push_undo();
                        let first_line = content
                            .lines()
                            .map(str::trim)
                            .find(|l| !l.is_empty() && !l.starts_with('#'))
                            .ok_or_else(|| "No SMILES found in file.".to_string())?;
                        import_smiles(self.doc.page_mut(), first_line, 410.0, 275.0, bl)?;
                    }
                }
            }
            SaveLoadFormat::Xyz => match target {
                OpenTargetMode::ReplaceDocument => {
                    let mut doc = Document::new();
                    doc.style = self.doc.style.clone();
                    import_xyz(&mut doc.pages[0], &content, 410.0, 275.0, bl)?;
                    self.doc = doc;
                    self.undo_stack.clear();
                    self.redo_stack.clear();
                    self.current_file_path = Some(PathBuf::from(&path_str));
                    self.dirty = false;
                }
                OpenTargetMode::ImportNewPage => {
                    self.push_undo();
                    let n = self.doc.pages.len() + 1;
                    let mut page = Page::new(format!("Page {}", n));
                    import_xyz(&mut page, &content, 410.0, 275.0, bl)?;
                    self.doc.pages.push(page);
                    self.doc.active_page = self.doc.pages.len() - 1;
                }
                OpenTargetMode::AppendCurrentPage => {
                    self.push_undo();
                    import_xyz(self.doc.page_mut(), &content, 410.0, 275.0, bl)?;
                }
            },
            SaveLoadFormat::Svg | SaveLoadFormat::Png => {
                return Err("SVG and PNG are export-only image formats.".into());
            }
        }

        if resolved_fmt == SaveLoadFormat::Smiles
            && content.lines().any(|l| !l.trim_start().starts_with('#') && smiles_has_stereo(l))
        {
            self.import_notice = Some(SMILES_STEREO_NOTICE.into());
        }
        self.selected_atoms.clear();
        self.selected_bonds.clear();
        self.selected_draw.clear();
        self.initialized_view = false;
        self.record_recent_file(&path_str);
        Ok(())
    }

    fn load_sample_molecule(&mut self, name: &str) {
        self.push_undo();
        let page_name = self.doc.page().name.clone();
        if name == "Caffeine" {
            let mut p = build_caffeine_demo(410.0, 275.0);
            p.name = page_name;
            *self.doc.page_mut() = p;
        } else if let Some(&(_, _, smi)) = SAMPLE_MOLECULES.iter().find(|(n, _, _)| *n == name) {
            let mut p = Page::new(page_name);
            let bl = self.doc.style.bond_length_px();
            let _ = import_smiles(&mut p, smi, 410.0, 275.0, bl);
            *self.doc.page_mut() = p;
        }
        self.selected_atoms.clear();
        self.selected_bonds.clear();
        self.selected_draw.clear();
        self.initialized_view = false;
        self.status_msg = format!("Loaded sample molecule: {}", name);
    }

    fn request_action(&mut self, action: PendingAction, ctx: &Context) {
        match &action {
            PendingAction::ExitApp => {
                if self.dirty || self.confirm_on_close {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::DeletePage(idx) => {
                if self.doc.pages.len() <= 1 {
                    return;
                }
                let has_content = self
                    .doc
                    .pages
                    .get(*idx)
                    .map(Self::page_has_content)
                    .unwrap_or(false);
                if has_content {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::ClearPage | PendingAction::LoadDemo(_) => {
                if self.dirty && Self::page_has_content(self.doc.page()) {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
            PendingAction::NewDocument | PendingAction::OpenDialog | PendingAction::OpenRecent(_) => {
                if self.dirty && self.document_has_content() {
                    self.pending_confirm = Some(action);
                } else {
                    self.execute_pending_action(action, ctx);
                }
            }
        }
    }

    fn execute_pending_action(&mut self, action: PendingAction, ctx: &Context) {
        match action {
            PendingAction::ExitApp => {
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            PendingAction::NewDocument => {
                let style = self.doc.style.clone();
                self.doc = Document::new();
                self.doc.style = style;
                self.undo_stack.clear();
                self.redo_stack.clear();
                self.selected_atoms.clear();
                self.selected_bonds.clear();
                self.selected_draw.clear();
                self.current_file_path = None;
                self.dirty = false;
                self.initialized_view = false;
                self.status_msg = "Created new blank document".into();
            }
            PendingAction::ClearPage => {
                self.push_undo();
                let name = self.doc.page().name.clone();
                *self.doc.page_mut() = Page::new(name);
                self.selected_atoms.clear();
                self.selected_bonds.clear();
                self.selected_draw.clear();
                self.status_msg = "Cleared current page".into();
            }
            PendingAction::OpenDialog => {
                self.open_file_dialog(SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument);
            }
            PendingAction::OpenRecent(path) => {
                match self.perform_open(&path, SaveLoadFormat::Auto, OpenTargetMode::ReplaceDocument) {
                    Ok(()) => self.status_msg = format!("Opened {}", path),
                    Err(e) => self.status_msg = format!("Could not open {}: {}", path, e),
                }
            }
            PendingAction::LoadDemo(name) => {
                self.load_sample_molecule(name);
            }
            PendingAction::DeletePage(idx) => {
                if self.doc.pages.len() > 1 && idx < self.doc.pages.len() {
                    self.push_undo();
                    let removed_name = self.doc.pages[idx].name.clone();
                    self.doc.pages.remove(idx);
                    self.doc.active_page = self.doc.active_page.min(self.doc.pages.len() - 1);
                    self.selected_atoms.clear();
                    self.selected_bonds.clear();
                    self.selected_draw.clear();
                    self.status_msg = format!("Deleted {}", removed_name);
                }
            }
        }
    }

    fn try_native_file_dialog(
        is_save: bool,
        format: SaveLoadFormat,
        default_path: &str,
    ) -> Option<String> {
        #[cfg(target_os = "linux")]
        {
            let mut cmd = std::process::Command::new("zenity");
            cmd.arg("--file-selection");
            if is_save {
                cmd.arg("--save").arg("--confirm-overwrite");
                cmd.arg(format!("--title=Save as {}", format.label()));
            } else {
                cmd.arg("--title=Open Chemical Structure or Project");
            }
            if !default_path.is_empty() {
                cmd.arg(format!("--filename={}", default_path));
            }
            if let Ok(out) = cmd.output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(p);
                    }
                }
                return None;
            }
            let mut kcmd = std::process::Command::new("kdialog");
            kcmd.arg(if is_save { "--getsavefilename" } else { "--getopenfilename" });
            kcmd.arg(if default_path.is_empty() { "." } else { default_path });
            if let Ok(out) = kcmd.output() {
                if out.status.success() {
                    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !p.is_empty() {
                        return Some(p);
                    }
                }
            }
            None
        }
        #[cfg(target_os = "macos")]
        {
            let _ = (format, default_path);
            let script = if is_save {
                "POSIX path of (choose file name)"
            } else {
                "POSIX path of (choose file)"
            };
            let out = std::process::Command::new("osascript")
                .args(["-e", script])
                .output()
                .ok()?;
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
            None
        }
        #[cfg(target_os = "windows")]
        {
            let _ = (format, default_path);
            let ps = if is_save {
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }"
            } else {
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }"
            };
            let out = std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", ps])
                .output()
                .ok()?;
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
            None
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            let _ = (is_save, format, default_path);
            None
        }
    }

    fn open_document_style_dialog(&mut self) {
        self.style_draft = self.doc.style.clone();
        self.style_preset_selection = self.doc.style.name.clone();
        self.style_dialog_open = true;
    }

    fn apply_style_to_document(&mut self, new_style: StructureStyle, rescale: bool) {
        let old_len = self.doc.style.bond_length_px();
        let new_len = new_style.bond_length_px();
        self.push_undo();
        if rescale && old_len > 1.0 && (new_len - old_len).abs() > 0.5 {
            let factor = new_len / old_len;
            let empty_sel = HashSet::new();
            for page in &mut self.doc.pages {
                scale_2d(page, &empty_sel, factor);
            }
        }
        let name = new_style.name.clone();
        self.doc.style = new_style;
        self.status_msg = format!("Applied style: {}", name);
    }

    fn all_available_presets(&self) -> Vec<StructureStyle> {
        let mut all = StructureStyle::builtin_presets();
        for u in &self.user_styles {
            all.push(u.clone());
        }
        all
    }

    fn push_undo(&mut self) {
        self.undo_stack.push(self.doc.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.dirty = true;
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.doc.clone());
            self.doc = prev;
            self.selected_atoms.clear();
            self.selected_bonds.clear();
            self.selected_draw.clear();
            self.dirty = true;
            self.status_msg = "Undo".into();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.doc.clone());
            self.doc = next;
            self.selected_atoms.clear();
            self.selected_bonds.clear();
            self.selected_draw.clear();
            self.dirty = true;
            self.status_msg = "Redo".into();
        }
    }

    fn delete_selection(&mut self) {
        if self.selected_atoms.is_empty()
            && self.selected_bonds.is_empty()
            && self.selected_draw.is_empty()
        {
            return;
        }
        self.push_undo();
        let a_ids: Vec<u64> = self.selected_atoms.iter().copied().collect();
        let b_ids: Vec<u64> = self.selected_bonds.iter().copied().collect();
        let d_ids: Vec<u64> = self.selected_draw.iter().copied().collect();
        let page = self.doc.page_mut();
        page.remove_atoms(&a_ids);
        page.remove_bonds(&b_ids);
        page.draw_objects.retain(|o| !d_ids.contains(&o.id));
        self.selected_atoms.clear();
        self.selected_bonds.clear();
        self.selected_draw.clear();
        self.status_msg = "Deleted selection".into();
    }

    fn active_template(&self) -> Option<&ChemTemplate> {
        self.templates.iter().find(|t| t.id == self.active_template_id)
    }

    fn snap_point(&self, p: Pos2) -> Pos2 {
        if self.snap_grid {
            let g = DEFAULT_GRID_SPACING;
            Pos2::new((p.x / g).round() * g, (p.y / g).round() * g)
        } else {
            p
        }
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        ctx.input(|i| {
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
                let ids: HashSet<u64> = self.doc.page().atoms.iter().map(|a| a.id).collect();
                self.selected_atoms = ids;
                self.status_msg = format!("Selected {} atoms", self.selected_atoms.len());
            } else if ctrl && i.key_pressed(Key::N) {
                self.request_action(PendingAction::NewDocument, ctx);
            } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                self.delete_selection();
            } else if i.key_pressed(Key::F5) {
                self.template_window_open = !self.template_window_open;
            } else if i.key_pressed(Key::F7) {
                self.periodic_table_open = !self.periodic_table_open;
            } else if i.key_pressed(Key::F9) {
                self.push_undo();
                let bl = self.doc.style.bond_length_px();
                let sel = self.selected_atoms.clone();
                clean_structure(self.doc.page_mut(), bl, &sel);
                self.status_msg = "Cleaned structure geometry (F9)".into();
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
                self.selected_draw.clear();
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
        });
    }

    fn handle_screenshot_lifecycle(&mut self, ctx: &Context) {
        let Some(ref path) = self.screenshot_path else {
            return;
        };

        // Check if screenshot image arrived
        let mut received_img: Option<std::sync::Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.raw.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    received_img = Some(image.clone());
                }
            }
        });

        if let Some(img) = received_img {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let [w, h] = img.size;
            let mut rgba = Vec::with_capacity(w * h * 4);
            for px in &img.pixels {
                rgba.extend_from_slice(&px.to_srgba_unmultiplied());
            }
            if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                let _ = buf.save(path);
            }
            self.screenshot_saved = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        self.frame_count += 1;
        // Keep redrawing even when window is unfocused so ~120 frames complete promptly
        ctx.request_repaint();

        if self.frame_count >= 118 && !self.screenshot_requested {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        } else if self.frame_count >= 180 && !self.screenshot_saved {
            // Retry once if GPU readback missed
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            self.frame_count = 130;
        }
    }

    fn draw_menu_bar(&mut self, ctx: &Context) {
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
                        if ui.button("Select All   Ctrl+A").on_hover_text("Select all atoms on the current page").clicked() {
                            self.selected_atoms = self.doc.page().atoms.iter().map(|a| a.id).collect();
                            ui.close_menu();
                        }
                        if ui.button("Delete   Del").on_hover_text("Delete currently selected atoms, bonds, or shapes").clicked() {
                            self.delete_selection();
                            ui.close_menu();
                        }
                        if ui.button("Clear Selection   Esc").on_hover_text("Deselect everything").clicked() {
                            self.selected_atoms.clear();
                            self.selected_bonds.clear();
                            self.selected_draw.clear();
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
                    });

                    ui.menu_button("Tools", |ui| {
                        if ui.button("Clean Structure   F9").clicked() {
                            self.push_undo();
                            let bl = self.doc.style.bond_length_px();
                            let sel = self.selected_atoms.clone();
                            clean_structure(self.doc.page_mut(), bl, &sel);
                            self.status_msg = "Cleaned structure geometry (F9)".into();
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
                        if ui.button("Generate Stereo Descriptors (R/S, Experimental)")
                            .on_hover_text("Compares only the atomic number of direct neighbours. Centres that need the full CIP rules are left without a descriptor.").clicked() {
                            self.push_undo();
                            let found = generate_stereo_descriptors(self.doc.page_mut());
                            self.doc.style.show_stereo_descriptors = true;
                            self.status_msg = format!(
                                "R/S (experimental): {} assigned, {} left undetermined",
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
                        if ui.button("Copy Molecular Formula").clicked() {
                            let p = calculate_properties(self.doc.page(), &self.selected_atoms);
                            ctx.copy_text(p.formula_plain.clone());
                            self.status_msg = format!("Copied formula: {}", p.formula_plain);
                            ui.close_menu();
                        }
                        if ui.button("Copy SMILES").clicked() {
                            let smi = export_smiles(self.doc.page(), &self.selected_atoms);
                            ctx.copy_text(smi.clone());
                            self.status_msg = format!("Copied SMILES: {}{}", smi, self.smiles_stereo_note());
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
                    });
                });
            });
    }

    fn draw_top_toolbars(&mut self, ctx: &Context) {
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
                                ui.add(egui::DragValue::new(&mut self.draw_font_size).range(8.0..=48.0))
                                    .on_hover_text("Text box font size in points");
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

    fn draw_left_atoms_panel(&mut self, ctx: &Context) {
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

    fn draw_right_panels(&mut self, ctx: &Context) {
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

    fn draw_bottom_bars(&mut self, ctx: &Context) {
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
                        self.selected_draw.clear();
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

    fn draw_canvas_and_interact(&mut self, ctx: &Context) {
        let canvas_colors = self.ui_theme.canvas_colors();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(canvas_colors.desk_bg))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                if !self.initialized_view && rect.width() > 50.0 && rect.height() > 50.0 {
                    // Center the 820x560 page inside the central canvas
                    self.pan = Vec2::new(
                        (rect.width() - 820.0 * self.zoom) * 0.5,
                        (rect.height() - 560.0 * self.zoom) * 0.5,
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
                    selected_draw: &self.selected_draw,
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

    fn current_draw_bond_spec(&self) -> (BondOrder, BondStereo) {
        match self.struct_tool {
            StructureTool::UpStereo => (BondOrder::Single, BondStereo::UpWedge),
            StructureTool::DownStereo => (BondOrder::Single, BondStereo::DownHash),
            StructureTool::UndefinedStereo => (BondOrder::Single, BondStereo::UndefinedWavy),
            StructureTool::AromaticBond => (BondOrder::Aromatic, BondStereo::None),
            StructureTool::CoordBond => (BondOrder::Coordinating, BondStereo::None),
            _ => (self.active_bond_order, BondStereo::None),
        }
    }

    fn snap_bond_endpoint(&self, origin: Pos2, raw: Pos2) -> Pos2 {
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

    fn process_canvas_input(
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
            }
        }

        let Some(screen_pos) = response.interact_pointer_pos().or_else(|| response.hover_pos()) else {
            return;
        };
        let world_pos = vt.screen_to_world(screen_pos);

        if self.mode == AppMode::Draw {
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
                                    bd.order = BondOrder::Single;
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
                let shift = ui.input(|i| i.modifiers.shift);
                if clicked {
                    if let Some(aid) = hovered_atom {
                        if !shift {
                            self.selected_atoms.clear();
                            self.selected_bonds.clear();
                        }
                        if self.selected_atoms.contains(&aid) && shift {
                            self.selected_atoms.remove(&aid);
                        } else {
                            // Double-click or shift selects single atom; normal click selects whole fragment if Shift not held?
                            // Selecting single atom on click is standard & precise, and double-click edits!
                            self.selected_atoms.insert(aid);
                        }
                    } else if let Some(bid) = hovered_bond {
                        if !shift {
                            self.selected_atoms.clear();
                            self.selected_bonds.clear();
                        }
                        self.selected_bonds.insert(bid);
                    } else {
                        self.selected_atoms.clear();
                        self.selected_bonds.clear();
                    }
                } else if primary_pressed {
                    if let Some(aid) = hovered_atom {
                        if !self.selected_atoms.contains(&aid) {
                            // Select the whole connected molecule fragment when dragging an unselected atom!
                            let frag = connected_fragments(self.doc.page())
                                .into_iter()
                                .find(|f| f.contains(&aid))
                                .unwrap_or_else(|| vec![aid]);
                            self.selected_atoms = frag.into_iter().collect();
                        }
                        self.push_undo();
                        self.drag = DragState::MovingSelection { last_world: world_pos };
                    } else {
                        self.drag = DragState::BoxSelect {
                            start_screen: screen_pos,
                            cur_screen: screen_pos,
                        };
                    }
                } else if primary_dragged {
                    match &mut self.drag {
                        DragState::MovingSelection { last_world } => {
                            let delta = world_pos - *last_world;
                            *last_world = world_pos;
                            let sel = self.selected_atoms.clone();
                            for a in &mut self.doc.page_mut().atoms {
                                if sel.contains(&a.id) {
                                    a.x += delta.x;
                                    a.y += delta.y;
                                }
                            }
                        }
                        DragState::BoxSelect { cur_screen, .. } => {
                            *cur_screen = screen_pos;
                        }
                        _ => {}
                    }
                } else if primary_stopped {
                    if let DragState::BoxSelect {
                        start_screen,
                        cur_screen,
                    } = std::mem::replace(&mut self.drag, DragState::None)
                    {
                        let r = Rect::from_two_pos(start_screen, cur_screen);
                        if !shift {
                            self.selected_atoms.clear();
                            self.selected_bonds.clear();
                        }
                        for a in &self.doc.page().atoms {
                            let sp = vt.world_to_screen(a.x, a.y);
                            if r.contains(sp) {
                                self.selected_atoms.insert(a.id);
                            }
                        }
                        self.status_msg = format!("Selected {} atom(s)", self.selected_atoms.len());
                    } else {
                        self.drag = DragState::None;
                    }
                }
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
                            self.selected_atoms.clear();
                            for a in &self.doc.page().atoms {
                                let sp = vt.world_to_screen(a.x, a.y);
                                if point_in_polygon(sp, &points) {
                                    self.selected_atoms.insert(a.id);
                                }
                            }
                            self.status_msg = format!("Lasso selected {} atom(s)", self.selected_atoms.len());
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

    fn process_draw_mode_input(
        &mut self,
        primary_pressed: bool,
        primary_dragged: bool,
        primary_stopped: bool,
        clicked: bool,
        world_pos: Pos2,
    ) {
        match self.draw_tool {
            DrawTool::Select => {
                if clicked {
                    self.selected_draw.clear();
                    for obj in self.doc.page().draw_objects.iter().rev() {
                        let r = Rect::from_two_pos(Pos2::new(obj.x1, obj.y1), Pos2::new(obj.x2, obj.y2)).expand(8.0);
                        if r.contains(world_pos) {
                            self.selected_draw.insert(obj.id);
                            break;
                        }
                    }
                } else if primary_pressed {
                    if !self.selected_draw.is_empty() {
                        self.push_undo();
                        self.drag = DragState::MovingSelection { last_world: world_pos };
                    }
                } else if primary_dragged {
                    if let DragState::MovingSelection { last_world } = &mut self.drag {
                        let d = world_pos - *last_world;
                        *last_world = world_pos;
                        let sel = self.selected_draw.clone();
                        for obj in &mut self.doc.page_mut().draw_objects {
                            if sel.contains(&obj.id) {
                                obj.x1 += d.x;
                                obj.y1 += d.y;
                                obj.x2 += d.x;
                                obj.y2 += d.y;
                            }
                        }
                    }
                } else if primary_stopped {
                    self.drag = DragState::None;
                }
            }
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

    fn open_atom_editor(&mut self, atom_id: u64) {
        if let Some(a) = self.doc.page().find_atom(atom_id) {
            self.editing_atom_id = Some(atom_id);
            self.atom_edit_label = a.custom_label.clone().unwrap_or_else(|| a.element.clone());
            self.atom_edit_isotope = a.isotope.map(|v| v.to_string()).unwrap_or_default();
            self.atom_edit_valence = a.explicit_valence.map(|v| v.to_string()).unwrap_or_default();
            self.atom_edit_number = a.atom_number.map(|v| v.to_string()).unwrap_or_default();
        }
    }

    fn draw_modals(&mut self, ctx: &Context) {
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
                                Ok(ids) => {
                                    self.selected_atoms = ids.into_iter().collect();
                                    self.smiles_error = None;
                                    self.status_msg = "Imported structure from SMILES".into();
                                    if smiles_has_stereo(&self.smiles_input) {
                                        self.import_notice = Some(SMILES_STEREO_NOTICE.into());
                                    }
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
                                Ok(ids) => {
                                    self.selected_atoms = ids.into_iter().collect();
                                    self.smiles_error = None;
                                    self.status_msg = "Replaced page from SMILES".into();
                                    if smiles_has_stereo(&self.smiles_input) {
                                        self.import_notice = Some(SMILES_STEREO_NOTICE.into());
                                    }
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
                            self.smiles_error = has_stereochemistry(self.doc.page())
                                .then(|| "The SMILES does not include the stereochemistry drawn on the page.".into());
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
                        &mut self.confirm_on_close,
                        "Confirm before closing window",
                    )
                    .on_hover_text("Ask for confirmation when closing CheMol even if there are no unsaved changes (unsaved changes always prompt)");

                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .button("Document Style Settings...")
                            .on_hover_text("Open journal styles gallery and typographic settings")
                            .clicked()
                        {
                            open_doc_style = true;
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
                            egui::ComboBox::from_id_salt("png_scale_combo")
                                .width(84.0)
                                .selected_text(format!("{}x", self.png_export_scale as i32))
                                .show_ui(ui, |ui| {
                                    for (s, lbl) in [
                                        (1.0_f32, "1x (Std)"),
                                        (2.0_f32, "2x (HD)"),
                                        (3.0_f32, "3x (Print)"),
                                        (4.0_f32, "4x (Ultra)"),
                                    ] {
                                        ui.selectable_value(&mut self.png_export_scale, s, lbl);
                                    }
                                })
                                .response
                                .on_hover_text("Pixel density multiplier for exported PNG image");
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

impl eframe::App for MolSketchApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.handle_close_request(ctx);
        self.sync_theme_visuals(ctx);
        self.sync_window_title(ctx);
        self.handle_shortcuts(ctx);

        self.draw_menu_bar(ctx);
        self.draw_top_toolbars(ctx);
        self.draw_bottom_bars(ctx);
        self.draw_left_atoms_panel(ctx);
        self.draw_right_panels(ctx);
        self.draw_canvas_and_interact(ctx);
        self.draw_modals(ctx);

        self.sync_theme_visuals(ctx);
        self.handle_screenshot_lifecycle(ctx);
    }
}

fn draw_palette_card(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    preview: &ThemePalette,
    selected: bool,
    ui_theme: &ThemePalette,
) -> bool {
    let card_size = Vec2::new(334.0, 78.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());
    let bg = if selected {
        ui_theme.highlight_bg
    } else if resp.hovered() {
        ui_theme.hover_bg
    } else {
        ui_theme.surface
    };
    let border = if selected {
        Stroke::new(1.8_f32, ui_theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.1_f32, ui_theme.focus_ring)
    } else {
        Stroke::new(0.9_f32, ui_theme.border)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(rect, 6.0, border, egui::StrokeKind::Inside);

    // Mini window preview strip on the left
    let mini = Rect::from_min_size(rect.min + Vec2::new(8.0, 9.0), Vec2::new(56.0, 60.0));
    painter.rect_filled(mini, 4.0, preview.desk_bg);
    // Mini top chrome bar
    painter.rect_filled(
        Rect::from_min_size(mini.min, Vec2::new(mini.width(), 12.0)),
        CornerRadius { nw: 4, ne: 4, sw: 0, se: 0 },
        preview.chrome_bg,
    );
    // Mini active tab dot
    painter.rect_filled(
        Rect::from_min_size(mini.min + Vec2::new(4.0, 3.0), Vec2::new(14.0, 6.0)),
        2.0,
        preview.active_tab_bg,
    );
    // Mini sheet inside preview
    let sheet = Rect::from_min_size(mini.min + Vec2::new(7.0, 18.0), Vec2::new(42.0, 35.0));
    painter.rect_filled(sheet, 2.0, preview.surface);
    // Mini hexagon inside preview sheet
    let sc = sheet.center();
    let hex_pts: Vec<Pos2> = (0..6)
        .map(|k| {
            let a = -std::f32::consts::FRAC_PI_2 + (k as f32) * std::f32::consts::TAU / 6.0;
            Pos2::new(sc.x + 10.0 * a.cos(), sc.y + 10.0 * a.sin())
        })
        .collect();
    painter.add(egui::Shape::closed_line(hex_pts, Stroke::new(1.2_f32, preview.on_surface)));
    painter.circle_filled(Pos2::new(sc.x + 10.0, sc.y), 2.2, preview.primary);
    painter.rect_stroke(mini, 4.0, Stroke::new(0.8_f32, preview.border_strong), egui::StrokeKind::Inside);

    // Title & wrapped description (never overflows card bounds)
    let tx = mini.right() + 10.0;
    let text_max_w = (rect.right() - tx - 10.0).max(80.0);
    painter.text(
        Pos2::new(tx, rect.top() + 14.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(12.5),
        ui_theme.on_surface,
    );
    let desc_galley = painter.layout(
        description.to_string(),
        FontId::proportional(10.0),
        ui_theme.on_surface_muted,
        text_max_w,
    );
    painter.galley(
        Pos2::new(tx, rect.top() + 24.0),
        desc_galley,
        ui_theme.on_surface_muted,
    );

    // 7-swatch semantic color strip
    let swatches = [
        preview.surface,
        preview.chrome_bg,
        preview.on_surface,
        preview.primary,
        preview.accent,
        preview.success,
        preview.danger,
    ];
    for (idx, &scol) in swatches.iter().enumerate() {
        let sx = tx + (idx as f32) * 20.0;
        let sw_rect = Rect::from_min_size(Pos2::new(sx, rect.bottom() - 20.0), Vec2::new(16.0, 12.0));
        painter.rect_filled(sw_rect, 2.5, scol);
        painter.rect_stroke(
            sw_rect,
            2.5,
            Stroke::new(0.6_f32, ui_theme.border_strong),
            egui::StrokeKind::Inside,
        );
    }

    if selected {
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.top() + 14.0),
            Align2::RIGHT_CENTER,
            "Active",
            FontId::proportional(10.0),
            ui_theme.primary,
        );
    }

    resp.clicked()
}

fn draw_journal_style_preview_card(
    ui: &mut egui::Ui,
    style: &StructureStyle,
    selected: bool,
    ui_theme: &ThemePalette,
    canvas_colors: &crate::theme::CanvasColors,
) -> bool {
    let card_w = (ui.available_width() - 4.0).clamp(220.0, 276.0).floor();
    let card_size = Vec2::new(card_w, 96.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());

    // Skip expensive molecule construction and painting for cards scrolled out of view
    if !ui.is_rect_visible(rect) {
        return resp.clicked();
    }

    let bg = if selected {
        ui_theme.highlight_bg
    } else if resp.hovered() {
        ui_theme.hover_bg
    } else {
        ui_theme.surface
    };
    let border = if selected {
        Stroke::new(1.5_f32, ui_theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, ui_theme.focus_ring)
    } else {
        Stroke::new(1.0_f32, ui_theme.border)
    };

    let painter = ui.painter();
    painter.rect_filled(rect, 7.0, bg);
    painter.rect_stroke(rect, 7.0, border, egui::StrokeKind::Inside);

    // Header row: Style Name + Active badge
    let header_y = rect.top() + 13.0;
    let max_title_w = card_w - if selected { 62.0 } else { 18.0 };
    let title_text = if style.name.chars().count() > 34 {
        let mut s: String = style.name.chars().take(33).collect();
        s.push('…');
        s
    } else {
        style.name.clone()
    };
    let title_galley = painter.layout(
        title_text,
        FontId::proportional(11.5),
        if selected { ui_theme.heading } else { ui_theme.on_surface },
        max_title_w,
    );
    painter.galley(
        Pos2::new(rect.left() + 9.0, header_y - title_galley.size().y * 0.5),
        title_galley,
        ui_theme.on_surface,
    );

    if selected {
        let badge = Rect::from_min_size(Pos2::new(rect.right() - 50.0, rect.top() + 5.5), Vec2::new(42.0, 15.0));
        painter.rect_filled(badge, 7.5, ui_theme.primary);
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Active",
            FontId::proportional(9.5),
            ui_theme.active_tab_fg,
        );
    }

    // Mini WYSIWYG structure preview sheet using this exact journal style
    let prev_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 8.0, rect.top() + 24.0),
        Pos2::new(rect.right() - 8.0, rect.bottom() - 19.0),
    );
    painter.rect_filled(prev_rect, 4.5, canvas_colors.sheet_bg);
    painter.rect_stroke(
        prev_rect,
        4.5,
        Stroke::new(0.7_f32, ui_theme.border),
        egui::StrokeKind::Inside,
    );
    let sample_page = build_style_preview_molecule(style.bond_length_px());
    render_style_preview(painter, prev_rect, &sample_page, style, canvas_colors, Some(0.42), false);

    // Compact spec caption under the mini preview
    let spec = format!(
        "{:.1} pt bond  ·  {:.2} pt line  ·  {} {:.0} pt",
        style.bond_length_pt,
        style.wireframe_thickness_pt,
        style.atom_font.label(),
        style.atom_font_size_pt,
    );
    painter.text(
        Pos2::new(rect.left() + 9.0, rect.bottom() - 9.5),
        Align2::LEFT_CENTER,
        spec,
        FontId::proportional(9.5),
        ui_theme.on_surface_muted,
    );
    painter.text(
        Pos2::new(rect.right() - 9.0, rect.bottom() - 9.5),
        Align2::RIGHT_CENTER,
        style.color_scheme.label(),
        FontId::proportional(9.5),
        ui_theme.on_surface_muted,
    );

    resp.clicked()
}

fn icon_tool_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    tooltip: &str,
    theme: &ThemePalette,
) -> bool {
    icon_tool_button_sized(ui, icon, active, tooltip, Vec2::new(28.0, 28.0), theme)
}

fn icon_tool_button_sized(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    tooltip: &str,
    size: Vec2,
    theme: &ThemePalette,
) -> bool {
    icon_tool_button_enabled(ui, icon, active, true, tooltip, size, theme)
}

fn icon_tool_button_enabled(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    active: bool,
    enabled: bool,
    tooltip: &str,
    size: Vec2,
    theme: &ThemePalette,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let fill = if !enabled {
        Color32::TRANSPARENT
    } else if active {
        theme.highlight_bg
    } else if resp.hovered() {
        theme.hover_bg
    } else {
        theme.button_bg
    };
    let stroke = if !enabled {
        Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(theme.border.r(), theme.border.g(), theme.border.b(), 120))
    } else if active {
        Stroke::new(1.35_f32, theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, theme.focus_ring)
    } else {
        Stroke::new(0.8_f32, theme.border)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
    if enabled {
        paint_tool_icon(ui.painter(), rect, icon, theme);
    } else {
        let mut muted_theme = *theme;
        muted_theme.on_surface = Color32::from_rgba_unmultiplied(
            theme.on_surface_muted.r(),
            theme.on_surface_muted.g(),
            theme.on_surface_muted.b(),
            120,
        );
        muted_theme.primary = muted_theme.on_surface;
        muted_theme.accent = muted_theme.on_surface;
        paint_tool_icon(ui.painter(), rect, icon, &muted_theme);
    }
    resp.on_hover_text(tooltip).clicked() && enabled
}

fn icon_label_button(
    ui: &mut egui::Ui,
    icon: ToolIcon,
    label: &str,
    active: bool,
    tooltip: &str,
    theme: &ThemePalette,
) -> bool {
    let font = FontId::proportional(11.5);
    let text_w = ui.painter().layout_no_wrap(label.to_string(), font.clone(), theme.on_surface).size().x;
    let size = Vec2::new((26.0 + text_w + 8.0).max(52.0), 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if active {
        theme.highlight_bg
    } else if resp.hovered() {
        theme.hover_bg
    } else {
        theme.button_bg
    };
    let stroke = if active {
        Stroke::new(1.3_f32, theme.focus_ring)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, theme.focus_ring)
    } else {
        Stroke::new(0.8_f32, theme.border)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(rect, 6.0, stroke, egui::StrokeKind::Inside);
    let ic_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 5.0, rect.center().y - 8.5),
        Vec2::splat(17.0),
    );
    paint_tool_icon(ui.painter(), ic_rect, icon, theme);
    ui.painter().text(
        Pos2::new(ic_rect.right() + 4.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        if active { theme.heading } else { theme.on_surface },
    );
    resp.on_hover_text(tooltip).clicked()
}

fn prop_grid(ui: &mut egui::Ui, id: &str, rows: &[(&str, String)], theme: &ThemePalette) {
    egui::Grid::new(id)
        .num_columns(2)
        .spacing(Vec2::new(8.0, 2.0))
        .show(ui, |ui| {
            for (k, v) in rows {
                ui.label(egui::RichText::new(*k).size(11.0).color(theme.on_surface_muted));
                ui.label(egui::RichText::new(v).size(11.0).strong().color(theme.on_surface));
                ui.end_row();
            }
        });
}

fn paint_template_preview(
    painter: &egui::Painter,
    rect: Rect,
    tpl: &ChemTemplate,
    theme: &ThemePalette,
) {
    if tpl.atoms.is_empty() {
        return;
    }
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for a in &tpl.atoms {
        min_x = min_x.min(a.x);
        max_x = max_x.max(a.x);
        min_y = min_y.min(a.y);
        max_y = max_y.max(a.y);
    }
    let span_x = (max_x - min_x).max(0.8);
    let span_y = (max_y - min_y).max(0.8);
    let scale = (rect.width() / span_x).min(rect.height() / span_y) * 0.82;
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;
    let map = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.center().x + (x - cx) * scale,
            rect.center().y + (y - cy) * scale,
        )
    };
    let s = Stroke::new(1.3_f32, theme.on_surface);
    for bd in &tpl.bonds {
        let p1 = map(tpl.atoms[bd.a].x, tpl.atoms[bd.a].y);
        let p2 = map(tpl.atoms[bd.b].x, tpl.atoms[bd.b].y);
        match bd.order {
            BondOrder::Double => {
                let d = (p2 - p1).normalized();
                let n = Vec2::new(-d.y, d.x) * 1.8;
                painter.line_segment([p1 + n, p2 + n], s);
                painter.line_segment([p1 - n, p2 - n], s);
            }
            BondOrder::Triple => {
                let d = (p2 - p1).normalized();
                let n = Vec2::new(-d.y, d.x) * 2.2;
                painter.line_segment([p1, p2], s);
                painter.line_segment([p1 + n, p2 + n], s);
                painter.line_segment([p1 - n, p2 - n], s);
            }
            _ => {
                painter.line_segment([p1, p2], s);
            }
        }
    }
    for a in &tpl.atoms {
        if a.element != "C" {
            let p = map(a.x, a.y);
            let col = lookup_element(a.element)
                .map(|e| e.color_for_bg(theme.is_dark, theme.on_surface))
                .unwrap_or(theme.on_surface);
            painter.circle_filled(p, 5.0, theme.surface);
            painter.text(p, Align2::CENTER_CENTER, a.element, FontId::proportional(9.5), col);
        }
    }
}

fn point_in_polygon(p: Pos2, poly: &[Pos2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        if ((pi.y > p.y) != (pj.y > p.y))
            && (p.x < (pj.x - pi.x) * (p.y - pi.y) / ((pj.y - pi.y) + 1e-6) + pi.x)
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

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
            draw_font_size: 16.0,
            selected_atoms: HashSet::new(),
            selected_bonds: HashSet::new(),
            selected_draw: HashSet::new(),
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
            style_draft: initial_style,
            style_preset_selection: initial_style_name,
            style_preview_use_current_page: false,
            style_preview_true_scale: true,
            user_styles: Vec::new(),
            rescale_on_style_apply: true,
            save_style_dialog_open: false,
            save_style_name_input: "My Journal Style".into(),
            prefs_dialog_open: false,
            theme_dialog_open: false,
            guidelines_dialog_open: false,
            help_dialog_open: false,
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
            png_export_scale: 2.0,
            current_file_path: None,
            dirty: false,
            load_demo_on_startup: false,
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
        let smi_pages = import_smiles_file(&smi, 410.0, 275.0, style.bond_length_px()).expect("SMI import");
        assert_eq!(smi_pages.len(), 1);
        assert!(!smi_pages[0].atoms.is_empty());

        // XYZ round-trip with automatic bond perception
        let xyz = export_xyz(&doc.pages[0], &style);
        let mut xyz_page = Page::new("XYZ");
        let xyz_ids = import_xyz(&mut xyz_page, &xyz, 410.0, 275.0, style.bond_length_px()).expect("XYZ import");
        assert_eq!(xyz_ids.len(), doc.pages[0].atoms.len());
        assert!(!xyz_page.bonds.is_empty());

        // PNG export produces valid PNG header
        let png_bytes = export_png(&doc.pages[0], &style, 2.0).expect("PNG export");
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
}
