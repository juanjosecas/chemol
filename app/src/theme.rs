use egui::{Color32, CornerRadius, Shadow, Stroke, Visuals};
use serde::{Deserialize, Serialize};

/// Top-level interface visualization modes requested by the user:
/// Original (classic scientific desktop), Light (Claro), and Dark (Oscuro).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum UiThemeMode {
    #[default]
    Original,
    Light,
    Dark,
}


impl UiThemeMode {
    pub const ALL: &'static [UiThemeMode] = &[Self::Original, Self::Light, Self::Dark];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteGroup {
    DesignSystem,
    Evocative,
}

impl PaletteGroup {
    pub fn label(self) -> &'static str {
        match self {
            Self::DesignSystem => "Well-Known GUI & Editor Palettes",
            Self::Evocative => "Scientific & Tone Palettes",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum LightPalette {
    #[default]
    CatppuccinLatte,
    NordLight,
    GruvboxLight,
    SolarizedLight,
    OneLight,
    TokyoNightDay,
    MaterialLight,
    ClinicalLab,
    PaperAndInk,
    Sandstone,
}


impl LightPalette {
    pub const ALL: &'static [LightPalette] = &[
        Self::CatppuccinLatte,
        Self::NordLight,
        Self::GruvboxLight,
        Self::SolarizedLight,
        Self::OneLight,
        Self::TokyoNightDay,
        Self::MaterialLight,
        Self::ClinicalLab,
        Self::PaperAndInk,
        Self::Sandstone,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::NordLight => "Nord (Snow Storm)",
            Self::GruvboxLight => "Gruvbox Light",
            Self::SolarizedLight => "Solarized Light",
            Self::OneLight => "One Light",
            Self::TokyoNightDay => "Tokyo Night Day",
            Self::MaterialLight => "Material / Fluent",
            Self::ClinicalLab => "Clinical Lab",
            Self::PaperAndInk => "Paper & Ink",
            Self::Sandstone => "Sandstone",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::CatppuccinLatte => "Soft pastel daylight surface with crisp indigo accents",
            Self::NordLight => "Cool Arctic snow slates and frost blues",
            Self::GruvboxLight => "Warm retro parchment with muted earth tones",
            Self::SolarizedLight => "Low-glare precision hues for long reading sessions",
            Self::OneLight => "Balanced neutral grays with restrained syntax accents",
            Self::TokyoNightDay => "Cool indigo-tinted daylight with vivid highlights",
            Self::MaterialLight => "Platform-standard semantic ramp with clean elevation",
            Self::ClinicalLab => "Crisp technical & scientific ice-slate with lab teal",
            Self::PaperAndInk => "Editorial warm stock with classic cobalt & brick ink",
            Self::Sandstone => "Warm mineral neutrals with muted terracotta accents",
        }
    }

    pub fn group(self) -> PaletteGroup {
        match self {
            Self::ClinicalLab | Self::PaperAndInk | Self::Sandstone => PaletteGroup::Evocative,
            _ => PaletteGroup::DesignSystem,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum DarkPalette {
    #[default]
    CatppuccinMocha,
    CatppuccinMacchiato,
    CatppuccinFrappe,
    Nord,
    GruvboxDark,
    Dracula,
    SolarizedDark,
    TokyoNight,
    OneDark,
    MaterialDark,
    ObsidianMint,
    SlateCobalt,
}


impl DarkPalette {
    pub const ALL: &'static [DarkPalette] = &[
        Self::CatppuccinMocha,
        Self::CatppuccinMacchiato,
        Self::CatppuccinFrappe,
        Self::Nord,
        Self::GruvboxDark,
        Self::Dracula,
        Self::SolarizedDark,
        Self::TokyoNight,
        Self::OneDark,
        Self::MaterialDark,
        Self::ObsidianMint,
        Self::SlateCobalt,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::CatppuccinMacchiato => "Catppuccin Macchiato",
            Self::CatppuccinFrappe => "Catppuccin Frappé",
            Self::Nord => "Nord",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::Dracula => "Dracula",
            Self::SolarizedDark => "Solarized Dark",
            Self::TokyoNight => "Tokyo Night",
            Self::OneDark => "One Dark",
            Self::MaterialDark => "Material / Fluent Dark",
            Self::ObsidianMint => "Obsidian Mint",
            Self::SlateCobalt => "Slate & Cobalt",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::CatppuccinMocha => "Rich soothing pastel dark with sky & mauve accents",
            Self::CatppuccinMacchiato => "Medium-contrast twilight blue with soft pastels",
            Self::CatppuccinFrappe => "Subdued slate-indigo dark for low eye strain",
            Self::Nord => "Cool low-glare Arctic blues and deep polar slates",
            Self::GruvboxDark => "Warm retro dark contrast with muted earth & amber",
            Self::Dracula => "High-contrast dark built around purples, cyans & corals",
            Self::SolarizedDark => "Precision-tuned deep teal for extended sessions",
            Self::TokyoNight => "Deep indigo night tones with crisp neon accents",
            Self::OneDark => "Balanced neutral dark grays with calm accents",
            Self::MaterialDark => "Platform-standard dark elevation & semantic blues",
            Self::ObsidianMint => "Deep lab charcoal paired with crisp emerald mint",
            Self::SlateCobalt => "Technical dark slate with luminous cobalt focus",
        }
    }

    pub fn group(self) -> PaletteGroup {
        match self {
            Self::ObsidianMint | Self::SlateCobalt => PaletteGroup::Evocative,
            _ => PaletteGroup::DesignSystem,
        }
    }
}

/// Persisted UI theme configuration (saved in DisplayPreferences).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiThemeConfig {
    pub mode: UiThemeMode,
    pub light_palette: LightPalette,
    pub dark_palette: DarkPalette,
    /// When in Dark mode, adapt the drawing sheet to dark low-glare surface instead of white paper.
    pub adapt_dark_canvas: bool,
}

