use serde::{Deserialize, Serialize};

pub const DEFAULT_BOND_LENGTH: f32 = 46.0;
pub const BOND_ANGLE_SNAP_DEG: f32 = 30.0;
pub const DOUBLE_BOND_SPACING: f32 = 6.5;
pub const BOND_LINE_WIDTH: f32 = 2.0;
/// Default atom label font size in pt
pub const DEFAULT_ATOM_FONT_SIZE_PT: f32 = 10.0;
pub const DEFAULT_GRID_SPACING: f32 = 23.0;

pub const VALENCE_MIN: u8 = 0;
pub const VALENCE_MAX: u8 = 8;
pub const CHARGE_MIN: i8 = -8;
pub const CHARGE_MAX: i8 = 8;
pub const ISOTOPE_MIN: u16 = 1;
pub const ISOTOPE_MAX: u16 = 999;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppMode {
    Structure,
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BondOrder {
    Single,
    Double,
    Triple,
    Aromatic,
    Coordinating,
}

impl BondOrder {
    pub fn valence_contribution(self) -> f32 {
        match self {
            Self::Single => 1.0,
            Self::Double => 2.0,
            Self::Triple => 3.0,
            Self::Aromatic => 1.5,
            Self::Coordinating => 0.0,
        }
    }

    pub fn next_cycle(self) -> Self {
        match self {
            Self::Single => Self::Double,
            Self::Double => Self::Triple,
            Self::Triple => Self::Single,
            Self::Aromatic => Self::Single,
            Self::Coordinating => Self::Single,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BondStereo {
    None,
    UpWedge,
    DownHash,
    UndefinedWavy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoubleBondAlign {
    Auto,
    Symmetric,
    AsymmLeft,
    AsymmRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HydrogenPos {
    Auto,
    Right,
    Left,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RadicalKind {
    None,
    Monoradical,
    SingletBiradical,
    TripletBiradical,
    RadicalCation,
    RadicalAnion,
}

impl RadicalKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Monoradical => "Monoradical (•)",
            Self::SingletBiradical => "Singlet Biradical (:)",
            Self::TripletBiradical => "Triplet Biradical (••)",
            Self::RadicalCation => "Radical Cation (•+)",
            Self::RadicalAnion => "Radical Anion (•-)",
        }
    }

    pub fn electron_count(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Monoradical | Self::RadicalCation | Self::RadicalAnion => 1,
            Self::SingletBiradical | Self::TripletBiradical => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumberingStyle {
    Arabic,      // 1, 2, 3...
    RomanUpper,  // I, II, III...
    RomanLower,  // i, ii, iii...
    AlphaUpper,  // A, B, C...
    AlphaLower,  // a, b, c...
}

impl NumberingStyle {
    pub fn format(self, n: u32) -> String {
        match self {
            Self::Arabic => n.to_string(),
            Self::RomanUpper => to_roman(n),
            Self::RomanLower => to_roman(n).to_lowercase(),
            Self::AlphaUpper => to_alpha(n),
            Self::AlphaLower => to_alpha(n).to_lowercase(),
        }
    }
}

fn to_roman(mut n: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let table = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"),
        (100, "C"), (90, "XC"), (50, "L"), (40, "XL"),
        (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut s = String::new();
    for (v, sym) in table {
        while n >= v {
            s.push_str(sym);
            n -= v;
        }
    }
    s
}

fn to_alpha(n: u32) -> String {
    if n == 0 {
        return "A".into();
    }
    let idx = ((n - 1) % 26) as u8;
    let rep = ((n - 1) / 26) as usize;
    let ch = (b'A' + idx) as char;
    if rep == 0 {
        ch.to_string()
    } else {
        format!("{}{}", ch, rep)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Atom {
    pub id: u64,
    pub element: String,
    pub custom_label: Option<String>,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub charge: i8,
    pub isotope: Option<u16>,
    pub explicit_valence: Option<u8>,
    /// Implicit hydrogen count declared by an imported file. Cleared when the atom is edited.
    #[serde(default)]
    pub explicit_h: Option<u8>,
    pub radical: RadicalKind,
    pub h_pos: HydrogenPos,
    pub atom_number: Option<u32>,
    pub map_number: Option<u32>,
    pub stereo_descriptor: Option<String>,
    pub color_override: Option<[u8; 3]>,
}

impl Atom {
    pub fn new(id: u64, element: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            id,
            element: element.into(),
            custom_label: None,
            x,
            y,
            z: 0.0,
            charge: 0,
            isotope: None,
            explicit_valence: None,
            explicit_h: None,
            radical: RadicalKind::None,
            h_pos: HydrogenPos::Auto,
            atom_number: None,
            map_number: None,
            stereo_descriptor: None,
            color_override: None,
        }
    }

    // These setters drop a declared hydrogen count that no longer applies after the edit.

    pub fn set_element(&mut self, element: &str) {
        if self.element != element {
            self.element = element.into();
            self.explicit_h = None;
        }
    }

    pub fn set_charge(&mut self, charge: i8) {
        if self.charge != charge {
            self.charge = charge;
            self.explicit_h = None;
        }
    }

    pub fn set_radical(&mut self, radical: RadicalKind) {
        if self.radical != radical {
            self.radical = radical;
            self.explicit_h = None;
        }
    }

    pub fn set_explicit_valence(&mut self, valence: Option<u8>) {
        if self.explicit_valence != valence {
            self.explicit_valence = valence;
            self.explicit_h = None;
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bond {
    pub id: u64,
    pub a: u64,
    pub b: u64,
    pub order: BondOrder,
    pub stereo: BondStereo,
    pub align: DoubleBondAlign,
    pub color_override: Option<[u8; 3]>,
    /// E or Z, shown next to the bond.
    #[serde(default)]
    pub stereo_descriptor: Option<String>,
}

impl BondStereo {
    /// The same mark after turning the drawing over.
    pub fn turned_over(self) -> Self {
        match self {
            Self::UpWedge => Self::DownHash,
            Self::DownHash => Self::UpWedge,
            other => other,
        }
    }
}

impl Bond {
    pub fn new(id: u64, a: u64, b: u64, order: BondOrder) -> Self {
        Self {
            id,
            a,
            b,
            order,
            stereo: BondStereo::None,
            align: DoubleBondAlign::Auto,
            color_override: None,
            stereo_descriptor: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArrowKind {
    Forward,
    Equilibrium,
    Resonance,
    Retrosynthesis,
}

impl ArrowKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "Forward (→)",
            Self::Equilibrium => "Equilibrium (⇌)",
            Self::Resonance => "Resonance (↔)",
            Self::Retrosynthesis => "Retrosynthesis (⇒)",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReactionArrow {
    pub id: u64,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub kind: ArrowKind,
    pub above_text: String,
    pub below_text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReactionPlus {
    pub id: u64,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PolymerBracket {
    pub id: u64,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub subscript: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawKind {
    Line,
    Arrow,
    Rectangle,
    RoundedRect,
    Ellipse,
    Text,
    BracketBox,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrawObject {
    pub id: u64,
    pub kind: DrawKind,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub stroke: [u8; 4],
    pub fill: Option<[u8; 4]>,
    pub stroke_width: f32,
    pub text: String,
    pub font_size: f32,
}

pub const PT_TO_PX: f32 = 3.0;
pub const PT_PER_INCH: f32 = 72.0;
pub const PT_PER_CM: f32 = 72.0 / 2.54;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentUnit {
    Pt,
    Cm,
    Inch,
    BondLenPct,
}

impl DocumentUnit {
    pub const ALL: &'static [DocumentUnit] = &[
        Self::Pt,
        Self::Cm,
        Self::Inch,
        Self::BondLenPct,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pt => "pt",
            Self::Cm => "cm",
            Self::Inch => "inch",
            Self::BondLenPct => "bl%",
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub fn from_pt(self, pt: f32, bond_len_pt: f32) -> f32 {
        match self {
            Self::Pt => pt,
            Self::Cm => pt / PT_PER_CM,
            Self::Inch => pt / PT_PER_INCH,
            Self::BondLenPct => {
                if bond_len_pt > 1e-4 {
                    (pt / bond_len_pt) * 100.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn to_pt(self, val: f32, bond_len_pt: f32) -> f32 {
        match self {
            Self::Pt => val,
            Self::Cm => val * PT_PER_CM,
            Self::Inch => val * PT_PER_INCH,
            Self::BondLenPct => (val / 100.0) * bond_len_pt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AtomFontType {
    Arial,
    Helvetica,
    TimesNewRoman,
    CourierNew,
}

impl AtomFontType {
    pub const ALL: &'static [AtomFontType] = &[
        Self::Arial,
        Self::Helvetica,
        Self::TimesNewRoman,
        Self::CourierNew,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Arial => "Arial",
            Self::Helvetica => "Helvetica",
            Self::TimesNewRoman => "Times New Roman",
            Self::CourierNew => "Courier New",
        }
    }

    pub fn svg_family(self) -> &'static str {
        match self {
            Self::Arial => "Arial, Helvetica, sans-serif",
            Self::Helvetica => "Helvetica, Arial, sans-serif",
            Self::TimesNewRoman => "'Times New Roman', Times, serif",
            Self::CourierNew => "'Courier New', Courier, monospace",
        }
    }

    pub fn is_monospace(self) -> bool {
        matches!(self, Self::CourierNew)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorScheme {
    Monochrome,
    Cpk,
    Shapely,
}

impl ColorScheme {
    pub const ALL: &'static [ColorScheme] = &[Self::Monochrome, Self::Cpk, Self::Shapely];

    pub fn label(self) -> &'static str {
        match self {
            Self::Monochrome => "Monochrome",
            Self::Cpk => "CPK",
            Self::Shapely => "Shapely (Purple)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImplicitHMode {
    Off,
    Hetero,
    HeteroAndTerminal,
    All,
}

impl ImplicitHMode {
    pub const ALL: &'static [ImplicitHMode] = &[
        Self::Off,
        Self::Hetero,
        Self::HeteroAndTerminal,
        Self::All,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Hetero => "Hetero",
            Self::HeteroAndTerminal => "Hetero & Terminal",
            Self::All => "All",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarbonLabelMode {
    Off,
    Terminal,
    All,
}

impl CarbonLabelMode {
    pub const ALL: &'static [CarbonLabelMode] = &[Self::Off, Self::Terminal, Self::All];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off (Skeletal)",
            Self::Terminal => "Terminal Carbons",
            Self::All => "All Carbons",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PublisherGuideline {
    pub publisher: &'static str,
    pub figure_files: &'static str,
    pub bitmap_resolution: &'static str,
    pub column_widths: &'static str,
    pub min_text_and_lines: &'static str,
    pub structure_style: &'static str,
}

pub const PUBLISHER_GUIDELINES: &[PublisherGuideline] = &[
    PublisherGuideline {
        publisher: "ACS",
        figure_files: "TIFF, PDF or EPS",
        bitmap_resolution: "1200 dpi line art, 600 dpi greyscale, 300 dpi colour",
        column_widths: "Single: up to 3.33 in (8.5 cm); Double: 4.17 to 7 in (10.6 to 17.8 cm)",
        min_text_and_lines: "4.5 pt text, 0.5 pt lines",
        structure_style: "Any program such as ChemDraw",
    },
    PublisherGuideline {
        publisher: "RSC (Chemical Science)",
        figure_files: "TIFF; EPS and PDF are converted to TIFF",
        bitmap_resolution: "600 dpi or more",
        column_widths: "Single: 8.3 cm; Double: 17.1 cm",
        min_text_and_lines: "7 pt labels",
        structure_style: "12.2 pt bonds, 0.5 pt lines, 7 pt Arial",
    },
    PublisherGuideline {
        publisher: "Elsevier",
        figure_files: "EPS for vector art, TIFF for bitmaps, Office files",
        bitmap_resolution: "1000 dpi line art (1200 dpi fine), 500 dpi combo, 300 dpi photos",
        column_widths: "Single: 90 mm; Double: 190 mm",
        min_text_and_lines: "7 pt text (6 pt subscripts), 0.10 to 1.5 pt lines",
        structure_style: "None specified",
    },
    PublisherGuideline {
        publisher: "Wiley; Angewandte Chemie",
        figure_files: "PDF preferred for line art; TIFF, JPG or PNG for images",
        bitmap_resolution: "600 dpi line art, 300 dpi images",
        column_widths: "Single: 8.4 cm; Double: 17.8 cm (Angewandte)",
        min_text_and_lines: "Arial or similar, 1.5 to 2 mm tall (Angewandte)",
        structure_style: "Journal template; structures supplied as CDX (Angewandte)",
    },
    PublisherGuideline {
        publisher: "Nature",
        figure_files: "Vector AI, EPS or PDF; line art must not be rasterized",
        bitmap_resolution: "300 dpi minimum for photos",
        column_widths: "Single: 89 mm; Double: 183 mm",
        min_text_and_lines: "5 to 7 pt text, 0.25 to 1 pt lines",
        structure_style: "0.381 cm bonds, 0.021 cm lines, 6 pt labels, supplied as CDX",
    },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StructureStyle {
    pub name: String,
    pub atom_font: AtomFontType,
    pub atom_font_size_pt: f32,
    pub document_unit: DocumentUnit,
    /// Canonical typographic drawing measurements in points (pt)
    pub bond_length_pt: f32,
    pub wireframe_thickness_pt: f32,
    pub bold_bond_width_pt: f32,
    pub bond_spacing_pt: f32,
    pub hash_spacing_pt: f32,
    pub margin_pt: f32,

    /// Display & annotation toggles
    pub color_scheme: ColorScheme,
    pub implicit_h_mode: ImplicitHMode,
    pub carbon_label_mode: CarbonLabelMode,
    pub error_highlighting: bool,
    pub show_aromatic_circles: bool,
    pub show_atom_numbers: bool,
    pub show_stereo_descriptors: bool,
    pub numbering_style: NumberingStyle,
    pub fixed_bond_angle: bool,
    pub fixed_bond_length: bool,
}

impl Default for StructureStyle {
    fn default() -> Self {
        Self::default_style()
    }
}

impl StructureStyle {
    /// Canvas world-space bond length in pixels at 100% zoom
    pub fn bond_length_px(&self) -> f32 {
        (self.bond_length_pt * PT_TO_PX).clamp(20.0, 120.0)
    }

    pub fn wireframe_width_px(&self) -> f32 {
        (self.wireframe_thickness_pt * PT_TO_PX).clamp(0.8, 8.0)
    }

    pub fn bold_width_px(&self) -> f32 {
        (self.bold_bond_width_pt * PT_TO_PX).clamp(2.0, 16.0)
    }

    /// The end of wedge bonds is 1.5 times the bold bond width.
    pub fn wedge_end_half_width_px(&self) -> f32 {
        self.bold_width_px() * 1.5 * 0.5
    }

    pub fn double_bond_spacing_px(&self) -> f32 {
        (self.bond_spacing_pt * PT_TO_PX).clamp(2.5, 22.0)
    }

    pub fn hash_spacing_px(&self) -> f32 {
        (self.hash_spacing_pt * PT_TO_PX).clamp(2.0, 24.0)
    }

    pub fn font_size_px(&self) -> f32 {
        (self.atom_font_size_pt * PT_TO_PX).clamp(12.0, 144.0)
    }

    pub fn margin_px(&self) -> f32 {
        (self.margin_pt * PT_TO_PX).clamp(6.0, 160.0)
    }

    pub fn guideline(&self) -> Option<&'static PublisherGuideline> {
        match self.name.as_str() {
            "ACS" => Some(&PUBLISHER_GUIDELINES[0]),
            "Royal Society of Chemistry" => Some(&PUBLISHER_GUIDELINES[1]),
            "Elsevier" => Some(&PUBLISHER_GUIDELINES[2]),
            "Angewandte Chemie International Edition" => Some(&PUBLISHER_GUIDELINES[3]),
            "Nature" => Some(&PUBLISHER_GUIDELINES[4]),
            _ => None,
        }
    }

    pub fn default_style() -> Self {
        Self {
            name: "Default (Standard)".into(),
            atom_font: AtomFontType::Arial,
            atom_font_size_pt: DEFAULT_ATOM_FONT_SIZE_PT,
            document_unit: DocumentUnit::Pt,
            bond_length_pt: DEFAULT_BOND_LENGTH / PT_TO_PX, // 15.33 pt -> 46 px
            wireframe_thickness_pt: BOND_LINE_WIDTH / PT_TO_PX, // 0.67 pt -> 2.0 px
            bold_bond_width_pt: 2.2, // wedge end = 1.5 * 2.2 = 3.3 pt
            bond_spacing_pt: DOUBLE_BOND_SPACING / PT_TO_PX, // 2.17 pt (~14% bl)
            hash_spacing_pt: 2.0,
            margin_pt: 12.0,
            color_scheme: ColorScheme::Cpk,
            implicit_h_mode: ImplicitHMode::HeteroAndTerminal,
            carbon_label_mode: CarbonLabelMode::Terminal,
            error_highlighting: true,
            show_aromatic_circles: false,
            show_atom_numbers: false,
            show_stereo_descriptors: false,
            numbering_style: NumberingStyle::Arabic,
            fixed_bond_angle: true,
            fixed_bond_length: true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn make_journal(
        name: &str,
        font: AtomFontType,
        font_pt: f32,
        bond_pt: f32,
        wire_pt: f32,
        bold_pt: f32,
        spacing_pct: f32,
        hash_pt: f32,
        margin_pt: f32,
        unit: DocumentUnit,
        scheme: ColorScheme,
        aromatic_circles: bool,
    ) -> Self {
        Self {
            name: name.into(),
            atom_font: font,
            atom_font_size_pt: font_pt,
            document_unit: unit,
            bond_length_pt: bond_pt,
            wireframe_thickness_pt: wire_pt,
            bold_bond_width_pt: bold_pt,
            bond_spacing_pt: bond_pt * (spacing_pct / 100.0),
            hash_spacing_pt: hash_pt,
            margin_pt,
            color_scheme: scheme,
            implicit_h_mode: ImplicitHMode::Hetero,
            carbon_label_mode: CarbonLabelMode::Off,
            error_highlighting: true,
            show_aromatic_circles: aromatic_circles,
            show_atom_numbers: false,
            show_stereo_descriptors: false,
            numbering_style: NumberingStyle::Arabic,
            fixed_bond_angle: true,
            fixed_bond_length: true,
        }
    }

    /// Complete built-in journal style presets (MarvinSketch list + Nature guideline).
    pub fn builtin_presets() -> Vec<StructureStyle> {
        vec![
            Self::default_style(),
            Self::make_journal(
                "ACS",
                AtomFontType::Arial,
                10.0,
                14.4,
                0.6,
                2.0,
                18.0,
                2.5,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Advanced Synthesis & Catalysis",
                AtomFontType::Helvetica,
                9.0,
                14.4,
                0.6,
                2.0,
                16.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Angewandte Chemie International Edition",
                AtomFontType::Arial,
                7.0,
                14.4,
                0.6,
                1.8,
                16.0,
                2.0,
                10.0,
                DocumentUnit::Cm,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Elsevier",
                AtomFontType::Arial,
                7.0,
                14.4,
                0.6,
                1.8,
                18.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "European Journal of Organic Chemistry",
                AtomFontType::Arial,
                8.0,
                14.4,
                0.6,
                1.8,
                16.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Helvetica Chimica Acta",
                AtomFontType::Helvetica,
                9.0,
                14.2,
                0.6,
                1.8,
                18.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Nature",
                AtomFontType::Arial,
                6.0,
                0.381 * PT_PER_CM, // 0.381 cm = 10.80 pt
                0.021 * PT_PER_CM, // 0.021 cm = 0.595 pt
                1.6,
                16.0,
                1.8,
                8.0,
                DocumentUnit::Cm,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Royal Society of Chemistry",
                AtomFontType::Arial,
                7.0,
                12.2,
                0.5,
                1.6,
                16.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Small",
                AtomFontType::Arial,
                7.0,
                10.0,
                0.5,
                1.5,
                15.0,
                1.5,
                6.0,
                DocumentUnit::Pt,
                ColorScheme::Cpk,
                false,
            ),
            Self::make_journal(
                "Synlett",
                AtomFontType::Arial,
                8.0,
                13.0,
                0.6,
                1.8,
                18.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Synthesis",
                AtomFontType::Arial,
                8.5,
                13.5,
                0.6,
                1.8,
                18.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
            Self::make_journal(
                "Tetrahedron",
                AtomFontType::Arial,
                9.0,
                14.0,
                0.6,
                1.9,
                18.0,
                2.0,
                10.0,
                DocumentUnit::Pt,
                ColorScheme::Monochrome,
                false,
            ),
        ]
    }
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperPreset {
    DefaultCompact,
    A4,
    Letter,
    Legal,
    Custom,
}

impl PaperPreset {
    pub const ALL: &'static [PaperPreset] = &[
        Self::DefaultCompact,
        Self::A4,
        Self::Letter,
        Self::Legal,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DefaultCompact => "Default (Compact 820×560 px)",
            Self::A4 => "A4 (210 × 297 mm)",
            Self::Letter => "Letter / Carta (8.5 × 11 in)",
            Self::Legal => "Legal (8.5 × 14 in)",
            Self::Custom => "Custom",
        }
    }

    /// Base (portrait) dimensions in PostScript points (1 pt = 1/72 in).
    pub fn base_pt(self) -> (f32, f32) {
        match self {
            Self::DefaultCompact => (820.0 / PT_TO_PX, 560.0 / PT_TO_PX),
            Self::A4 => (21.0 * PT_PER_CM, 29.7 * PT_PER_CM),
            Self::Letter => (8.5 * PT_PER_INCH, 11.0 * PT_PER_INCH),
            Self::Legal => (8.5 * PT_PER_INCH, 14.0 * PT_PER_INCH),
            Self::Custom => (21.0 * PT_PER_CM, 29.7 * PT_PER_CM),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageOrientation {
    Portrait,
    Landscape,
}

impl PageOrientation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Portrait => "Portrait (Vertical)",
            Self::Landscape => "Landscape (Horizontal)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CanvasSize {
    pub preset: PaperPreset,
    pub orientation: PageOrientation,
    pub custom_width_pt: f32,
    pub custom_height_pt: f32,
}

impl Default for CanvasSize {
    fn default() -> Self {
        let (w_pt, h_pt) = PaperPreset::DefaultCompact.base_pt();
        Self {
            preset: PaperPreset::DefaultCompact,
            orientation: PageOrientation::Landscape,
            custom_width_pt: w_pt,
            custom_height_pt: h_pt,
        }
    }
}

impl CanvasSize {
    pub fn from_preset(preset: PaperPreset, orientation: PageOrientation) -> Self {
        let (w, h) = preset.base_pt();
        Self {
            preset,
            orientation,
            custom_width_pt: w,
            custom_height_pt: h,
        }
    }

    pub fn size_pt(self) -> (f32, f32) {
        if self.preset == PaperPreset::DefaultCompact {
            return PaperPreset::DefaultCompact.base_pt();
        }
        let (bw, bh) = if self.preset == PaperPreset::Custom {
            (
                self.custom_width_pt.clamp(72.0, 6000.0),
                self.custom_height_pt.clamp(72.0, 6000.0),
            )
        } else {
            self.preset.base_pt()
        };
        match self.orientation {
            PageOrientation::Portrait => (bw.min(bh), bw.max(bh)),
            PageOrientation::Landscape => (bw.max(bh), bw.min(bh)),
        }
    }

    pub fn world_size(self) -> (f32, f32) {
        let (w_pt, h_pt) = self.size_pt();
        (w_pt * PT_TO_PX, h_pt * PT_TO_PX)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DisplayPreferences {
    pub default_style: StructureStyle,
    #[serde(default)]
    pub default_canvas_size: CanvasSize,
    pub user_styles: Vec<StructureStyle>,
    pub show_grid: bool,
    pub snap_grid: bool,
    pub ball_and_stick_3d: bool,
    pub show_props_panel: bool,
    #[serde(default)]
    pub ui_theme: crate::theme::UiThemeConfig,
    /// Optional: load sample Caffeine molecule at startup (off by default — starts blank).
    #[serde(default)]
    pub load_demo_on_startup: bool,
    #[serde(default = "default_true")]
    pub show_splash_on_startup: bool,
    /// Ask confirmation before closing the application window (always asks if unsaved changes exist).
    #[serde(default = "default_true")]
    pub confirm_on_close: bool,
    /// Recently saved or opened file paths.
    #[serde(default)]
    pub recent_files: Vec<String>,
}

impl Default for DisplayPreferences {
    fn default() -> Self {
        Self {
            default_style: StructureStyle::default_style(),
            default_canvas_size: CanvasSize::default(),
            user_styles: Vec::new(),
            show_grid: false,
            snap_grid: false,
            ball_and_stick_3d: false,
            show_props_panel: true,
            ui_theme: crate::theme::UiThemeConfig::default(),
            load_demo_on_startup: false,
            show_splash_on_startup: true,
            confirm_on_close: true,
            recent_files: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub atoms: Vec<Atom>,
    pub bonds: Vec<Bond>,
    pub arrows: Vec<ReactionArrow>,
    pub pluses: Vec<ReactionPlus>,
    pub brackets: Vec<PolymerBracket>,
    pub draw_objects: Vec<DrawObject>,
    pub next_id: u64,
}

impl Page {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            atoms: Vec::new(),
            bonds: Vec::new(),
            arrows: Vec::new(),
            pluses: Vec::new(),
            brackets: Vec::new(),
            draw_objects: Vec::new(),
            next_id: 1,
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn add_atom(&mut self, element: impl Into<String>, x: f32, y: f32) -> u64 {
        let id = self.alloc_id();
        self.atoms.push(Atom::new(id, element, x, y));
        id
    }

    pub fn add_bond(&mut self, a: u64, b: u64, order: BondOrder) -> Option<u64> {
        if a == b {
            return None;
        }
        self.reset_hydrogens(&[a, b]);
        if let Some(existing) = self
            .bonds
            .iter_mut()
            .find(|bd| (bd.a == a && bd.b == b) || (bd.a == b && bd.b == a))
        {
            existing.order = order;
            return Some(existing.id);
        }
        let id = self.alloc_id();
        self.bonds.push(Bond::new(id, a, b, order));
        Some(id)
    }

    pub fn find_atom(&self, id: u64) -> Option<&Atom> {
        self.atoms.iter().find(|a| a.id == id)
    }

    pub fn find_atom_mut(&mut self, id: u64) -> Option<&mut Atom> {
        self.atoms.iter_mut().find(|a| a.id == id)
    }

    pub fn find_bond(&self, id: u64) -> Option<&Bond> {
        self.bonds.iter().find(|b| b.id == id)
    }

    pub fn find_bond_mut(&mut self, id: u64) -> Option<&mut Bond> {
        self.bonds.iter_mut().find(|b| b.id == id)
    }

    /// Return atoms to automatic hydrogen counting after their bonds change.
    pub fn reset_hydrogens(&mut self, ids: &[u64]) {
        for a in self.atoms.iter_mut().filter(|a| ids.contains(&a.id)) {
            a.explicit_h = None;
        }
    }

    pub fn remove_atoms(&mut self, ids: &[u64]) {
        let cut: Vec<u64> = self
            .bonds
            .iter()
            .filter(|b| ids.contains(&b.a) || ids.contains(&b.b))
            .map(|b| b.id)
            .collect();
        self.remove_bonds(&cut);
        self.atoms.retain(|a| !ids.contains(&a.id));
    }

    pub fn remove_bonds(&mut self, ids: &[u64]) {
        let ends: Vec<u64> = self
            .bonds
            .iter()
            .filter(|b| ids.contains(&b.id))
            .flat_map(|b| [b.a, b.b])
            .collect();
        self.bonds.retain(|b| !ids.contains(&b.id));
        self.reset_hydrogens(&ends);
    }

    pub fn neighbors(&self, atom_id: u64) -> Vec<(u64, &Bond)> {
        self.bonds
            .iter()
            .filter_map(|b| {
                if b.a == atom_id {
                    Some((b.b, b))
                } else if b.b == atom_id {
                    Some((b.a, b))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn hit_atom(&self, x: f32, y: f32, radius: f32) -> Option<u64> {
        let r2 = radius * radius;
        let mut best: Option<(u64, f32)> = None;
        for a in &self.atoms {
            let dx = a.x - x;
            let dy = a.y - y;
            let d2 = dx * dx + dy * dy;
            if d2 <= r2 && best.is_none_or(|(_, bd)| d2 < bd) {
                best = Some((a.id, d2));
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn hit_bond(&self, x: f32, y: f32, tolerance: f32) -> Option<u64> {
        let mut best: Option<(u64, f32)> = None;
        for b in &self.bonds {
            let (Some(a1), Some(a2)) = (self.find_atom(b.a), self.find_atom(b.b)) else {
                continue;
            };
            let d = point_to_segment_dist(x, y, a1.x, a1.y, a2.x, a2.y);
            if d <= tolerance && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((b.id, d));
            }
        }
        best.map(|(id, _)| id)
    }
}

pub fn point_to_segment_dist(px: f32, py: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let vx = x2 - x1;
    let vy = y2 - y1;
    let len2 = vx * vx + vy * vy;
    if len2 < 1e-6 {
        return ((px - x1).powi(2) + (py - y1).powi(2)).sqrt();
    }
    let t = (((px - x1) * vx + (py - y1) * vy) / len2).clamp(0.0, 1.0);
    let cx = x1 + t * vx;
    let cy = y1 + t * vy;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub pages: Vec<Page>,
    pub active_page: usize,
    pub style: StructureStyle,
    #[serde(default)]
    pub canvas_size: CanvasSize,
}

impl Page {
    /// Changes whenever the atoms or bonds do.
    pub fn structure_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for a in &self.atoms {
            (a.id, &a.element, &a.custom_label, a.x.to_bits(), a.y.to_bits(), a.charge, a.isotope).hash(&mut h);
            (a.explicit_valence, a.explicit_h, a.map_number, a.radical as u8).hash(&mut h);
        }
        for b in &self.bonds {
            (b.id, b.a, b.b, b.order as u8, b.stereo as u8).hash(&mut h);
        }
        h.finish()
    }
}

impl Document {
    pub fn new() -> Self {
        Self {
            pages: vec![Page::new("Page 1")],
            active_page: 0,
            style: StructureStyle::default(),
            canvas_size: CanvasSize::default(),
        }
    }

    pub fn page(&self) -> &Page {
        &self.pages[self.active_page.min(self.pages.len().saturating_sub(1))]
    }

    pub fn page_mut(&mut self) -> &mut Page {
        let idx = self.active_page.min(self.pages.len().saturating_sub(1));
        &mut self.pages[idx]
    }
}
