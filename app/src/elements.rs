use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementCategory {
    Nonmetal,
    NobleGas,
    AlkaliMetal,
    AlkalineEarth,
    Metalloid,
    Halogen,
    PostTransition,
    TransitionMetal,
    Lanthanide,
    Actinide,
}

impl ElementCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nonmetal => "Reactive Nonmetal",
            Self::NobleGas => "Noble Gas",
            Self::AlkaliMetal => "Alkali Metal",
            Self::AlkalineEarth => "Alkaline Earth",
            Self::Metalloid => "Metalloid",
            Self::Halogen => "Halogen",
            Self::PostTransition => "Post-Transition Metal",
            Self::TransitionMetal => "Transition Metal",
            Self::Lanthanide => "Lanthanide",
            Self::Actinide => "Actinide",
        }
    }

    pub fn tile_color_for_theme(self, is_dark: bool) -> Color32 {
        if is_dark {
            match self {
                Self::Nonmetal => Color32::from_rgb(46, 82, 54),
                Self::NobleGas => Color32::from_rgb(42, 74, 96),
                Self::AlkaliMetal => Color32::from_rgb(96, 52, 54),
                Self::AlkalineEarth => Color32::from_rgb(98, 72, 46),
                Self::Metalloid => Color32::from_rgb(44, 82, 76),
                Self::Halogen => Color32::from_rgb(92, 86, 42),
                Self::PostTransition => Color32::from_rgb(56, 70, 90),
                Self::TransitionMetal => Color32::from_rgb(84, 58, 74),
                Self::Lanthanide => Color32::from_rgb(74, 56, 94),
                Self::Actinide => Color32::from_rgb(88, 52, 82),
            }
        } else {
            match self {
                Self::Nonmetal => Color32::from_rgb(205, 240, 195),
                Self::NobleGas => Color32::from_rgb(200, 232, 250),
                Self::AlkaliMetal => Color32::from_rgb(252, 200, 196),
                Self::AlkalineEarth => Color32::from_rgb(252, 224, 186),
                Self::Metalloid => Color32::from_rgb(205, 235, 224),
                Self::Halogen => Color32::from_rgb(248, 245, 182),
                Self::PostTransition => Color32::from_rgb(212, 224, 238),
                Self::TransitionMetal => Color32::from_rgb(245, 220, 230),
                Self::Lanthanide => Color32::from_rgb(232, 212, 248),
                Self::Actinide => Color32::from_rgb(244, 204, 236),
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ElementInfo {
    pub z: u8,
    pub symbol: &'static str,
    pub name: &'static str,
    /// IUPAC atomic weight
    pub atomic_weight: f64,
    /// Most abundant isotope exact mass (for Monoisotopic Mass)
    pub monoisotopic_mass: f64,
    pub nominal_mass: u16,
    /// Standard neutral bonding valences in ascending order
    pub valences: &'static [u8],
    pub electronegativity: f32,
    pub atomic_radius: f32,
    pub period: u8,
    pub group: u8, // 1..18; lanthanides/actinides placed in rows 9..10, cols 4..18
    pub category: ElementCategory,
    pub cpk_color: Color32,
}

impl ElementInfo {
    /// CPK display color (darkened slightly for white canvas readability)
    pub fn canvas_color(&self) -> Color32 {
        self.cpk_color
    }

    /// Theme-aware CPK color: keeps classic CPK on light backgrounds and lifts luminance on dark surfaces.
    pub fn color_for_bg(&self, is_dark: bool, dark_ink: Color32) -> Color32 {
        if !is_dark {
            return self.cpk_color;
        }
        match self.symbol {
            "C" | "H" => dark_ink,
            "N" | "Co" | "U" => Color32::from_rgb(122, 168, 255),
            "O" => Color32::from_rgb(255, 108, 108),
            "F" | "Mg" => Color32::from_rgb(102, 224, 128),
            "Cl" | "Ni" => Color32::from_rgb(86, 216, 114),
            "Br" | "Cu" => Color32::from_rgb(238, 134, 98),
            "I" => Color32::from_rgb(210, 132, 245),
            "S" | "Au" => Color32::from_rgb(245, 206, 86),
            "P" | "Fe" | "Se" | "Te" => Color32::from_rgb(255, 168, 84),
            "B" => Color32::from_rgb(248, 152, 126),
            "Si" | "Ge" => Color32::from_rgb(164, 184, 214),
            _ => {
                // Gently lift dark colors so every element remains legible on dark surfaces
                let c = self.cpk_color;
                Color32::from_rgb(
                    ((c.r() as u16 + 110).min(240)) as u8,
                    ((c.g() as u16 + 110).min(240)) as u8,
                    ((c.b() as u16 + 115).min(248)) as u8,
                )
            }
        }
    }
}

use ElementCategory as Cat;

const DARK_TEXT: Color32 = Color32::from_rgb(25, 25, 25);
const N_BLUE: Color32 = Color32::from_rgb(32, 68, 204);
const O_RED: Color32 = Color32::from_rgb(210, 32, 32);
const F_GREEN: Color32 = Color32::from_rgb(38, 152, 52);
const CL_GREEN: Color32 = Color32::from_rgb(28, 148, 44);
const BR_BROWN: Color32 = Color32::from_rgb(156, 46, 26);
const I_PURPLE: Color32 = Color32::from_rgb(138, 30, 158);
const S_AMBER: Color32 = Color32::from_rgb(184, 134, 11);
const P_ORANGE: Color32 = Color32::from_rgb(214, 108, 10);
const B_SALMON: Color32 = Color32::from_rgb(196, 98, 72);
const SI_TEAL: Color32 = Color32::from_rgb(112, 118, 144);
const METAL_VIOLET: Color32 = Color32::from_rgb(104, 62, 168);
const METAL_STEEL: Color32 = Color32::from_rgb(76, 96, 128);

pub static ELEMENTS: &[ElementInfo] = &[
    ElementInfo { z: 1, symbol: "H", name: "Hydrogen", atomic_weight: 1.008, monoisotopic_mass: 1.007825, nominal_mass: 1, valences: &[1], electronegativity: 2.20, atomic_radius: 0.53, period: 1, group: 1, category: Cat::Nonmetal, cpk_color: DARK_TEXT },
    ElementInfo { z: 2, symbol: "He", name: "Helium", atomic_weight: 4.002602, monoisotopic_mass: 4.002603, nominal_mass: 4, valences: &[0], electronegativity: 0.0, atomic_radius: 0.31, period: 1, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 3, symbol: "Li", name: "Lithium", atomic_weight: 6.94, monoisotopic_mass: 7.016004, nominal_mass: 7, valences: &[1], electronegativity: 0.98, atomic_radius: 1.67, period: 2, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 4, symbol: "Be", name: "Beryllium", atomic_weight: 9.0121831, monoisotopic_mass: 9.012182, nominal_mass: 9, valences: &[2], electronegativity: 1.57, atomic_radius: 1.12, period: 2, group: 2, category: Cat::AlkalineEarth, cpk_color: METAL_STEEL },
    ElementInfo { z: 5, symbol: "B", name: "Boron", atomic_weight: 10.81, monoisotopic_mass: 11.009305, nominal_mass: 11, valences: &[3, 5], electronegativity: 2.04, atomic_radius: 0.87, period: 2, group: 13, category: Cat::Metalloid, cpk_color: B_SALMON },
    ElementInfo { z: 6, symbol: "C", name: "Carbon", atomic_weight: 12.011, monoisotopic_mass: 12.000000, nominal_mass: 12, valences: &[4], electronegativity: 2.55, atomic_radius: 0.67, period: 2, group: 14, category: Cat::Nonmetal, cpk_color: DARK_TEXT },
    ElementInfo { z: 7, symbol: "N", name: "Nitrogen", atomic_weight: 14.007, monoisotopic_mass: 14.003074, nominal_mass: 14, valences: &[3, 5], electronegativity: 3.04, atomic_radius: 0.56, period: 2, group: 15, category: Cat::Nonmetal, cpk_color: N_BLUE },
    ElementInfo { z: 8, symbol: "O", name: "Oxygen", atomic_weight: 15.999, monoisotopic_mass: 15.994915, nominal_mass: 16, valences: &[2], electronegativity: 3.44, atomic_radius: 0.48, period: 2, group: 16, category: Cat::Nonmetal, cpk_color: O_RED },
    ElementInfo { z: 9, symbol: "F", name: "Fluorine", atomic_weight: 18.998403163, monoisotopic_mass: 18.998403, nominal_mass: 19, valences: &[1], electronegativity: 3.98, atomic_radius: 0.42, period: 2, group: 17, category: Cat::Halogen, cpk_color: F_GREEN },
    ElementInfo { z: 10, symbol: "Ne", name: "Neon", atomic_weight: 20.1797, monoisotopic_mass: 19.992440, nominal_mass: 20, valences: &[0], electronegativity: 0.0, atomic_radius: 0.38, period: 2, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 11, symbol: "Na", name: "Sodium", atomic_weight: 22.98976928, monoisotopic_mass: 22.989770, nominal_mass: 23, valences: &[1], electronegativity: 0.93, atomic_radius: 1.90, period: 3, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 12, symbol: "Mg", name: "Magnesium", atomic_weight: 24.305, monoisotopic_mass: 23.985042, nominal_mass: 24, valences: &[2], electronegativity: 1.31, atomic_radius: 1.45, period: 3, group: 2, category: Cat::AlkalineEarth, cpk_color: F_GREEN },
    ElementInfo { z: 13, symbol: "Al", name: "Aluminium", atomic_weight: 26.9815384, monoisotopic_mass: 26.981538, nominal_mass: 27, valences: &[3], electronegativity: 1.61, atomic_radius: 1.18, period: 3, group: 13, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 14, symbol: "Si", name: "Silicon", atomic_weight: 28.085, monoisotopic_mass: 27.976927, nominal_mass: 28, valences: &[4], electronegativity: 1.90, atomic_radius: 1.11, period: 3, group: 14, category: Cat::Metalloid, cpk_color: SI_TEAL },
    ElementInfo { z: 15, symbol: "P", name: "Phosphorus", atomic_weight: 30.973761998, monoisotopic_mass: 30.973762, nominal_mass: 31, valences: &[3, 5], electronegativity: 2.19, atomic_radius: 0.98, period: 3, group: 15, category: Cat::Nonmetal, cpk_color: P_ORANGE },
    ElementInfo { z: 16, symbol: "S", name: "Sulfur", atomic_weight: 32.06, monoisotopic_mass: 31.972071, nominal_mass: 32, valences: &[2, 4, 6], electronegativity: 2.58, atomic_radius: 0.88, period: 3, group: 16, category: Cat::Nonmetal, cpk_color: S_AMBER },
    ElementInfo { z: 17, symbol: "Cl", name: "Chlorine", atomic_weight: 35.45, monoisotopic_mass: 34.968853, nominal_mass: 35, valences: &[1, 3, 5, 7], electronegativity: 3.16, atomic_radius: 0.79, period: 3, group: 17, category: Cat::Halogen, cpk_color: CL_GREEN },
    ElementInfo { z: 18, symbol: "Ar", name: "Argon", atomic_weight: 39.948, monoisotopic_mass: 39.962383, nominal_mass: 40, valences: &[0], electronegativity: 0.0, atomic_radius: 0.71, period: 3, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 19, symbol: "K", name: "Potassium", atomic_weight: 39.0983, monoisotopic_mass: 38.963707, nominal_mass: 39, valences: &[1], electronegativity: 0.82, atomic_radius: 2.43, period: 4, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 20, symbol: "Ca", name: "Calcium", atomic_weight: 40.078, monoisotopic_mass: 39.962591, nominal_mass: 40, valences: &[2], electronegativity: 1.00, atomic_radius: 1.94, period: 4, group: 2, category: Cat::AlkalineEarth, cpk_color: METAL_STEEL },
    ElementInfo { z: 21, symbol: "Sc", name: "Scandium", atomic_weight: 44.955908, monoisotopic_mass: 44.955910, nominal_mass: 45, valences: &[3], electronegativity: 1.36, atomic_radius: 1.84, period: 4, group: 3, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 22, symbol: "Ti", name: "Titanium", atomic_weight: 47.867, monoisotopic_mass: 47.947947, nominal_mass: 48, valences: &[4, 3, 2], electronegativity: 1.54, atomic_radius: 1.76, period: 4, group: 4, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 23, symbol: "V", name: "Vanadium", atomic_weight: 50.9415, monoisotopic_mass: 50.943964, nominal_mass: 51, valences: &[5, 4, 3, 2], electronegativity: 1.63, atomic_radius: 1.71, period: 4, group: 5, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 24, symbol: "Cr", name: "Chromium", atomic_weight: 51.9961, monoisotopic_mass: 51.940512, nominal_mass: 52, valences: &[3, 6, 2], electronegativity: 1.66, atomic_radius: 1.66, period: 4, group: 6, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 25, symbol: "Mn", name: "Manganese", atomic_weight: 54.938043, monoisotopic_mass: 54.938050, nominal_mass: 55, valences: &[2, 4, 7], electronegativity: 1.55, atomic_radius: 1.61, period: 4, group: 7, category: Cat::TransitionMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 26, symbol: "Fe", name: "Iron", atomic_weight: 55.845, monoisotopic_mass: 55.934942, nominal_mass: 56, valences: &[2, 3], electronegativity: 1.83, atomic_radius: 1.56, period: 4, group: 8, category: Cat::TransitionMetal, cpk_color: P_ORANGE },
    ElementInfo { z: 27, symbol: "Co", name: "Cobalt", atomic_weight: 58.933194, monoisotopic_mass: 58.933200, nominal_mass: 59, valences: &[2, 3], electronegativity: 1.88, atomic_radius: 1.52, period: 4, group: 9, category: Cat::TransitionMetal, cpk_color: N_BLUE },
    ElementInfo { z: 28, symbol: "Ni", name: "Nickel", atomic_weight: 58.6934, monoisotopic_mass: 57.935348, nominal_mass: 58, valences: &[2, 3], electronegativity: 1.91, atomic_radius: 1.49, period: 4, group: 10, category: Cat::TransitionMetal, cpk_color: CL_GREEN },
    ElementInfo { z: 29, symbol: "Cu", name: "Copper", atomic_weight: 63.546, monoisotopic_mass: 62.929601, nominal_mass: 63, valences: &[1, 2], electronegativity: 1.90, atomic_radius: 1.45, period: 4, group: 11, category: Cat::TransitionMetal, cpk_color: BR_BROWN },
    ElementInfo { z: 30, symbol: "Zn", name: "Zinc", atomic_weight: 65.38, monoisotopic_mass: 63.929147, nominal_mass: 64, valences: &[2], electronegativity: 1.65, atomic_radius: 1.42, period: 4, group: 12, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 31, symbol: "Ga", name: "Gallium", atomic_weight: 69.723, monoisotopic_mass: 68.925581, nominal_mass: 69, valences: &[3], electronegativity: 1.81, atomic_radius: 1.36, period: 4, group: 13, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 32, symbol: "Ge", name: "Germanium", atomic_weight: 72.630, monoisotopic_mass: 73.921178, nominal_mass: 74, valences: &[4, 2], electronegativity: 2.01, atomic_radius: 1.25, period: 4, group: 14, category: Cat::Metalloid, cpk_color: SI_TEAL },
    ElementInfo { z: 33, symbol: "As", name: "Arsenic", atomic_weight: 74.921595, monoisotopic_mass: 74.921596, nominal_mass: 75, valences: &[3, 5], electronegativity: 2.18, atomic_radius: 1.14, period: 4, group: 15, category: Cat::Metalloid, cpk_color: METAL_VIOLET },
    ElementInfo { z: 34, symbol: "Se", name: "Selenium", atomic_weight: 78.971, monoisotopic_mass: 79.916522, nominal_mass: 80, valences: &[2, 4, 6], electronegativity: 2.55, atomic_radius: 1.03, period: 4, group: 16, category: Cat::Nonmetal, cpk_color: P_ORANGE },
    ElementInfo { z: 35, symbol: "Br", name: "Bromine", atomic_weight: 79.904, monoisotopic_mass: 78.918337, nominal_mass: 79, valences: &[1, 3, 5, 7], electronegativity: 2.96, atomic_radius: 0.94, period: 4, group: 17, category: Cat::Halogen, cpk_color: BR_BROWN },
    ElementInfo { z: 36, symbol: "Kr", name: "Krypton", atomic_weight: 83.798, monoisotopic_mass: 83.911507, nominal_mass: 84, valences: &[0, 2], electronegativity: 3.00, atomic_radius: 0.88, period: 4, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 37, symbol: "Rb", name: "Rubidium", atomic_weight: 85.4678, monoisotopic_mass: 84.911789, nominal_mass: 85, valences: &[1], electronegativity: 0.82, atomic_radius: 2.65, period: 5, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 38, symbol: "Sr", name: "Strontium", atomic_weight: 87.62, monoisotopic_mass: 87.905614, nominal_mass: 88, valences: &[2], electronegativity: 0.95, atomic_radius: 2.19, period: 5, group: 2, category: Cat::AlkalineEarth, cpk_color: METAL_STEEL },
    ElementInfo { z: 39, symbol: "Y", name: "Yttrium", atomic_weight: 88.90584, monoisotopic_mass: 88.905848, nominal_mass: 89, valences: &[3], electronegativity: 1.22, atomic_radius: 2.12, period: 5, group: 3, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 40, symbol: "Zr", name: "Zirconium", atomic_weight: 91.224, monoisotopic_mass: 89.904704, nominal_mass: 90, valences: &[4], electronegativity: 1.33, atomic_radius: 2.06, period: 5, group: 4, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 41, symbol: "Nb", name: "Niobium", atomic_weight: 92.90637, monoisotopic_mass: 92.906378, nominal_mass: 93, valences: &[5, 3], electronegativity: 1.60, atomic_radius: 1.98, period: 5, group: 5, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 42, symbol: "Mo", name: "Molybdenum", atomic_weight: 95.95, monoisotopic_mass: 97.905408, nominal_mass: 98, valences: &[6, 4, 2], electronegativity: 2.16, atomic_radius: 1.90, period: 5, group: 6, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 43, symbol: "Tc", name: "Technetium", atomic_weight: 98.0, monoisotopic_mass: 97.907216, nominal_mass: 98, valences: &[7, 4], electronegativity: 1.90, atomic_radius: 1.83, period: 5, group: 7, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 44, symbol: "Ru", name: "Ruthenium", atomic_weight: 101.07, monoisotopic_mass: 101.904350, nominal_mass: 102, valences: &[3, 4, 8], electronegativity: 2.20, atomic_radius: 1.78, period: 5, group: 8, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 45, symbol: "Rh", name: "Rhodium", atomic_weight: 102.90549, monoisotopic_mass: 102.905504, nominal_mass: 103, valences: &[3, 1], electronegativity: 2.28, atomic_radius: 1.73, period: 5, group: 9, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 46, symbol: "Pd", name: "Palladium", atomic_weight: 106.42, monoisotopic_mass: 105.903483, nominal_mass: 106, valences: &[2, 4], electronegativity: 2.20, atomic_radius: 1.69, period: 5, group: 10, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 47, symbol: "Ag", name: "Silver", atomic_weight: 107.8682, monoisotopic_mass: 106.905093, nominal_mass: 107, valences: &[1], electronegativity: 1.93, atomic_radius: 1.65, period: 5, group: 11, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 48, symbol: "Cd", name: "Cadmium", atomic_weight: 112.414, monoisotopic_mass: 113.903358, nominal_mass: 114, valences: &[2], electronegativity: 1.69, atomic_radius: 1.61, period: 5, group: 12, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 49, symbol: "In", name: "Indium", atomic_weight: 114.818, monoisotopic_mass: 114.903878, nominal_mass: 115, valences: &[3], electronegativity: 1.78, atomic_radius: 1.56, period: 5, group: 13, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 50, symbol: "Sn", name: "Tin", atomic_weight: 118.710, monoisotopic_mass: 119.902197, nominal_mass: 120, valences: &[4, 2], electronegativity: 1.96, atomic_radius: 1.45, period: 5, group: 14, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 51, symbol: "Sb", name: "Antimony", atomic_weight: 121.760, monoisotopic_mass: 120.903818, nominal_mass: 121, valences: &[3, 5], electronegativity: 2.05, atomic_radius: 1.33, period: 5, group: 15, category: Cat::Metalloid, cpk_color: METAL_VIOLET },
    ElementInfo { z: 52, symbol: "Te", name: "Tellurium", atomic_weight: 127.60, monoisotopic_mass: 129.906223, nominal_mass: 130, valences: &[2, 4, 6], electronegativity: 2.10, atomic_radius: 1.23, period: 5, group: 16, category: Cat::Metalloid, cpk_color: P_ORANGE },
    ElementInfo { z: 53, symbol: "I", name: "Iodine", atomic_weight: 126.90447, monoisotopic_mass: 126.904473, nominal_mass: 127, valences: &[1, 3, 5, 7], electronegativity: 2.66, atomic_radius: 1.15, period: 5, group: 17, category: Cat::Halogen, cpk_color: I_PURPLE },
    ElementInfo { z: 54, symbol: "Xe", name: "Xenon", atomic_weight: 131.293, monoisotopic_mass: 131.904154, nominal_mass: 132, valences: &[0, 2, 4, 6], electronegativity: 2.60, atomic_radius: 1.08, period: 5, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 55, symbol: "Cs", name: "Cesium", atomic_weight: 132.90545196, monoisotopic_mass: 132.905447, nominal_mass: 133, valences: &[1], electronegativity: 0.79, atomic_radius: 2.98, period: 6, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 56, symbol: "Ba", name: "Barium", atomic_weight: 137.327, monoisotopic_mass: 137.905241, nominal_mass: 138, valences: &[2], electronegativity: 0.89, atomic_radius: 2.53, period: 6, group: 2, category: Cat::AlkalineEarth, cpk_color: METAL_STEEL },
    ElementInfo { z: 57, symbol: "La", name: "Lanthanum", atomic_weight: 138.90547, monoisotopic_mass: 138.906348, nominal_mass: 139, valences: &[3], electronegativity: 1.10, atomic_radius: 1.95, period: 9, group: 4, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 58, symbol: "Ce", name: "Cerium", atomic_weight: 140.116, monoisotopic_mass: 139.905434, nominal_mass: 140, valences: &[3, 4], electronegativity: 1.12, atomic_radius: 1.85, period: 9, group: 5, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 59, symbol: "Pr", name: "Praseodymium", atomic_weight: 140.90766, monoisotopic_mass: 140.907648, nominal_mass: 141, valences: &[3], electronegativity: 1.13, atomic_radius: 2.47, period: 9, group: 6, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 60, symbol: "Nd", name: "Neodymium", atomic_weight: 144.242, monoisotopic_mass: 141.907719, nominal_mass: 142, valences: &[3], electronegativity: 1.14, atomic_radius: 2.06, period: 9, group: 7, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 61, symbol: "Pm", name: "Promethium", atomic_weight: 145.0, monoisotopic_mass: 144.912744, nominal_mass: 145, valences: &[3], electronegativity: 1.13, atomic_radius: 2.05, period: 9, group: 8, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 62, symbol: "Sm", name: "Samarium", atomic_weight: 150.36, monoisotopic_mass: 151.919728, nominal_mass: 152, valences: &[3, 2], electronegativity: 1.17, atomic_radius: 2.38, period: 9, group: 9, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 63, symbol: "Eu", name: "Europium", atomic_weight: 151.964, monoisotopic_mass: 152.921226, nominal_mass: 153, valences: &[3, 2], electronegativity: 1.20, atomic_radius: 2.31, period: 9, group: 10, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 64, symbol: "Gd", name: "Gadolinium", atomic_weight: 157.25, monoisotopic_mass: 157.924101, nominal_mass: 158, valences: &[3], electronegativity: 1.20, atomic_radius: 2.33, period: 9, group: 11, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 65, symbol: "Tb", name: "Terbium", atomic_weight: 158.925354, monoisotopic_mass: 158.925343, nominal_mass: 159, valences: &[3], electronegativity: 1.20, atomic_radius: 2.25, period: 9, group: 12, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 66, symbol: "Dy", name: "Dysprosium", atomic_weight: 162.500, monoisotopic_mass: 163.929171, nominal_mass: 164, valences: &[3], electronegativity: 1.22, atomic_radius: 2.28, period: 9, group: 13, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 67, symbol: "Ho", name: "Holmium", atomic_weight: 164.930328, monoisotopic_mass: 164.930319, nominal_mass: 165, valences: &[3], electronegativity: 1.23, atomic_radius: 2.26, period: 9, group: 14, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 68, symbol: "Er", name: "Erbium", atomic_weight: 167.259, monoisotopic_mass: 165.930290, nominal_mass: 166, valences: &[3], electronegativity: 1.24, atomic_radius: 2.26, period: 9, group: 15, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 69, symbol: "Tm", name: "Thulium", atomic_weight: 168.934218, monoisotopic_mass: 168.934211, nominal_mass: 169, valences: &[3], electronegativity: 1.25, atomic_radius: 2.22, period: 9, group: 16, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 70, symbol: "Yb", name: "Ytterbium", atomic_weight: 173.045, monoisotopic_mass: 173.938858, nominal_mass: 174, valences: &[3, 2], electronegativity: 1.10, atomic_radius: 2.22, period: 9, group: 17, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 71, symbol: "Lu", name: "Lutetium", atomic_weight: 174.9668, monoisotopic_mass: 174.940768, nominal_mass: 175, valences: &[3], electronegativity: 1.27, atomic_radius: 2.17, period: 9, group: 18, category: Cat::Lanthanide, cpk_color: METAL_STEEL },
    ElementInfo { z: 72, symbol: "Hf", name: "Hafnium", atomic_weight: 178.486, monoisotopic_mass: 179.946549, nominal_mass: 180, valences: &[4], electronegativity: 1.30, atomic_radius: 2.08, period: 6, group: 4, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 73, symbol: "Ta", name: "Tantalum", atomic_weight: 180.94788, monoisotopic_mass: 180.947996, nominal_mass: 181, valences: &[5], electronegativity: 1.50, atomic_radius: 2.00, period: 6, group: 5, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 74, symbol: "W", name: "Tungsten", atomic_weight: 183.84, monoisotopic_mass: 183.950933, nominal_mass: 184, valences: &[6, 4], electronegativity: 2.36, atomic_radius: 1.93, period: 6, group: 6, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 75, symbol: "Re", name: "Rhenium", atomic_weight: 186.207, monoisotopic_mass: 186.955751, nominal_mass: 187, valences: &[7, 4], electronegativity: 1.90, atomic_radius: 1.88, period: 6, group: 7, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 76, symbol: "Os", name: "Osmium", atomic_weight: 190.23, monoisotopic_mass: 191.961479, nominal_mass: 192, valences: &[4, 8], electronegativity: 2.20, atomic_radius: 1.85, period: 6, group: 8, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 77, symbol: "Ir", name: "Iridium", atomic_weight: 192.217, monoisotopic_mass: 192.962924, nominal_mass: 193, valences: &[3, 4], electronegativity: 2.20, atomic_radius: 1.80, period: 6, group: 9, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 78, symbol: "Pt", name: "Platinum", atomic_weight: 195.084, monoisotopic_mass: 194.964774, nominal_mass: 195, valences: &[2, 4], electronegativity: 2.28, atomic_radius: 1.77, period: 6, group: 10, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 79, symbol: "Au", name: "Gold", atomic_weight: 196.966570, monoisotopic_mass: 196.966552, nominal_mass: 197, valences: &[1, 3], electronegativity: 2.54, atomic_radius: 1.74, period: 6, group: 11, category: Cat::TransitionMetal, cpk_color: S_AMBER },
    ElementInfo { z: 80, symbol: "Hg", name: "Mercury", atomic_weight: 200.592, monoisotopic_mass: 201.970626, nominal_mass: 202, valences: &[2, 1], electronegativity: 2.00, atomic_radius: 1.71, period: 6, group: 12, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 81, symbol: "Tl", name: "Thallium", atomic_weight: 204.38, monoisotopic_mass: 204.974412, nominal_mass: 205, valences: &[1, 3], electronegativity: 1.62, atomic_radius: 1.56, period: 6, group: 13, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 82, symbol: "Pb", name: "Lead", atomic_weight: 207.2, monoisotopic_mass: 207.976636, nominal_mass: 208, valences: &[2, 4], electronegativity: 2.33, atomic_radius: 1.54, period: 6, group: 14, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 83, symbol: "Bi", name: "Bismuth", atomic_weight: 208.98040, monoisotopic_mass: 208.980383, nominal_mass: 209, valences: &[3, 5], electronegativity: 2.02, atomic_radius: 1.43, period: 6, group: 15, category: Cat::PostTransition, cpk_color: METAL_VIOLET },
    ElementInfo { z: 84, symbol: "Po", name: "Polonium", atomic_weight: 209.0, monoisotopic_mass: 208.982416, nominal_mass: 209, valences: &[2, 4], electronegativity: 2.00, atomic_radius: 1.35, period: 6, group: 16, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 85, symbol: "At", name: "Astatine", atomic_weight: 210.0, monoisotopic_mass: 209.987131, nominal_mass: 210, valences: &[1], electronegativity: 2.20, atomic_radius: 1.27, period: 6, group: 17, category: Cat::Halogen, cpk_color: METAL_STEEL },
    ElementInfo { z: 86, symbol: "Rn", name: "Radon", atomic_weight: 222.0, monoisotopic_mass: 222.017570, nominal_mass: 222, valences: &[0], electronegativity: 0.0, atomic_radius: 1.20, period: 6, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
    ElementInfo { z: 87, symbol: "Fr", name: "Francium", atomic_weight: 223.0, monoisotopic_mass: 223.019731, nominal_mass: 223, valences: &[1], electronegativity: 0.70, atomic_radius: 3.48, period: 7, group: 1, category: Cat::AlkaliMetal, cpk_color: METAL_VIOLET },
    ElementInfo { z: 88, symbol: "Ra", name: "Radium", atomic_weight: 226.0, monoisotopic_mass: 226.025403, nominal_mass: 226, valences: &[2], electronegativity: 0.90, atomic_radius: 2.83, period: 7, group: 2, category: Cat::AlkalineEarth, cpk_color: METAL_STEEL },
    ElementInfo { z: 89, symbol: "Ac", name: "Actinium", atomic_weight: 227.0, monoisotopic_mass: 227.027747, nominal_mass: 227, valences: &[3], electronegativity: 1.10, atomic_radius: 1.95, period: 10, group: 4, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 90, symbol: "Th", name: "Thorium", atomic_weight: 232.0377, monoisotopic_mass: 232.038050, nominal_mass: 232, valences: &[4], electronegativity: 1.30, atomic_radius: 1.80, period: 10, group: 5, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 91, symbol: "Pa", name: "Protactinium", atomic_weight: 231.03588, monoisotopic_mass: 231.035879, nominal_mass: 231, valences: &[5], electronegativity: 1.50, atomic_radius: 1.80, period: 10, group: 6, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 92, symbol: "U", name: "Uranium", atomic_weight: 238.02891, monoisotopic_mass: 238.050783, nominal_mass: 238, valences: &[6, 4], electronegativity: 1.38, atomic_radius: 1.75, period: 10, group: 7, category: Cat::Actinide, cpk_color: N_BLUE },
    ElementInfo { z: 93, symbol: "Np", name: "Neptunium", atomic_weight: 237.0, monoisotopic_mass: 237.048167, nominal_mass: 237, valences: &[5], electronegativity: 1.36, atomic_radius: 1.75, period: 10, group: 8, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 94, symbol: "Pu", name: "Plutonium", atomic_weight: 244.0, monoisotopic_mass: 244.064198, nominal_mass: 244, valences: &[4], electronegativity: 1.28, atomic_radius: 1.75, period: 10, group: 9, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 95, symbol: "Am", name: "Americium", atomic_weight: 243.0, monoisotopic_mass: 243.061373, nominal_mass: 243, valences: &[3], electronegativity: 1.30, atomic_radius: 1.75, period: 10, group: 10, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 96, symbol: "Cm", name: "Curium", atomic_weight: 247.0, monoisotopic_mass: 247.070347, nominal_mass: 247, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 11, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 97, symbol: "Bk", name: "Berkelium", atomic_weight: 247.0, monoisotopic_mass: 247.070299, nominal_mass: 247, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 12, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 98, symbol: "Cf", name: "Californium", atomic_weight: 251.0, monoisotopic_mass: 251.079580, nominal_mass: 251, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 13, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 99, symbol: "Es", name: "Einsteinium", atomic_weight: 252.0, monoisotopic_mass: 252.082972, nominal_mass: 252, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 14, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 100, symbol: "Fm", name: "Fermium", atomic_weight: 257.0, monoisotopic_mass: 257.095099, nominal_mass: 257, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 15, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 101, symbol: "Md", name: "Mendelevium", atomic_weight: 258.0, monoisotopic_mass: 258.098425, nominal_mass: 258, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 16, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 102, symbol: "No", name: "Nobelium", atomic_weight: 259.0, monoisotopic_mass: 259.101024, nominal_mass: 259, valences: &[2], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 17, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 103, symbol: "Lr", name: "Lawrencium", atomic_weight: 266.0, monoisotopic_mass: 262.109692, nominal_mass: 262, valences: &[3], electronegativity: 1.30, atomic_radius: 1.76, period: 10, group: 18, category: Cat::Actinide, cpk_color: METAL_STEEL },
    ElementInfo { z: 104, symbol: "Rf", name: "Rutherfordium", atomic_weight: 267.0, monoisotopic_mass: 267.12179, nominal_mass: 267, valences: &[4], electronegativity: 0.0, atomic_radius: 1.57, period: 7, group: 4, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 105, symbol: "Db", name: "Dubnium", atomic_weight: 268.0, monoisotopic_mass: 268.12567, nominal_mass: 268, valences: &[5], electronegativity: 0.0, atomic_radius: 1.49, period: 7, group: 5, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 106, symbol: "Sg", name: "Seaborgium", atomic_weight: 269.0, monoisotopic_mass: 269.12863, nominal_mass: 269, valences: &[6], electronegativity: 0.0, atomic_radius: 1.43, period: 7, group: 6, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 107, symbol: "Bh", name: "Bohrium", atomic_weight: 270.0, monoisotopic_mass: 270.13336, nominal_mass: 270, valences: &[7], electronegativity: 0.0, atomic_radius: 1.41, period: 7, group: 7, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 108, symbol: "Hs", name: "Hassium", atomic_weight: 277.0, monoisotopic_mass: 277.15190, nominal_mass: 277, valences: &[8], electronegativity: 0.0, atomic_radius: 1.34, period: 7, group: 8, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 109, symbol: "Mt", name: "Meitnerium", atomic_weight: 278.0, monoisotopic_mass: 278.15631, nominal_mass: 278, valences: &[3], electronegativity: 0.0, atomic_radius: 1.29, period: 7, group: 9, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 110, symbol: "Ds", name: "Darmstadtium", atomic_weight: 281.0, monoisotopic_mass: 281.16451, nominal_mass: 281, valences: &[2], electronegativity: 0.0, atomic_radius: 1.28, period: 7, group: 10, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 111, symbol: "Rg", name: "Roentgenium", atomic_weight: 282.0, monoisotopic_mass: 282.16912, nominal_mass: 282, valences: &[3], electronegativity: 0.0, atomic_radius: 1.21, period: 7, group: 11, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 112, symbol: "Cn", name: "Copernicium", atomic_weight: 285.0, monoisotopic_mass: 285.17712, nominal_mass: 285, valences: &[2], electronegativity: 0.0, atomic_radius: 1.22, period: 7, group: 12, category: Cat::TransitionMetal, cpk_color: METAL_STEEL },
    ElementInfo { z: 113, symbol: "Nh", name: "Nihonium", atomic_weight: 286.0, monoisotopic_mass: 286.18221, nominal_mass: 286, valences: &[1], electronegativity: 0.0, atomic_radius: 1.36, period: 7, group: 13, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 114, symbol: "Fl", name: "Flerovium", atomic_weight: 289.0, monoisotopic_mass: 289.19042, nominal_mass: 289, valences: &[2], electronegativity: 0.0, atomic_radius: 1.43, period: 7, group: 14, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 115, symbol: "Mc", name: "Moscovium", atomic_weight: 290.0, monoisotopic_mass: 290.19598, nominal_mass: 290, valences: &[1], electronegativity: 0.0, atomic_radius: 1.62, period: 7, group: 15, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 116, symbol: "Lv", name: "Livermorium", atomic_weight: 293.0, monoisotopic_mass: 293.20449, nominal_mass: 293, valences: &[2], electronegativity: 0.0, atomic_radius: 1.75, period: 7, group: 16, category: Cat::PostTransition, cpk_color: METAL_STEEL },
    ElementInfo { z: 117, symbol: "Ts", name: "Tennessine", atomic_weight: 294.0, monoisotopic_mass: 294.21046, nominal_mass: 294, valences: &[1], electronegativity: 0.0, atomic_radius: 1.65, period: 7, group: 17, category: Cat::Halogen, cpk_color: METAL_STEEL },
    ElementInfo { z: 118, symbol: "Og", name: "Oganesson", atomic_weight: 294.0, monoisotopic_mass: 294.21392, nominal_mass: 294, valences: &[0], electronegativity: 0.0, atomic_radius: 1.57, period: 7, group: 18, category: Cat::NobleGas, cpk_color: METAL_STEEL },
];

pub fn lookup_element(symbol: &str) -> Option<&'static ElementInfo> {
    ELEMENTS.iter().find(|e| e.symbol.eq_ignore_ascii_case(symbol))
}

/// Quick-access atoms for the left vertical Atoms toolbar
pub const QUICK_ELEMENTS: &[&str] = &[
    "C", "H", "N", "O", "F", "P", "S", "Cl", "Br", "I", "Si", "B",
];