impl Default for UiThemeConfig {
    fn default() -> Self {
        Self {
            mode: UiThemeMode::Original,
            light_palette: LightPalette::CatppuccinLatte,
            dark_palette: DarkPalette::CatppuccinMocha,
            adapt_dark_canvas: true,
        }
    }
}

impl UiThemeConfig {
    pub fn display_name(&self) -> String {
        match self.mode {
            UiThemeMode::Original => "Original".into(),
            UiThemeMode::Light => format!("Light · {}", self.light_palette.name()),
            UiThemeMode::Dark => format!("Dark · {}", self.dark_palette.name()),
        }
    }

    pub fn resolve(&self) -> ThemePalette {
        match self.mode {
            UiThemeMode::Original => ThemePalette::original(),
            UiThemeMode::Light => ThemePalette::from_light(self.light_palette),
            UiThemeMode::Dark => ThemePalette::from_dark(self.dark_palette),
        }
    }

    pub fn canvas_colors(&self) -> CanvasColors {
        let pal = self.resolve();
        pal.canvas_colors(self.mode == UiThemeMode::Dark && self.adapt_dark_canvas)
    }

    /// Optional CLI helper for testing specific presets (e.g. `--theme dracula` or `--theme catppuccin-latte`).
    pub fn from_cli_name(name: &str) -> Option<Self> {
        let key = name.trim().to_ascii_lowercase().replace([' ', '_'], "-");
        let mut cfg = Self::default();
        match key.as_str() {
            "original" => {
                cfg.mode = UiThemeMode::Original;
            }
            "light" | "claro" | "catppuccin-latte" | "latte" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::CatppuccinLatte;
            }
            "nord-light" | "snow-storm" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::NordLight;
            }
            "gruvbox-light" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::GruvboxLight;
            }
            "solarized-light" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::SolarizedLight;
            }
            "one-light" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::OneLight;
            }
            "tokyo-night-day" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::TokyoNightDay;
            }
            "material-light" | "fluent-light" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::MaterialLight;
            }
            "clinical-lab" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::ClinicalLab;
            }
            "paper-and-ink" | "paper-ink" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::PaperAndInk;
            }
            "sandstone" => {
                cfg.mode = UiThemeMode::Light;
                cfg.light_palette = LightPalette::Sandstone;
            }
            "dark" | "oscuro" | "catppuccin-mocha" | "mocha" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::CatppuccinMocha;
            }
            "catppuccin-macchiato" | "macchiato" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::CatppuccinMacchiato;
            }
            "catppuccin-frappe" | "frappe" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::CatppuccinFrappe;
            }
            "nord" | "nord-dark" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::Nord;
            }
            "gruvbox" | "gruvbox-dark" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::GruvboxDark;
            }
            "dracula" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::Dracula;
            }
            "solarized-dark" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::SolarizedDark;
            }
            "tokyo-night" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::TokyoNight;
            }
            "one-dark" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::OneDark;
            }
            "material-dark" | "fluent-dark" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::MaterialDark;
            }
            "obsidian-mint" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::ObsidianMint;
            }
            "slate-cobalt" | "slate-and-cobalt" => {
                cfg.mode = UiThemeMode::Dark;
                cfg.dark_palette = DarkPalette::SlateCobalt;
            }
            _ => return None,
        }
        Some(cfg)
    }
}

