mod canvas_input;
mod commands;
mod file_ops;
mod menu_bar;
mod modals;
mod panels;
#[cfg(test)]
mod tests;
mod widgets;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke,
    TopBottomPanel, Vec2, ViewportCommand,
};

use crate::aromaticity::set_aromaticity;
use crate::chemistry::{
    add_explicit_hydrogens, align_bond_axis, auto_renumber, best_sprout_angle, build_caffeine_demo,
    calculate_properties, clear_numbering, connected_fragments, flip_atoms,
    flip_on_bond, optimize_3d, remove_explicit_hydrogens, rotate_2d,
    rotate_3d, scale_2d, toggle_tautomer, MolecularProperties,
};
use crate::data_loss::{lost_content, InterchangeFormat};
use crate::elements::{lookup_element, ELEMENTS, QUICK_ELEMENTS};
use crate::export::{export_pdf, export_png, export_svg, render_image, PngOptions};
use crate::formats::{
    export_mol_v2000, export_sdf, export_smiles, export_smiles_file, export_xyz, import_mol_v2000, import_sdf, import_smiles, import_smiles_file, import_xyz, SmilesImport,
};
use crate::isotopes::Peak;
use crate::model::{
    AppMode, ArrowKind, AtomFontType, BondOrder, BondStereo, CanvasSize, CarbonLabelMode,
    ColorScheme, DisplayPreferences, Document, DocumentUnit, DrawKind, DrawObject, HydrogenPos,
    ImplicitHMode, NumberingStyle, Page, PolymerBracket, RadicalKind,
    ReactionArrow, ReactionPlus, StructureStyle, BOND_ANGLE_SNAP_DEG, CHARGE_MAX, CHARGE_MIN,
    DEFAULT_GRID_SPACING, ISOTOPE_MAX, ISOTOPE_MIN, PT_TO_PX, PUBLISHER_GUIDELINES, VALENCE_MAX,
    VALENCE_MIN,
};
use crate::render::{
    build_style_preview_molecule, paint_tool_icon, render_canvas, render_style_preview,
    RenderOverlay, ToolIcon, ViewTransform,
};
use crate::recovery::{self, Recovery, Snapshot};
use crate::selection::{self, Selection};
use crate::storage::write_atomic;
use crate::templates::{
    attach_template_to_atom, build_template_library, fuse_template_on_bond, place_template_free,
    ChemTemplate, TemplateCategory, QUICK_TEMPLATE_IDS,
};
use crate::theme::{
    hex_color, DarkPalette, LightPalette, PaletteGroup, ThemePalette, UiThemeConfig, UiThemeMode,
};
use crate::ui::about;
use crate::ui::recovery_prompt::{recovery_dialog, RecoveryChoice};
use crate::ui::save_prompts::{loss_dialog, notice_dialog, LossChoice};
use crate::ui::validation::validation_window;
use crate::validate::{check, Issue};

