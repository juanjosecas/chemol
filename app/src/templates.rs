use crate::chemistry::best_sprout_angle;
use crate::model::{BondOrder, Page};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateCategory {
    Cycles,
    Chains,
    CGroups,
    Misc,
    AminoAcids,
    ProtectingGroups,
}

impl TemplateCategory {
    pub const ALL: &'static [TemplateCategory] = &[
        Self::Cycles,
        Self::Chains,
        Self::CGroups,
        Self::Misc,
        Self::AminoAcids,
        Self::ProtectingGroups,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cycles => "Cycles",
            Self::Chains => "Chains",
            Self::CGroups => "C-Groups",
            Self::Misc => "Miscellaneous",
            Self::AminoAcids => "Amino Acids",
            Self::ProtectingGroups => "Protecting Groups",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TemplateAtom {
    pub element: &'static str,
    pub x: f32, // in units of bond_length
    pub y: f32,
    pub charge: i8,
}

#[derive(Clone, Debug)]
pub struct TemplateBond {
    pub a: usize,
    pub b: usize,
    pub order: BondOrder,
}

#[derive(Clone, Debug)]
pub struct ChemTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub short_label: &'static str,
    pub category: TemplateCategory,
    pub atoms: Vec<TemplateAtom>,
    pub bonds: Vec<TemplateBond>,
    /// True if this template can fuse along an existing bond (using bond 0)
    pub ring_fusible: bool,
    /// Atom index used when attaching to an existing atom via a new bond
    pub attach_idx: usize,
}

fn a(el: &'static str, x: f32, y: f32) -> TemplateAtom {
    TemplateAtom {
        element: el,
        x,
        y,
        charge: 0,
    }
}

fn ac(el: &'static str, x: f32, y: f32, charge: i8) -> TemplateAtom {
    TemplateAtom {
        element: el,
        x,
        y,
        charge,
    }
}

fn b(i: usize, j: usize, order: BondOrder) -> TemplateBond {
    TemplateBond { a: i, b: j, order }
}

fn regular_polygon(n: usize, start_angle_deg: f32) -> Vec<(f32, f32)> {
    let r = 1.0 / (2.0 * (std::f32::consts::PI / (n as f32)).sin());
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let ang = start_angle_deg.to_radians()
            + (i as f32) * std::f32::consts::TAU / (n as f32);
        pts.push((r * ang.cos(), r * ang.sin()));
    }
    pts
}