/// Complete semantic role token palette driving all GUI chrome, widgets, icons, and modals.
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub is_dark: bool,

    // Core semantic tokens (role names)
    pub surface: Color32,
    pub surface_muted: Color32,
    pub on_surface: Color32,
    pub on_surface_muted: Color32,
    pub primary: Color32,
    pub accent: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub focus_ring: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,

    // Specialized UI chrome roles derived from the palette
    pub chrome_bg: Color32,
    pub panel_bg: Color32,
    pub desk_bg: Color32,
    pub active_tab_bg: Color32,
    pub active_tab_fg: Color32,
    pub inactive_tab_bg: Color32,
    pub highlight_bg: Color32,
    pub button_bg: Color32,
    pub button_alt_bg: Color32,
    pub hover_bg: Color32,
    pub heading: Color32,
    pub selection_bg: Color32,
}

#[derive(Clone, Copy, Debug)]
pub struct CanvasColors {
    pub is_dark_sheet: bool,
    pub desk_bg: Color32,
    pub sheet_bg: Color32,
    pub sheet_border: Color32,
    pub sheet_shadow: Color32,
    pub grid_dot: Color32,
    pub ink: Color32,
    pub selection_halo: Color32,
    pub hover_halo: Color32,
    pub ghost: Color32,
    pub template_ghost: Color32,
    pub select_rect_fill: Color32,
    pub select_rect_stroke: Color32,
    pub chain_badge_bg: Color32,
    pub chain_badge_fg: Color32,
    pub atom_number: Color32,
    pub atom_map: Color32,
    pub stereo_desc: Color32,
    pub error: Color32,
    pub shapely: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 * (1.0 - t) + b.r() as f32 * t).round() as u8;
    let g = (a.g() as f32 * (1.0 - t) + b.g() as f32 * t).round() as u8;
    let bl = (a.b() as f32 * (1.0 - t) + b.b() as f32 * t).round() as u8;
    Color32::from_rgb(r, g, bl)
}