use widgets::*;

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
    selected_objects: HashSet<u64>,
    /// Last copied content and the text put on the system clipboard with it.
    copied: Option<(Page, String)>,
    /// Pastes of the same content so far, to shift each one.
    paste_count: u32,
    /// What the pointer is over on the canvas, for single-key shortcuts.
    hovered_atom: Option<u64>,
    hovered_bond: Option<u64>,
    pointer_world: Option<Pos2>,
    canvas_center: Pos2,
    /// Results for the current structure and selection, kept until either changes.
    derived: Option<Derived>,
    /// State of each page when its stereodescriptors were last worked out.
    labelled_pages: Vec<u64>,
    validation_open: bool,
    iupac_dialog_open: bool,
    iupac_outcome: Option<Result<crate::nomenclature::IupacResult, crate::nomenclature::NomenclatureError>>,
    recovery: Option<Recovery>,
    /// Unsaved work left by an earlier unexpected exit.
    leftover_copies: Vec<PathBuf>,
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
    global_default_style: StructureStyle,
    global_default_canvas_size: CanvasSize,
    rescale_on_style_apply: bool,
    save_style_dialog_open: bool,
    save_style_name_input: String,
    canvas_size_dialog_open: bool,
    canvas_size_draft: CanvasSize,
    canvas_size_unit: DocumentUnit,
    prefs_dialog_open: bool,
    theme_dialog_open: bool,
    guidelines_dialog_open: bool,
    help_dialog_open: bool,
    about_open: bool,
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
    png_options: PngOptions,

    // Document persistence, preferences, and close confirmations
    current_file_path: Option<PathBuf>,
    dirty: bool,
    load_demo_on_startup: bool,
    show_splash_on_startup: bool,
    splash_until: Option<std::time::Instant>,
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
    Pdf,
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
        SaveLoadFormat::Pdf,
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
            SaveLoadFormat::Pdf => "PDF Vector Document, All Pages (.pdf)",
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
            SaveLoadFormat::Pdf => "pdf",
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
            SaveLoadFormat::Pdf => "structure.pdf",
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
        } else if low.ends_with(".pdf") {
            SaveLoadFormat::Pdf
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
            SaveLoadFormat::Pdf => low.ends_with(".pdf"),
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

/// Warning for stereochemistry that was written in a SMILES but is not in the drawing.
fn lost_stereo_notice(count: usize) -> Option<String> {
    (count > 0).then(|| {
        format!(
            "{count} stereo element(s) of the SMILES could not be drawn. \
             Check the stereocentres and double bonds before using the structure."
        )
    })
}

/// Values that are too slow to work out on every frame.
#[derive(Clone)]
struct Derived {
    key: u64,
    selection: HashSet<u64>,
    properties: MolecularProperties,
    smiles: String,
    issues: Option<Vec<Issue>>,
}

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
        doc.canvas_size = prefs.default_canvas_size;
        // Start blank by default; optionally load the Caffeine demo only if enabled in Preferences
        if prefs.load_demo_on_startup {
            let (cw, ch) = doc.canvas_size.world_size();
            doc.pages[0] = build_caffeine_demo(cw * 0.5, ch * 0.49);
        }

        let templates = build_template_library();
        let initial_style_name = doc.style.name.clone();
        let initial_style = doc.style.clone();
        let default_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        // Automated screenshots must not leave or offer recovery copies
        let recovery_dir = Self::prefs_file_path().with_file_name("recovery");
        let (recovery, leftover_copies) = if screenshot_path.is_some() {
            (None, Vec::new())
        } else {
            (Recovery::start(&recovery_dir).ok(), recovery::leftovers(&recovery_dir))
        };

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
            recovery,
            leftover_copies,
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
            global_default_style: prefs.default_style,
            global_default_canvas_size: prefs.default_canvas_size,
            rescale_on_style_apply: true,
            save_style_dialog_open: false,
            save_style_name_input: "My Journal Style".into(),
            canvas_size_dialog_open: false,
            canvas_size_draft: prefs.default_canvas_size,
            canvas_size_unit: DocumentUnit::Cm,
            prefs_dialog_open: false,
            theme_dialog_open: open_theme_picker,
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
            file_browser_dir: default_dir,
            file_dialog_error: None,
            png_options: PngOptions::default(),
            current_file_path: None,
            dirty: false,
            load_demo_on_startup: prefs.load_demo_on_startup,
            show_splash_on_startup: prefs.show_splash_on_startup,
            splash_until: if prefs.show_splash_on_startup {
                Some(std::time::Instant::now() + std::time::Duration::from_millis(2500))
            } else {
                None
            },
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

    #[cfg(test)]
    fn prefs_file_path() -> PathBuf {
        // Tests must not touch the preferences of whoever runs them, nor each other's
        let test = std::thread::current().name().unwrap_or("main").replace("::", "-");
        std::env::temp_dir().join("chemol-test-prefs").join(test).join("display_prefs.json")
    }

    #[cfg(not(test))]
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
            default_style: self.global_default_style.clone(),
            default_canvas_size: self.global_default_canvas_size,
            user_styles: self.user_styles.clone(),
            show_grid: self.show_grid,
            snap_grid: self.snap_grid,
            ball_and_stick_3d: self.ball_and_stick_3d,
            show_props_panel: self.show_props_panel,
            ui_theme: self.ui_theme.clone(),
            load_demo_on_startup: self.load_demo_on_startup,
            show_splash_on_startup: self.show_splash_on_startup,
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
        // Automated screenshots leave the preferences alone
        if self.screenshot_path.is_some() {
            return;
        }
        // Opening a file must not turn its style into the default for new documents
        let prefs = DisplayPreferences {
            default_style: self.global_default_style.clone(),
            default_canvas_size: self.global_default_canvas_size,
            user_styles: self.user_styles.clone(),
            show_grid: self.show_grid,
            snap_grid: self.snap_grid,
            ball_and_stick_3d: self.ball_and_stick_3d,
            show_props_panel: self.show_props_panel,
            ui_theme: self.ui_theme.clone(),
            load_demo_on_startup: self.load_demo_on_startup,
            show_splash_on_startup: self.show_splash_on_startup,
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

}

impl eframe::App for MolSketchApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.handle_close_request(ctx);
        self.sync_theme_visuals(ctx);
        self.sync_window_title(ctx);
        self.handle_shortcuts(ctx);
        self.refresh_descriptors();

        self.draw_menu_bar(ctx);
        self.draw_top_toolbars(ctx);
        self.draw_bottom_bars(ctx);
        self.draw_left_atoms_panel(ctx);
        self.draw_right_panels(ctx);
        self.draw_canvas_and_interact(ctx);
        self.draw_modals(ctx);
        self.draw_splash_banner(ctx);

        self.sync_theme_visuals(ctx);
        self.handle_screenshot_lifecycle(ctx);
        self.update_recovery(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(recovery) = self.recovery.take() {
            recovery.finish();
        }
    }
}