pub fn build_template_library() -> Vec<ChemTemplate> {
    let mut list = Vec::new();

    // --- 1. CYCLES ---
    let make_ring = |id: &'static str,
                     name: &'static str,
                     short_label: &'static str,
                     n: usize,
                     start_deg: f32,
                     elems: Vec<&'static str>,
                     doubles: Vec<usize>| {
        let pts = regular_polygon(n, start_deg);
        let atoms = pts
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| a(elems.get(i).copied().unwrap_or("C"), x, y))
            .collect();
        let bonds = (0..n)
            .map(|i| {
                let ord = if doubles.contains(&i) {
                    BondOrder::Double
                } else {
                    BondOrder::Single
                };
                b(i, (i + 1) % n, ord)
            })
            .collect();
        ChemTemplate {
            id,
            name,
            short_label,
            category: TemplateCategory::Cycles,
            atoms,
            bonds,
            ring_fusible: true,
            attach_idx: 0,
        }
    };

    list.push(make_ring("benzene", "Benzene", "Ph", 6, -90.0, vec!["C"; 6], vec![0, 2, 4]));
    list.push(make_ring("cyclohexane", "Cyclohexane", "C6", 6, -90.0, vec!["C"; 6], vec![]));
    list.push(make_ring("cyclopentane", "Cyclopentane", "C5", 5, -90.0, vec!["C"; 5], vec![]));
    list.push(make_ring("cyclopentadiene", "Cyclopentadiene", "Cp", 5, -90.0, vec!["C"; 5], vec![1, 3]));
    list.push(make_ring("cyclobutane", "Cyclobutane", "C4", 4, -45.0, vec!["C"; 4], vec![]));
    list.push(make_ring("cyclopropane", "Cyclopropane", "C3", 3, -90.0, vec!["C"; 3], vec![]));
    list.push(make_ring("cycloheptane", "Cycloheptane", "C7", 7, -90.0, vec!["C"; 7], vec![]));
    list.push(make_ring("cyclooctane", "Cyclooctane", "C8", 8, -67.5, vec!["C"; 8], vec![]));
    list.push(make_ring("pyridine", "Pyridine", "Py", 6, -90.0, vec!["N", "C", "C", "C", "C", "C"], vec![0, 2, 4]));
    list.push(make_ring("furan", "Furan", "Fur", 5, -90.0, vec!["O", "C", "C", "C", "C"], vec![1, 3]));
    list.push(make_ring("thiophene", "Thiophene", "Thi", 5, -90.0, vec!["S", "C", "C", "C", "C"], vec![1, 3]));
    list.push(make_ring("pyrrole", "Pyrrole", "Pyr", 5, -90.0, vec!["N", "C", "C", "C", "C"], vec![1, 3]));

    // Naphthalene (two fused benzene rings)
    {
        let s = 30.0_f32.to_radians();
        let dx = s.cos(); // 0.866
        let dy = s.sin(); // 0.5
        let atoms = vec![
            a("C", -dx, -1.0),
            a("C", 0.0, -dy),
            a("C", 0.0, dy),
            a("C", -dx, 1.0),
            a("C", -2.0 * dx, dy),
            a("C", -2.0 * dx, -dy),
            a("C", dx, -1.0),
            a("C", 2.0 * dx, -dy),
            a("C", 2.0 * dx, dy),
            a("C", dx, 1.0),
        ];
        let bonds = vec![
            b(0, 1, BondOrder::Double),
            b(1, 2, BondOrder::Single),
            b(2, 3, BondOrder::Double),
            b(3, 4, BondOrder::Single),
            b(4, 5, BondOrder::Double),
            b(5, 0, BondOrder::Single),
            b(1, 6, BondOrder::Single),
            b(6, 7, BondOrder::Double),
            b(7, 8, BondOrder::Single),
            b(8, 9, BondOrder::Double),
            b(9, 2, BondOrder::Single),
        ];
        list.push(ChemTemplate {
            id: "naphthalene",
            name: "Naphthalene",
            short_label: "Naph",
            category: TemplateCategory::Cycles,
            atoms,
            bonds,
            ring_fusible: true,
            attach_idx: 7,
        });
    }

    // --- 2. CHAINS ---
    list.push(ChemTemplate {
        id: "tbutyl",
        name: "t-Butyl",
        short_label: "t-Bu",
        category: TemplateCategory::Chains,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("C", 0.0, -1.0),
            a("C", 0.866, 0.5),
            a("C", -0.866, 0.5),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(0, 2, BondOrder::Single),
            b(0, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "ibutyl",
        name: "i-Butyl",
        short_label: "i-Bu",
        category: TemplateCategory::Chains,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("C", 0.866, -0.5),
            a("C", 1.732, 0.0),
            a("C", 0.866, -1.5),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(1, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "vinyl",
        name: "Vinyl",
        short_label: "Vin",
        category: TemplateCategory::Chains,
        atoms: vec![a("C", 0.0, 0.0), a("C", 0.866, -0.5)],
        bonds: vec![b(0, 1, BondOrder::Double)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "allyl",
        name: "Allyl",
        short_label: "All",
        category: TemplateCategory::Chains,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("C", 0.866, -0.5),
            a("C", 1.732, 0.0),
        ],
        bonds: vec![b(0, 1, BondOrder::Single), b(1, 2, BondOrder::Double)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "ethynyl",
        name: "Ethynyl",
        short_label: "C≡C",
        category: TemplateCategory::Chains,
        atoms: vec![a("C", 0.0, 0.0), a("C", 1.0, 0.0)],
        bonds: vec![b(0, 1, BondOrder::Triple)],
        ring_fusible: false,
        attach_idx: 0,
    });

    // --- 3. C-GROUPS ---
    list.push(ChemTemplate {
        id: "carboxyl",
        name: "Carboxyl (-COOH)",
        short_label: "COOH",
        category: TemplateCategory::CGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.866, 0.5),
        ],
        bonds: vec![b(0, 1, BondOrder::Double), b(0, 2, BondOrder::Single)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "cyano",
        name: "Cyano (-CN)",
        short_label: "CN",
        category: TemplateCategory::CGroups,
        atoms: vec![a("C", 0.0, 0.0), a("N", 1.0, 0.0)],
        bonds: vec![b(0, 1, BondOrder::Triple)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "cf3",
        name: "Trifluoromethyl (-CF3)",
        short_label: "CF3",
        category: TemplateCategory::CGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("F", 0.0, -1.0),
            a("F", 0.866, 0.5),
            a("F", -0.866, 0.5),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(0, 2, BondOrder::Single),
            b(0, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "acetyl",
        name: "Acetyl (-COCH3)",
        short_label: "Ac",
        category: TemplateCategory::CGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("C", 0.866, 0.5),
        ],
        bonds: vec![b(0, 1, BondOrder::Double), b(0, 2, BondOrder::Single)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "formyl",
        name: "Formyl (-CHO)",
        short_label: "CHO",
        category: TemplateCategory::CGroups,
        atoms: vec![a("C", 0.0, 0.0), a("O", 0.866, -0.5)],
        bonds: vec![b(0, 1, BondOrder::Double)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "carbamoyl",
        name: "Carbamoyl (-CONH2)",
        short_label: "CONH2",
        category: TemplateCategory::CGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("N", 0.866, 0.5),
        ],
        bonds: vec![b(0, 1, BondOrder::Double), b(0, 2, BondOrder::Single)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "methoxycarbonyl",
        name: "Methoxycarbonyl (-COOCH3)",
        short_label: "COOMe",
        category: TemplateCategory::CGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.866, 0.5),
            a("C", 1.732, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });

    // --- 4. MISCELLANEOUS ---
    list.push(ChemTemplate {
        id: "nitro",
        name: "Nitro (-NO2)",
        short_label: "NO2",
        category: TemplateCategory::Misc,
        atoms: vec![
            ac("N", 0.0, 0.0, 1),
            a("O", 0.866, -0.5),
            ac("O", 0.866, 0.5, -1),
        ],
        bonds: vec![b(0, 1, BondOrder::Double), b(0, 2, BondOrder::Single)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "sulfo",
        name: "Sulfo (-SO3H)",
        short_label: "SO3H",
        category: TemplateCategory::Misc,
        atoms: vec![
            a("S", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.0, 1.0),
            a("O", 1.0, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Double),
            b(0, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "phosphono",
        name: "Phosphono (-PO3H2)",
        short_label: "PO3H2",
        category: TemplateCategory::Misc,
        atoms: vec![
            a("P", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.866, 0.5),
            a("O", -0.866, 0.5),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Single),
            b(0, 3, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "methoxy",
        name: "Methoxy (-OCH3)",
        short_label: "OMe",
        category: TemplateCategory::Misc,
        atoms: vec![a("O", 0.0, 0.0), a("C", 0.866, -0.5)],
        bonds: vec![b(0, 1, BondOrder::Single)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "azido",
        name: "Azido (-N3)",
        short_label: "N3",
        category: TemplateCategory::Misc,
        atoms: vec![
            a("N", 0.0, 0.0),
            ac("N", 1.0, 0.0, 1),
            ac("N", 2.0, 0.0, -1),
        ],
        bonds: vec![b(0, 1, BondOrder::Double), b(1, 2, BondOrder::Double)],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "hydroxyl",
        name: "Hydroxyl (-OH)",
        short_label: "OH",
        category: TemplateCategory::Misc,
        atoms: vec![a("O", 0.0, 0.0)],
        bonds: vec![],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "amino",
        name: "Amino (-NH2)",
        short_label: "NH2",
        category: TemplateCategory::Misc,
        atoms: vec![a("N", 0.0, 0.0)],
        bonds: vec![],
        ring_fusible: false,
        attach_idx: 0,
    });

    // --- 5. AMINO ACIDS ---
    list.push(ChemTemplate {
        id: "glycine",
        name: "Glycine (Gly)",
        short_label: "Gly",
        category: TemplateCategory::AminoAcids,
        atoms: vec![
            a("N", -0.866, 0.5),
            a("C", 0.0, 0.0),
            a("C", 0.866, 0.5),
            a("O", 0.866, 1.5),
            a("O", 1.732, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(2, 3, BondOrder::Double),
            b(2, 4, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "alanine",
        name: "Alanine (Ala)",
        short_label: "Ala",
        category: TemplateCategory::AminoAcids,
        atoms: vec![
            a("N", -0.866, 0.5),
            a("C", 0.0, 0.0),
            a("C", 0.0, -1.0),
            a("C", 0.866, 0.5),
            a("O", 0.866, 1.5),
            a("O", 1.732, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(1, 3, BondOrder::Single),
            b(3, 4, BondOrder::Double),
            b(3, 5, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "serine",
        name: "Serine (Ser)",
        short_label: "Ser",
        category: TemplateCategory::AminoAcids,
        atoms: vec![
            a("N", -0.866, 0.5),
            a("C", 0.0, 0.0),
            a("C", 0.0, -1.0),
            a("O", 0.866, -1.5),
            a("C", 0.866, 0.5),
            a("O", 0.866, 1.5),
            a("O", 1.732, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
            b(1, 4, BondOrder::Single),
            b(4, 5, BondOrder::Double),
            b(4, 6, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "cysteine",
        name: "Cysteine (Cys)",
        short_label: "Cys",
        category: TemplateCategory::AminoAcids,
        atoms: vec![
            a("N", -0.866, 0.5),
            a("C", 0.0, 0.0),
            a("C", 0.0, -1.0),
            a("S", 0.866, -1.5),
            a("C", 0.866, 0.5),
            a("O", 0.866, 1.5),
            a("O", 1.732, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
            b(1, 4, BondOrder::Single),
            b(4, 5, BondOrder::Double),
            b(4, 6, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "proline",
        name: "Proline (Pro)",
        short_label: "Pro",
        category: TemplateCategory::AminoAcids,
        atoms: vec![
            a("N", -0.5, 0.0),
            a("C", 0.5, 0.0),
            a("C", 0.81, -0.95),
            a("C", 0.0, -1.54),
            a("C", -0.81, -0.95),
            a("C", 1.366, 0.5),
            a("O", 1.366, 1.5),
            a("O", 2.232, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Single),
            b(1, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
            b(3, 4, BondOrder::Single),
            b(4, 0, BondOrder::Single),
            b(1, 5, BondOrder::Single),
            b(5, 6, BondOrder::Double),
            b(5, 7, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });

    // --- 6. PROTECTING GROUPS ---
    list.push(ChemTemplate {
        id: "boc",
        name: "Boc (t-Butyloxycarbonyl)",
        short_label: "Boc",
        category: TemplateCategory::ProtectingGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.866, 0.5),
            a("C", 1.732, 0.0),
            a("C", 1.732, -1.0),
            a("C", 2.598, 0.5),
            a("C", 1.732, 1.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
            b(3, 4, BondOrder::Single),
            b(3, 5, BondOrder::Single),
            b(3, 6, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "tosyl",
        name: "Tosyl (Ts)",
        short_label: "Ts",
        category: TemplateCategory::ProtectingGroups,
        atoms: vec![
            a("S", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("O", 0.0, 1.0),
            a("C", 1.0, 0.0),
            a("C", 1.5, -0.866),
            a("C", 2.5, -0.866),
            a("C", 3.0, 0.0),
            a("C", 2.5, 0.866),
            a("C", 1.5, 0.866),
            a("C", 4.0, 0.0),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Double),
            b(0, 3, BondOrder::Single),
            b(3, 4, BondOrder::Double),
            b(4, 5, BondOrder::Single),
            b(5, 6, BondOrder::Double),
            b(6, 7, BondOrder::Single),
            b(7, 8, BondOrder::Double),
            b(8, 3, BondOrder::Single),
            b(6, 9, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });
    list.push(ChemTemplate {
        id: "trifluoroacetyl",
        name: "Trifluoroacetyl (TFA)",
        short_label: "TFA",
        category: TemplateCategory::ProtectingGroups,
        atoms: vec![
            a("C", 0.0, 0.0),
            a("O", 0.0, -1.0),
            a("C", 0.866, 0.5),
            a("F", 1.732, 0.0),
            a("F", 0.866, 1.5),
            a("F", 1.5, 1.1),
        ],
        bonds: vec![
            b(0, 1, BondOrder::Double),
            b(0, 2, BondOrder::Single),
            b(2, 3, BondOrder::Single),
            b(2, 4, BondOrder::Single),
            b(2, 5, BondOrder::Single),
        ],
        ring_fusible: false,
        attach_idx: 0,
    });

    list
}

/// Quick-access template IDs displayed on the right vertical toolbar.
pub const QUICK_TEMPLATE_IDS: &[&str] = &[
    "benzene",
    "cyclohexane",
    "cyclopentane",
    "cyclobutane",
    "cyclopropane",
    "cycloheptane",
    "naphthalene",
    "pyridine",
    "carboxyl",
    "nitro",
    "tbutyl",
    "cf3",
    "cyano",
    "sulfo",
];

/// Place a template onto empty canvas centered at `(cx, cy)`.
pub fn place_template_free(
    page: &mut Page,
    tpl: &ChemTemplate,
    cx: f32,
    cy: f32,
    bond_len: f32,
) -> Vec<u64> {
    let mut ids = Vec::with_capacity(tpl.atoms.len());
    for ta in &tpl.atoms {
        let id = page.add_atom(ta.element, cx + ta.x * bond_len, cy + ta.y * bond_len);
        if ta.charge != 0 {
            if let Some(atom) = page.find_atom_mut(id) {
                atom.charge = ta.charge;
            }
        }
        ids.push(id);
    }
    for tb in &tpl.bonds {
        if let (Some(&ia), Some(&ib)) = (ids.get(tb.a), ids.get(tb.b)) {
            page.add_bond(ia, ib, tb.order);
        }
    }
    ids
}

/// Attach a template to an existing atom via a new single bond along the cleanest sprout angle.
pub fn attach_template_to_atom(
    page: &mut Page,
    tpl: &ChemTemplate,
    host_atom_id: u64,
    bond_len: f32,
) -> Vec<u64> {
    let Some(host) = page.find_atom(host_atom_id).cloned() else {
        return Vec::new();
    };
    let ang = best_sprout_angle(page, host_atom_id);
    let ax = host.x + ang.cos() * bond_len;
    let ay = host.y + ang.sin() * bond_len;

    // Compute template's natural outward vector from attach_idx to its centroid
    let att = &tpl.atoms[tpl.attach_idx];
    let mut tcx = 0.0;
    let mut tcy = 0.0;
    for ta in &tpl.atoms {
        tcx += ta.x;
        tcy += ta.y;
    }
    tcx /= tpl.atoms.len().max(1) as f32;
    tcy /= tpl.atoms.len().max(1) as f32;

    let vx = tcx - att.x;
    let vy = tcy - att.y;
    let base_ang = if vx.hypot(vy) > 1e-3 {
        vy.atan2(vx)
    } else {
        0.0
    };
    let rot = ang - base_ang;
    let (sr, cr) = rot.sin_cos();

    let mut ids = Vec::with_capacity(tpl.atoms.len());
    for ta in &tpl.atoms {
        let dx = (ta.x - att.x) * bond_len;
        let dy = (ta.y - att.y) * bond_len;
        let rx = ax + dx * cr - dy * sr;
        let ry = ay + dx * sr + dy * cr;
        let id = page.add_atom(ta.element, rx, ry);
        if ta.charge != 0 {
            if let Some(atom) = page.find_atom_mut(id) {
                atom.charge = ta.charge;
            }
        }
        ids.push(id);
    }
    for tb in &tpl.bonds {
        if let (Some(&ia), Some(&ib)) = (ids.get(tb.a), ids.get(tb.b)) {
            page.add_bond(ia, ib, tb.order);
        }
    }
    if let Some(&attach_new) = ids.get(tpl.attach_idx) {
        page.add_bond(host_atom_id, attach_new, BondOrder::Single);
    }
    ids
}

/// Fuse a ring template along an existing bond `(a1, a2)` on the outward side!
pub fn fuse_template_on_bond(
    page: &mut Page,
    tpl: &ChemTemplate,
    bond_id: u64,
    click_x: f32,
    click_y: f32,
) -> Vec<u64> {
    if !tpl.ring_fusible || tpl.bonds.is_empty() || tpl.atoms.len() < 3 {
        return Vec::new();
    }
    let Some(bond) = page.find_bond(bond_id).cloned() else {
        return Vec::new();
    };
    let (Some(h1), Some(h2)) = (page.find_atom(bond.a).cloned(), page.find_atom(bond.b).cloned())
    else {
        return Vec::new();
    };

    let b0 = &tpl.bonds[0];
    let p0 = &tpl.atoms[b0.a];
    let p1 = &tpl.atoms[b0.b];

    // Template edge vector
    let tvx = p1.x - p0.x;
    let tvy = p1.y - p0.y;
    let tlen = tvx.hypot(tvy).max(1e-4);

    // Host bond vector
    let hvx = h2.x - h1.x;
    let hvy = h2.y - h1.y;
    let hlen = hvx.hypot(hvy).max(1e-4);
    let scale = hlen / tlen;

    // Template centroid side relative to template edge (p0 -> p1)
    let tcx: f32 = tpl.atoms.iter().map(|x| x.x).sum::<f32>() / tpl.atoms.len() as f32;
    let tcy: f32 = tpl.atoms.iter().map(|x| x.y).sum::<f32>() / tpl.atoms.len() as f32;
    let t_side = tvx * (tcy - p0.y) - tvy * (tcx - p0.x);

    // Desired host side: away from existing neighbors of h1/h2, or toward click point if clearer
    let mut ncx = 0.0;
    let mut ncy = 0.0;
    let mut ncnt = 0.0;
    for (nid, _) in page.neighbors(h1.id).into_iter().chain(page.neighbors(h2.id)) {
        if nid == h1.id || nid == h2.id {
            continue;
        }
        if let Some(na) = page.find_atom(nid) {
            ncx += na.x;
            ncy += na.y;
            ncnt += 1.0;
        }
    }
    let desired_side = if ncnt > 0.0 {
        ncx /= ncnt;
        ncy /= ncnt;
        // Put new ring on OPPOSITE side of existing neighbors
        -(hvx * (ncy - h1.y) - hvy * (ncx - h1.x))
    } else {
        hvx * (click_y - h1.y) - hvy * (click_x - h1.x)
    };

    let flip_y = (t_side * desired_side) < 0.0;
    let rot = hvy.atan2(hvx) - tvy.atan2(tvx);
    let (sr, cr) = rot.sin_cos();

    // Local frame transform: map p0 -> h1, p1 -> h2
    let mut ids = vec![0u64; tpl.atoms.len()];
    ids[b0.a] = h1.id;
    ids[b0.b] = h2.id;

    let mut created = Vec::new();
    for (idx, ta) in tpl.atoms.iter().enumerate() {
        if idx == b0.a || idx == b0.b {
            continue;
        }
        // Express ta in edge-aligned coordinates of (p0 -> p1)
        let ux = tvx / tlen;
        let uy = tvy / tlen;
        let nx = -uy;
        let ny = ux;
        let rel_x = ta.x - p0.x;
        let rel_y = ta.y - p0.y;
        let along = rel_x * ux + rel_y * uy;
        let perp = (rel_x * nx + rel_y * ny) * if flip_y { -1.0 } else { 1.0 };

        // Map into host edge frame (h1 -> h2)
        let hux = hvx / hlen;
        let huy = hvy / hlen;
        let hnx = -huy;
        let hny = hux;
        let wx = h1.x + (along * hux + perp * hnx) * scale;
        let wy = h1.y + (along * huy + perp * hny) * scale;
        let _ = (sr, cr); // kept clean via orthonormal frame

        let id = page.add_atom(ta.element, wx, wy);
        ids[idx] = id;
        created.push(id);
    }

    for (bi, tb) in tpl.bonds.iter().enumerate() {
        if bi == 0 {
            continue;
        }
        page.add_bond(ids[tb.a], ids[tb.b], tb.order);
    }
    created
}