pub fn hex_color(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

impl ThemePalette {
    /// Modernized scientific desktop theme (clean light slate chrome, crisp cobalt accents, signature soft emerald active tab).
    pub fn original() -> Self {
        Self {
            is_dark: false,
            surface: rgb(255, 255, 255),
            surface_muted: rgb(243, 246, 250),
            on_surface: rgb(22, 30, 44),
            on_surface_muted: rgb(92, 104, 124),
            primary: rgb(37, 99, 235),
            accent: rgb(14, 116, 144),
            border: rgb(214, 222, 234),
            border_strong: rgb(176, 188, 206),
            focus_ring: rgb(59, 130, 246),
            success: rgb(22, 138, 74),
            warning: rgb(202, 138, 4),
            danger: rgb(220, 38, 38),

            chrome_bg: rgb(241, 244, 249),
            panel_bg: rgb(248, 250, 252),
            desk_bg: rgb(228, 233, 241),
            active_tab_bg: rgb(212, 241, 198),
            active_tab_fg: rgb(20, 74, 42),
            inactive_tab_bg: rgb(232, 237, 245),
            highlight_bg: rgb(232, 242, 255),
            button_bg: rgb(255, 255, 255),
            button_alt_bg: rgb(250, 251, 253),
            hover_bg: rgb(240, 246, 255),
            heading: rgb(24, 52, 98),
            selection_bg: rgb(191, 219, 254),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_light(
        surface: Color32,
        surface_muted: Color32,
        chrome_bg: Color32,
        desk_bg: Color32,
        on_surface: Color32,
        on_surface_muted: Color32,
        primary: Color32,
        accent: Color32,
        border: Color32,
        border_strong: Color32,
        success: Color32,
        warning: Color32,
        danger: Color32,
    ) -> Self {
        let highlight_bg = mix(surface, primary, 0.16);
        let active_tab_bg = primary;
        let active_tab_fg = Color32::WHITE;
        let button_bg = mix(surface, chrome_bg, 0.35);
        let button_alt_bg = mix(surface, chrome_bg, 0.14);
        let hover_bg = mix(surface, primary, 0.10);
        let selection_bg = mix(surface, primary, 0.26);
        let heading = mix(on_surface, primary, 0.45);
        Self {
            is_dark: false,
            surface,
            surface_muted,
            on_surface,
            on_surface_muted,
            primary,
            accent,
            border,
            border_strong,
            focus_ring: primary,
            success,
            warning,
            danger,
            chrome_bg,
            panel_bg: surface_muted,
            desk_bg,
            active_tab_bg,
            active_tab_fg,
            inactive_tab_bg: mix(chrome_bg, surface, 0.45),
            highlight_bg,
            button_bg,
            button_alt_bg,
            hover_bg,
            heading,
            selection_bg,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_dark(
        surface: Color32,
        surface_muted: Color32,
        chrome_bg: Color32,
        desk_bg: Color32,
        on_surface: Color32,
        on_surface_muted: Color32,
        primary: Color32,
        accent: Color32,
        border: Color32,
        border_strong: Color32,
        success: Color32,
        warning: Color32,
        danger: Color32,
    ) -> Self {
        let highlight_bg = mix(surface, primary, 0.24);
        let active_tab_bg = primary;
        let active_tab_fg = mix(desk_bg, Color32::BLACK, 0.45);
        let button_bg = mix(surface, border, 0.55);
        let button_alt_bg = mix(surface, border, 0.32);
        let hover_bg = mix(surface, primary, 0.16);
        let selection_bg = mix(surface, primary, 0.34);
        let heading = mix(on_surface, primary, 0.40);
        Self {
            is_dark: true,
            surface,
            surface_muted,
            on_surface,
            on_surface_muted,
            primary,
            accent,
            border,
            border_strong,
            focus_ring: primary,
            success,
            warning,
            danger,
            chrome_bg,
            panel_bg: surface,
            desk_bg,
            active_tab_bg,
            active_tab_fg,
            inactive_tab_bg: mix(chrome_bg, border, 0.45),
            highlight_bg,
            button_bg,
            button_alt_bg,
            hover_bg,
            heading,
            selection_bg,
        }
    }

    pub fn from_light(p: LightPalette) -> Self {
        match p {
            LightPalette::CatppuccinLatte => Self::build_light(
                rgb(239, 241, 245), // Base #EFF1F5
                rgb(230, 233, 239), // Mantle #E6E9EF
                rgb(220, 224, 232), // Crust #DCE0E8
                rgb(204, 208, 218), // Surface0 #CCD0DA
                rgb(76, 79, 105),   // Text #4C4F69
                rgb(108, 111, 133), // Subtext0 #6C6F85
                rgb(30, 102, 245),  // Blue #1E66F5
                rgb(136, 57, 239),  // Mauve #8839EF
                rgb(188, 192, 204), // Surface1 #BCC0CC
                rgb(156, 160, 176), // Overlay0 #9CA0B0
                rgb(64, 160, 43),   // Green #40A02B
                rgb(223, 142, 29),  // Yellow #DF8E1D
                rgb(210, 15, 57),   // Red #D20F39
            ),
            LightPalette::NordLight => Self::build_light(
                rgb(236, 239, 244), // Nord6 #ECEFF4
                rgb(229, 233, 240), // Nord5 #E5E9F0
                rgb(216, 222, 233), // Nord4 #D8DEE9
                rgb(200, 209, 223),
                rgb(46, 52, 64),    // Nord0 #2E3440
                rgb(76, 86, 106),   // Nord3 #4C566A
                rgb(94, 129, 172),  // Nord10 #5E81AC
                rgb(129, 161, 193), // Nord9 #81A1C1
                rgb(194, 203, 218),
                rgb(152, 166, 186),
                rgb(104, 148, 86),  // Nord14 darkened for light contrast
                rgb(208, 135, 112), // Nord12 #D08770
                rgb(191, 97, 106),  // Nord11 #BF616A
            ),
            LightPalette::GruvboxLight => Self::build_light(
                rgb(251, 241, 199), // bg0 #FBF1C7
                rgb(242, 229, 188), // bg0_s #F2E5BC
                rgb(235, 219, 178), // bg1 #EBDBB2
                rgb(213, 196, 161), // bg2 #D5C4A1
                rgb(60, 56, 54),    // fg1 #3C3836
                rgb(102, 92, 84),   // fg3 #665C54
                rgb(7, 102, 120),   // blue #076678
                rgb(175, 58, 3),    // orange #AF3A03
                rgb(197, 180, 147),
                rgb(168, 153, 132), // gray #A89984
                rgb(121, 116, 14),  // green #79740E
                rgb(181, 118, 20),  // yellow #B57614
                rgb(157, 0, 6),     // red #9D0006
            ),
            LightPalette::SolarizedLight => Self::build_light(
                rgb(253, 246, 227), // base3 #FDF6E3
                rgb(238, 232, 213), // base2 #EEE8D5
                rgb(229, 222, 201),
                rgb(218, 211, 190),
                rgb(70, 91, 99),    // base01 darkened
                rgb(101, 123, 131), // base00 #657B83
                rgb(38, 139, 210),  // blue #268BD2
                rgb(42, 161, 152),  // cyan #2AA198
                rgb(207, 199, 176),
                rgb(147, 161, 161), // base1 #93A1A1
                rgb(133, 153, 0),   // green #859900
                rgb(181, 137, 0),   // yellow #B58900
                rgb(220, 50, 47),   // red #DC322F
            ),
            LightPalette::OneLight => Self::build_light(
                rgb(250, 250, 250), // #FAFAFA
                rgb(240, 240, 241), // #F0F0F1
                rgb(229, 229, 230), // #E5E5E6
                rgb(214, 214, 218),
                rgb(56, 58, 66),    // #383A42
                rgb(105, 108, 119), // #696C77
                rgb(64, 120, 242),  // #4078F2
                rgb(166, 38, 164),  // #A626A4
                rgb(202, 202, 206),
                rgb(160, 161, 167), // #A0A1A7
                rgb(80, 161, 79),   // #50A14F
                rgb(193, 132, 1),   // #C18401
                rgb(228, 86, 73),   // #E45649
            ),
            LightPalette::TokyoNightDay => Self::build_light(
                rgb(225, 226, 231), // #E1E2E7
                rgb(213, 214, 219), // #D5D6DB
                rgb(203, 204, 210),
                rgb(189, 191, 200),
                rgb(52, 59, 88),    // #343B58
                rgb(97, 114, 176),  // #6172B0
                rgb(46, 125, 233),  // #2E7DE9
                rgb(120, 71, 189),  // #7847BD
                rgb(176, 179, 191),
                rgb(137, 144, 179),
                rgb(88, 117, 57),   // #587539
                rgb(140, 108, 62),  // #8C6C3E
                rgb(245, 42, 101),  // #F52A65
            ),
            LightPalette::MaterialLight => Self::build_light(
                rgb(255, 255, 255),
                rgb(241, 243, 246),
                rgb(232, 236, 241),
                rgb(218, 224, 233),
                rgb(26, 28, 30),
                rgb(95, 99, 104),
                rgb(26, 115, 232),  // Material Blue
                rgb(0, 120, 212),   // Fluent Blue
                rgb(207, 214, 224),
                rgb(154, 165, 180),
                rgb(30, 142, 62),
                rgb(227, 116, 0),
                rgb(217, 48, 37),
            ),
            LightPalette::ClinicalLab => Self::build_light(
                rgb(247, 250, 252),
                rgb(234, 241, 245),
                rgb(222, 233, 239),
                rgb(204, 219, 228),
                rgb(23, 42, 58),
                rgb(78, 101, 119),
                rgb(14, 116, 144),  // Lab Teal
                rgb(2, 132, 199),   // Cyan-Blue
                rgb(191, 209, 220),
                rgb(139, 166, 184),
                rgb(21, 128, 61),
                rgb(202, 138, 4),
                rgb(220, 38, 38),
            ),
            LightPalette::PaperAndInk => Self::build_light(
                rgb(250, 248, 245),
                rgb(240, 236, 228),
                rgb(230, 224, 214),
                rgb(214, 206, 194),
                rgb(31, 29, 26),
                rgb(92, 85, 76),
                rgb(43, 76, 126),   // Editorial Cobalt Ink
                rgb(140, 59, 43),   // Rubric Red
                rgb(207, 198, 184),
                rgb(163, 151, 133),
                rgb(47, 111, 78),
                rgb(180, 105, 14),
                rgb(180, 35, 24),
            ),
            LightPalette::Sandstone => Self::build_light(
                rgb(247, 242, 234),
                rgb(236, 227, 213),
                rgb(226, 214, 195),
                rgb(211, 196, 174),
                rgb(56, 47, 39),
                rgb(110, 94, 79),
                rgb(156, 82, 33),   // Terracotta
                rgb(184, 107, 53),  // Ochre
                rgb(204, 189, 167),
                rgb(166, 146, 118),
                rgb(79, 119, 45),
                rgb(196, 139, 40),
                rgb(184, 59, 45),
            ),
        }
    }

    pub fn from_dark(p: DarkPalette) -> Self {
        match p {
            DarkPalette::CatppuccinMocha => Self::build_dark(
                rgb(30, 30, 46),    // Base #1E1E2E
                rgb(24, 24, 37),    // Mantle #181825
                rgb(24, 24, 37),    // Mantle #181825
                rgb(17, 17, 27),    // Crust #11111B
                rgb(205, 214, 244), // Text #CDD6F4
                rgb(166, 173, 200), // Subtext0 #A6ADC8
                rgb(137, 180, 250), // Blue #89B4FA
                rgb(203, 166, 247), // Mauve #CBA6F7
                rgb(49, 50, 68),    // Surface0 #313244
                rgb(88, 91, 112),   // Surface2 #585B70
                rgb(166, 227, 161), // Green #A6E3A1
                rgb(249, 226, 175), // Yellow #F9E2AF
                rgb(243, 139, 168), // Red #F38BA8
            ),
            DarkPalette::CatppuccinMacchiato => Self::build_dark(
                rgb(36, 39, 58),    // Base #24273A
                rgb(30, 32, 48),    // Mantle #1E2030
                rgb(30, 32, 48),    // Mantle #1E2030
                rgb(24, 25, 38),    // Crust #181926
                rgb(202, 211, 245), // Text #CAD3F5
                rgb(165, 173, 203), // Subtext0 #A5ADCB
                rgb(138, 173, 244), // Blue #8AADF4
                rgb(198, 160, 246), // Mauve #C6A0F6
                rgb(54, 58, 79),    // Surface0 #363A4F
                rgb(91, 96, 120),   // Surface2 #5B6078
                rgb(166, 218, 149), // Green #A6DA95
                rgb(238, 212, 159), // Yellow #EED49F
                rgb(237, 135, 150), // Red #ED8796
            ),
            DarkPalette::CatppuccinFrappe => Self::build_dark(
                rgb(48, 52, 70),    // Base #303446
                rgb(41, 44, 60),    // Mantle #292C3C
                rgb(41, 44, 60),    // Mantle #292C3C
                rgb(35, 38, 52),    // Crust #232634
                rgb(198, 208, 245), // Text #C6D0F5
                rgb(165, 173, 206), // Subtext0 #A5ADCE
                rgb(140, 170, 238), // Blue #8CAAEE
                rgb(202, 158, 230), // Mauve #CA9EE6
                rgb(65, 69, 89),    // Surface0 #414559
                rgb(98, 104, 128),  // Surface2 #626880
                rgb(166, 209, 137), // Green #A6D189
                rgb(229, 200, 144), // Yellow #E5C890
                rgb(231, 130, 132), // Red #E78284
            ),
            DarkPalette::Nord => Self::build_dark(
                rgb(46, 52, 64),    // Nord0 #2E3440
                rgb(39, 44, 54),
                rgb(36, 41, 51),
                rgb(30, 34, 42),
                rgb(236, 239, 244), // Nord6 #ECEFF4
                rgb(184, 194, 209),
                rgb(136, 192, 208), // Nord8 #88C0D0
                rgb(129, 161, 193), // Nord9 #81A1C1
                rgb(59, 66, 82),    // Nord1 #3B4252
                rgb(76, 86, 106),   // Nord3 #4C566A
                rgb(163, 190, 140), // Nord14 #A3BE8C
                rgb(235, 203, 139), // Nord13 #EBCB8B
                rgb(191, 97, 106),  // Nord11 #BF616A
            ),
            DarkPalette::GruvboxDark => Self::build_dark(
                rgb(40, 40, 40),    // bg0 #282828
                rgb(29, 32, 33),    // bg0_h #1D2021
                rgb(33, 33, 33),
                rgb(23, 25, 26),
                rgb(235, 219, 178), // fg1 #EBDBB2
                rgb(189, 174, 147), // fg3 #BDAE93
                rgb(131, 165, 152), // blue #83A598
                rgb(254, 128, 25),  // orange #FE8019
                rgb(60, 56, 54),    // bg1 #3C3836
                rgb(102, 92, 84),   // bg3 #665C54
                rgb(184, 187, 38),  // green #B8BB26
                rgb(250, 189, 47),  // yellow #FABD2F
                rgb(251, 73, 52),   // red #FB4934
            ),
            DarkPalette::Dracula => Self::build_dark(
                rgb(40, 42, 54),    // Background #282A36
                rgb(33, 34, 44),    // Darker #21222C
                rgb(33, 34, 44),
                rgb(25, 26, 33),
                rgb(248, 248, 242), // Foreground #F8F8F2
                rgb(182, 190, 219),
                rgb(189, 147, 249), // Purple #BD93F9
                rgb(139, 233, 253), // Cyan #8BE9FD
                rgb(68, 71, 90),    // Current Line #44475A
                rgb(98, 114, 164),  // Comment #6272A4
                rgb(80, 250, 123),  // Green #50FA7B
                rgb(255, 184, 108), // Orange #FFB86C
                rgb(255, 85, 85),   // Red #FF5555
            ),
            DarkPalette::SolarizedDark => Self::build_dark(
                rgb(0, 43, 54),     // base03 #002B36
                rgb(0, 33, 43),
                rgb(0, 33, 43),
                rgb(0, 24, 32),
                rgb(168, 184, 184), // brightened base0 for crisp legibility
                rgb(131, 148, 150), // base0 #839496
                rgb(38, 139, 210),  // blue #268BD2
                rgb(42, 161, 152),  // cyan #2AA198
                rgb(7, 54, 66),     // base02 #073642
                rgb(88, 110, 117),  // base01 #586E75
                rgb(133, 153, 0),   // green #859900
                rgb(181, 137, 0),   // yellow #B58900
                rgb(220, 50, 47),   // red #DC322F
            ),
            DarkPalette::TokyoNight => Self::build_dark(
                rgb(26, 27, 38),    // #1A1B26
                rgb(22, 22, 30),    // #16161E
                rgb(22, 22, 30),
                rgb(17, 18, 26),
                rgb(192, 202, 245), // #C0CAF5
                rgb(140, 151, 196),
                rgb(122, 162, 247), // #7AA2F7
                rgb(187, 154, 247), // #BB9AF7
                rgb(41, 46, 66),    // #292E42
                rgb(65, 72, 104),   // #414868
                rgb(158, 206, 106), // #9ECE6A
                rgb(224, 175, 104), // #E0AF68
                rgb(247, 118, 142), // #F7768E
            ),
            DarkPalette::OneDark => Self::build_dark(
                rgb(40, 44, 52),    // #282C34
                rgb(33, 37, 43),    // #21252B
                rgb(33, 37, 43),
                rgb(27, 30, 36),
                rgb(211, 217, 227), // brightened #ABB2BF
                rgb(157, 165, 180),
                rgb(97, 175, 239),  // #61AFEF
                rgb(198, 120, 221), // #C678DD
                rgb(56, 62, 74),
                rgb(82, 90, 105),
                rgb(152, 195, 121), // #98C379
                rgb(229, 192, 123), // #E5C07B
                rgb(224, 108, 117), // #E06C75
            ),
            DarkPalette::MaterialDark => Self::build_dark(
                rgb(30, 32, 37),
                rgb(22, 24, 28),
                rgb(24, 26, 31),
                rgb(16, 18, 22),
                rgb(227, 230, 235),
                rgb(154, 160, 166),
                rgb(138, 180, 248),
                rgb(124, 172, 248),
                rgb(48, 52, 60),
                rgb(75, 81, 93),
                rgb(129, 201, 149),
                rgb(253, 214, 99),
                rgb(242, 139, 130),
            ),
            DarkPalette::ObsidianMint => Self::build_dark(
                rgb(21, 27, 25),
                rgb(16, 21, 19),
                rgb(16, 21, 19),
                rgb(11, 15, 14),
                rgb(220, 235, 229),
                rgb(142, 168, 158),
                rgb(52, 211, 153),  // Mint
                rgb(45, 212, 191),  // Lab Aqua
                rgb(36, 51, 46),
                rgb(59, 82, 74),
                rgb(74, 222, 128),
                rgb(251, 191, 36),
                rgb(248, 113, 113),
            ),
            DarkPalette::SlateCobalt => Self::build_dark(
                rgb(22, 28, 40),
                rgb(17, 22, 32),
                rgb(17, 22, 32),
                rgb(12, 16, 24),
                rgb(226, 232, 240),
                rgb(148, 163, 184),
                rgb(59, 130, 246),  // Cobalt
                rgb(56, 189, 248),  // Sky
                rgb(39, 50, 71),
                rgb(65, 82, 112),
                rgb(52, 211, 153),
                rgb(245, 158, 11),
                rgb(239, 68, 68),
            ),
        }
    }

    pub fn to_egui_visuals(self) -> Visuals {
        let mut v = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        v.panel_fill = self.chrome_bg;
        v.window_fill = self.panel_bg;
        v.window_corner_radius = CornerRadius::same(10);
        v.window_stroke = Stroke::new(1.0_f32, self.border_strong);
        v.window_shadow = Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: if self.is_dark {
                Color32::from_rgba_unmultiplied(0, 0, 0, 120)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 36)
            },
        };
        v.popup_shadow = Shadow {
            offset: [0, 4],
            blur: 12,
            spread: 0,
            color: if self.is_dark {
                Color32::from_rgba_unmultiplied(0, 0, 0, 105)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 28)
            },
        };
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = if self.is_dark {
            self.desk_bg
        } else {
            self.surface
        };
        v.faint_bg_color = self.surface_muted;
        v.override_text_color = Some(self.on_surface);

        v.widgets.noninteractive.bg_fill = self.chrome_bg;
        v.widgets.noninteractive.weak_bg_fill = self.surface_muted;
        v.widgets.noninteractive.bg_stroke = Stroke::new(0.8_f32, self.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.on_surface);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

        v.widgets.inactive.bg_fill = self.button_bg;
        v.widgets.inactive.weak_bg_fill = self.button_alt_bg;
        v.widgets.inactive.bg_stroke = Stroke::new(0.9_f32, self.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.on_surface);
        v.widgets.inactive.corner_radius = CornerRadius::same(6);

        v.widgets.hovered.bg_fill = self.hover_bg;
        v.widgets.hovered.weak_bg_fill = self.hover_bg;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.focus_ring);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.on_surface);
        v.widgets.hovered.corner_radius = CornerRadius::same(6);

        v.widgets.active.bg_fill = self.highlight_bg;
        v.widgets.active.weak_bg_fill = self.highlight_bg;
        v.widgets.active.bg_stroke = Stroke::new(1.2_f32, self.focus_ring);
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.on_surface);
        v.widgets.active.corner_radius = CornerRadius::same(6);

        v.widgets.open.bg_fill = self.highlight_bg;
        v.widgets.open.weak_bg_fill = self.hover_bg;
        v.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.focus_ring);
        v.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.on_surface);
        v.widgets.open.corner_radius = CornerRadius::same(6);

        v.selection.bg_fill = self.selection_bg;
        v.selection.stroke = Stroke::new(1.0_f32, self.focus_ring);

        v
    }

    pub fn apply_modern_style(&self, ctx: &egui::Context) {
        ctx.set_visuals(self.to_egui_visuals());
        ctx.style_mut(|s| {
            s.spacing.button_padding = egui::Vec2::new(8.0, 4.0);
            s.spacing.item_spacing = egui::Vec2::new(6.0, 5.0);
            s.spacing.window_margin = egui::Margin::same(12);
            s.spacing.menu_margin = egui::Margin::same(6);
            s.spacing.combo_height = 240.0;
        });
    }

    pub fn canvas_colors(&self, dark_sheet: bool) -> CanvasColors {
        if dark_sheet {
            CanvasColors {
                is_dark_sheet: true,
                desk_bg: self.desk_bg,
                sheet_bg: self.surface,
                sheet_border: self.border_strong,
                sheet_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 95),
                grid_dot: self.border_strong,
                ink: self.on_surface,
                selection_halo: Color32::from_rgba_unmultiplied(
                    self.primary.r(),
                    self.primary.g(),
                    self.primary.b(),
                    95,
                ),
                hover_halo: Color32::from_rgba_unmultiplied(
                    self.warning.r(),
                    self.warning.g(),
                    self.warning.b(),
                    105,
                ),
                ghost: Color32::from_rgba_unmultiplied(
                    self.primary.r(),
                    self.primary.g(),
                    self.primary.b(),
                    205,
                ),
                template_ghost: Color32::from_rgba_unmultiplied(
                    self.success.r(),
                    self.success.g(),
                    self.success.b(),
                    175,
                ),
                select_rect_fill: Color32::from_rgba_unmultiplied(
                    self.primary.r(),
                    self.primary.g(),
                    self.primary.b(),
                    44,
                ),
                select_rect_stroke: self.primary,
                chain_badge_bg: self.highlight_bg,
                chain_badge_fg: self.on_surface,
                atom_number: self.primary,
                atom_map: self.accent,
                stereo_desc: self.success,
                error: self.danger,
                shapely: self.accent,
            }
        } else {
            CanvasColors {
                is_dark_sheet: false,
                desk_bg: self.desk_bg,
                sheet_bg: Color32::WHITE,
                sheet_border: self.border_strong,
                sheet_shadow: Color32::from_rgba_unmultiplied(60, 72, 94, 48),
                grid_dot: rgb(214, 222, 232),
                ink: rgb(24, 24, 24),
                selection_halo: Color32::from_rgba_unmultiplied(64, 142, 240, 80),
                hover_halo: Color32::from_rgba_unmultiplied(245, 196, 48, 95),
                ghost: Color32::from_rgba_unmultiplied(36, 112, 214, 185),
                template_ghost: Color32::from_rgba_unmultiplied(36, 128, 86, 150),
                select_rect_fill: Color32::from_rgba_unmultiplied(84, 148, 224, 34),
                select_rect_stroke: rgb(56, 114, 194),
                chain_badge_bg: rgb(255, 255, 194),
                chain_badge_fg: Color32::BLACK,
                atom_number: rgb(0, 0, 255),
                atom_map: rgb(165, 42, 130),
                stereo_desc: rgb(0, 128, 0),
                error: rgb(220, 32, 32),
                shapely: rgb(108, 36, 168),
            }
        }
    }

    /// Semantic role tokens list for display in the Theme Picker's token inspector.
    pub fn semantic_tokens(&self) -> [(&'static str, Color32); 10] {
        [
            ("surface", self.surface),
            ("surface-muted", self.surface_muted),
            ("on-surface", self.on_surface),
            ("primary", self.primary),
            ("accent", self.accent),
            ("border", self.border),
            ("focus-ring", self.focus_ring),
            ("success", self.success),
            ("warning", self.warning),
            ("danger", self.danger),
        ]
    }
}
