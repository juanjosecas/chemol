use std::collections::{HashMap, HashSet};

use crate::aromaticity::kekule_double_bonds;
use crate::chemistry::{
    bond_order_sum, calculate_properties, default_hydrogens, implicit_hydrogens,
};
use crate::elements::lookup_element;
use crate::graph::Graph;
use crate::model::{
    Atom, BondOrder, BondStereo, Document, Page,
    RadicalKind, StructureStyle, DEFAULT_BOND_LENGTH,
};
use crate::selection::insert;
use crate::stereo::{
    arrange, center_neighbours, double_bond_ends, perceive, smallest_ring_sizes, Center, DoubleBond, Stereo,
    IMPLICIT,
};

/// Atoms added by reading a SMILES string.
#[derive(Clone, Debug, Default)]
pub struct SmilesImport {
    pub ids: Vec<u64>,
    /// Stereo elements in the string that the drawing does not show.
    pub lost_stereo: usize,
}

/// Parse a SMILES string and add the molecule to a page, drawn around a center.
/// The page is left unchanged when the string is invalid.
pub fn import_smiles(
    page: &mut Page,
    smiles: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<SmilesImport, String> {
    let mut part = Page::new("");
    let (stereo, unread) = parse_smiles(&mut part, smiles)?;
    let missing = arrange(&mut part, &stereo, [center_x, center_y], bond_len);
    let added = insert(page, &part, egui::Vec2::ZERO);
    let ids = page.atoms.iter().map(|a| a.id).filter(|id| added.atoms.contains(id)).collect();
    Ok(SmilesImport { ids, lost_stereo: unread + missing })
}

/// Neighbour of an atom in the order in which the string lists them.
#[derive(Clone, Copy, PartialEq)]
enum Listed {
    Atom(u64),
    Hydrogen,
    /// Ring bond that is still open, by its serial number.
    Open(usize),
}

struct OpenRing {
    atom: u64,
    order: Option<BondOrder>,
    slash: Option<bool>,
    serial: usize,
}

#[derive(Default)]
struct SmilesReader {
    aromatic: HashSet<u64>,
    /// Aromatic bonds inferred between two lowercase atoms, not written as ':'.
    inferred: Vec<(u64, u64)>,
    listed: HashMap<u64, Vec<Listed>>,
    /// Bonds written with '/' (true) or '\\' (false), from the first atom to the second.
    slashes: Vec<(u64, u64, bool)>,
    previous: Option<u64>,
    order: Option<BondOrder>,
    slash: Option<bool>,
}

impl SmilesReader {
    fn connect(&mut self, page: &mut Page, a: u64, b: u64, order: Option<BondOrder>) {
        let order = order.unwrap_or_else(|| {
            if self.aromatic.contains(&a) && self.aromatic.contains(&b) {
                self.inferred.push((a, b));
                BondOrder::Aromatic
            } else {
                BondOrder::Single
            }
        });
        page.add_bond(a, b, order);
    }

    /// Link a new atom to the previous one and make it the current one.
    fn attach(&mut self, page: &mut Page, id: u64) {
        let list = self.listed.entry(id).or_default();
        if let Some(p) = self.previous {
            // The preceding atom comes before any hydrogen of the bracket
            list.insert(0, Listed::Atom(p));
            self.listed.entry(p).or_default().push(Listed::Atom(id));
            let order = self.order.take();
            self.connect(page, p, id, order);
            if let Some(up) = self.slash {
                self.slashes.push((p, id, up));
            }
        }
        self.previous = Some(id);
        self.order = None;
        self.slash = None;
    }
}

/// Read the atoms, bonds and stereochemistry of a SMILES string, without coordinates.
/// Also returns how many stereo marks have a meaning this reader does not support.
fn parse_smiles(page: &mut Page, smiles: &str) -> Result<(Stereo, usize), String> {
    // SMILES stops at whitespace (a name may follow)
    let Some(s) = smiles.split_whitespace().next() else {
        return Err("SMILES string is empty.".into());
    };
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut stack: Vec<Option<u64>> = Vec::new();
    let mut open: HashMap<u32, OpenRing> = HashMap::new();
    let mut serial = 0;
    let mut r = SmilesReader::default();
    let mut declared_h: Vec<(u64, u8)> = Vec::new();
    let mut chirality: Vec<(u64, bool)> = Vec::new();
    let mut unread = 0;

    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '.' => {
                r.previous = None;
                r.order = None;
                r.slash = None;
                i += 1;
            }
            '(' => {
                if r.previous.is_none() {
                    return Err(format!("Unexpected '(' at position {}", i));
                }
                stack.push(r.previous);
                i += 1;
            }
            ')' => {
                r.previous = stack.pop().ok_or_else(|| format!("Unexpected ')' at position {}", i))?;
                r.order = None;
                i += 1;
            }
            '-' | '=' | '#' | ':' | '/' | '\\' => {
                r.order = match ch {
                    '=' => Some(BondOrder::Double),
                    '#' => Some(BondOrder::Triple),
                    ':' => Some(BondOrder::Aromatic),
                    '-' => Some(BondOrder::Single),
                    // A direction says nothing about aromaticity: "N=c1/sccn1"
                    _ => None,
                };
                r.slash = match ch {
                    '/' => Some(true),
                    '\\' => Some(false),
                    _ => None,
                };
                i += 1;
            }
            '%' | '0'..='9' => {
                let digit = |k: usize| chars.get(k).and_then(|c| c.to_digit(10));
                let number = if ch == '%' {
                    let (Some(a), Some(b)) = (digit(i + 1), digit(i + 2)) else {
                        return Err("Invalid % ring number".into());
                    };
                    i += 3;
                    a * 10 + b
                } else {
                    i += 1;
                    ch.to_digit(10).unwrap_or(0)
                };
                let Some(cur) = r.previous else {
                    return Err(format!("Ring digit {} without preceding atom", number));
                };
                let (order, slash) = (r.order.take(), r.slash.take());
                if let Some(start) = open.remove(&number) {
                    let known = page.neighbors(cur).iter().any(|(n, _)| *n == start.atom);
                    if start.atom == cur || known {
                        return Err(format!("Ring {} joins atoms that are already bonded", number));
                    }
                    let list = r.listed.entry(start.atom).or_default();
                    if let Some(slot) = list.iter_mut().find(|l| **l == Listed::Open(start.serial)) {
                        *slot = Listed::Atom(cur);
                    }
                    r.listed.entry(cur).or_default().push(Listed::Atom(start.atom));
                    r.connect(page, start.atom, cur, order.or(start.order));
                    if let Some(up) = start.slash {
                        r.slashes.push((start.atom, cur, up));
                    } else if let Some(up) = slash {
                        r.slashes.push((cur, start.atom, up));
                    }
                } else {
                    serial += 1;
                    r.listed.entry(cur).or_default().push(Listed::Open(serial));
                    open.insert(number, OpenRing { atom: cur, order, slash, serial });
                }
            }
            '[' => {
                let Some(length) = chars[i..].iter().position(|c| *c == ']') else {
                    return Err("Unclosed '[' in SMILES".into());
                };
                let inner: String = chars[i + 1..i + length].iter().collect();
                i += length + 1;
                let parsed = parse_bracket_atom(&inner)?;
                let id = page.add_atom(parsed.element, 0.0, 0.0);
                if let Some(a) = page.find_atom_mut(id) {
                    a.isotope = parsed.isotope;
                    a.charge = parsed.charge;
                    a.map_number = parsed.map_number;
                }
                declared_h.push((id, parsed.hydrogens));
                if parsed.aromatic {
                    r.aromatic.insert(id);
                }
                match parsed.chirality {
                    Chirality::None => {}
                    Chirality::Tetrahedral { clockwise } => chirality.push((id, clockwise)),
                    Chirality::Other => unread += 1,
                }
                if parsed.hydrogens == 1 {
                    r.listed.entry(id).or_default().push(Listed::Hydrogen);
                }
                r.attach(page, id);
            }
            _ if ch.is_ascii_alphabetic() => {
                let (element, aromatic, length) = parse_organic_atom(&chars[i..])?;
                i += length;
                let id = page.add_atom(element, 0.0, 0.0);
                if aromatic {
                    r.aromatic.insert(id);
                }
                r.attach(page, id);
            }
            _ => {
                return Err(format!("Unsupported character '{}' at position {}", ch, i));
            }
        }
    }

    if page.atoms.is_empty() {
        return Err("No atoms parsed from SMILES.".into());
    }
    if !stack.is_empty() {
        return Err("A '(' is never closed".into());
    }
    if let Some(number) = open.keys().min() {
        return Err(format!("Ring {} is opened but never closed", number));
    }

    // Two aromatic rings joined without '-' (c1ccccc1c1ccccc1) are linked by a single bond
    for (a, b) in std::mem::take(&mut r.inferred) {
        if !connected_without_bond(page, a, b) {
            page.add_bond(a, b, BondOrder::Single);
        }
    }
    // Declared last, because adding bonds returns atoms to automatic hydrogen counting
    for (id, h) in declared_h {
        if let Some(a) = page.find_atom_mut(id) {
            a.explicit_h = Some(h);
        }
    }
    let graph = Graph::new(page);
    let (stereo, meaningless) = r.stereo(&graph, &chirality);
    Ok((stereo, unread + meaningless))
}

impl SmilesReader {
    /// Turn the marks of the string into configurations. Counts those that cannot be kept.
    fn stereo(&self, graph: &Graph, chirality: &[(u64, bool)]) -> (Stereo, usize) {
        let index: HashMap<u64, usize> = graph.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut stereo = Stereo::default();
        let mut unread = 0;
        for (id, clockwise) in chirality {
            let atom = index[id];
            let listed = self.listed.get(id).map_or(&[][..], Vec::as_slice);
            let mut order: Vec<usize> = listed
                .iter()
                .map(|l| if let Listed::Atom(n) = l { index[n] } else { IMPLICIT })
                .collect();
            if order.len() == 3 && !order.contains(&IMPLICIT) {
                // A lone pair takes the place a hydrogen would have
                let first_has_none = !listed.iter().any(|l| matches!(l, Listed::Atom(n) if n < id));
                order.insert(usize::from(!first_has_none), IMPLICIT);
            }
            match <[usize; 4]>::try_from(order) {
                Ok(neighbours) if center_neighbours(graph, atom).is_some() => {
                    stereo.centers.insert(atom, Center { neighbours, clockwise: *clockwise });
                }
                _ => unread += 1,
            }
        }

        let sizes = smallest_ring_sizes(graph, &graph.rings());
        let slash = |end: usize, sub: usize| {
            self.slashes.iter().find_map(|(first, second, up)| match (index[first], index[second]) {
                // "F/C" puts F below C and "C/F" puts F above C
                (a, b) if (a, b) == (end, sub) => Some(*up),
                (a, b) if (a, b) == (sub, end) => Some(!*up),
                _ => None,
            })
        };
        for (bond, link) in graph.links.iter().enumerate().filter(|(_, l)| l.order == 2) {
            let Some(ends) = double_bond_ends(graph, bond, sizes[bond]) else { continue };
            let marked = |end: usize, subs: &[usize]| subs.iter().find_map(|&s| Some((s, slash(end, s)?)));
            if let (Some((s, a)), Some((t, b))) = (marked(link.a, &ends[0]), marked(link.b, &ends[1])) {
                stereo.doubles.insert(bond, DoubleBond { refs: [s, t], together: a == b });
            }
        }
        (stereo, unread)
    }
}

/// Whether `a` and `b` stay connected once the bond between them is removed (it is in a ring).
fn connected_without_bond(page: &Page, a: u64, b: u64) -> bool {
    let mut seen = HashSet::from([a]);
    let mut stack = vec![a];
    while let Some(u) = stack.pop() {
        for (v, _) in page.neighbors(u) {
            if (u == a && v == b) || !seen.insert(v) {
                continue;
            }
            if v == b {
                return true;
            }
            stack.push(v);
        }
    }
    false
}

fn parse_organic_atom(slice: &[char]) -> Result<(String, bool, usize), String> {
    let c0 = slice[0];
    if c0.is_ascii_lowercase() {
        let el = match c0 {
            'b' => "B",
            'c' => "C",
            'n' => "N",
            'o' => "O",
            'p' => "P",
            's' => "S",
            _ => return Err(format!("Unknown aromatic atom '{}'", c0)),
        };
        return Ok((el.into(), true, 1));
    }
    if slice.len() >= 2 && slice[1].is_ascii_lowercase() {
        let two: String = [c0, slice[1]].iter().collect();
        if matches!(two.as_str(), "Cl" | "Br" | "Si" | "Se" | "As" | "Na" | "Li" | "Mg" | "Ca" | "Fe" | "Zn" | "Cu") {
            return Ok((two, false, 2));
        }
    }
    if lookup_element(&c0.to_string()).is_none() {
        return Err(format!("Unknown element '{}'", c0));
    }
    Ok((c0.to_string(), false, 1))
}

struct BracketAtom {
    element: String,
    aromatic: bool,
    isotope: Option<u16>,
    hydrogens: u8,
    charge: i8,
    map_number: Option<u32>,
    chirality: Chirality,
}

#[derive(Clone, Copy)]
enum Chirality {
    None,
    Tetrahedral { clockwise: bool },
    /// Allenes, square planar, trigonal bipyramidal and octahedral centres.
    Other,
}

/// Parse the inside of a bracket atom: isotope, symbol, chirality, hydrogens, charge, atom class.
fn parse_bracket_atom(inner: &str) -> Result<BracketAtom, String> {
    let invalid = || format!("Invalid bracket atom '[{}]'", inner);
    let cs: Vec<char> = inner.chars().collect();
    let mut i = 0;
    let number = |i: &mut usize| -> Option<u32> {
        let start = *i;
        while *i < cs.len() && cs[*i].is_ascii_digit() {
            *i += 1;
        }
        cs[start..*i].iter().collect::<String>().parse().ok()
    };

    let isotope = number(&mut i).and_then(|n| u16::try_from(n).ok()).filter(|n| *n > 0);

    let first = *cs.get(i).filter(|c| c.is_ascii_alphabetic()).ok_or_else(invalid)?;
    let aromatic = first.is_ascii_lowercase();
    let mut element = first.to_ascii_uppercase().to_string();
    i += 1;
    if let Some(c) = cs.get(i).filter(|c| c.is_ascii_lowercase()) {
        element.push(*c);
        i += 1;
    }
    if lookup_element(&element).is_none() {
        return Err(format!("Unknown element '{}' in '[{}]'", element, inner));
    }

    let mut chirality = Chirality::None;
    if cs.get(i) == Some(&'@') {
        i += 1;
        let double = cs.get(i) == Some(&'@');
        i += usize::from(double);
        chirality = Chirality::Tetrahedral { clockwise: double };
        let class: String = cs[i..].iter().take(2).collect();
        if matches!(class.as_str(), "TH" | "AL" | "SP" | "TB" | "OH") {
            i += 2;
            let arrangement = number(&mut i).ok_or_else(invalid)?;
            chirality = match class.as_str() {
                "TH" => Chirality::Tetrahedral { clockwise: arrangement == 2 },
                _ => Chirality::Other,
            };
        }
    }

    let mut hydrogens = 0;
    if cs.get(i) == Some(&'H') {
        i += 1;
        hydrogens = number(&mut i).unwrap_or(1).min(8) as u8;
    }

    let mut charge = 0i32;
    while let Some(sign) = cs.get(i).and_then(|c| match c {
        '+' => Some(1),
        '-' => Some(-1),
        _ => None,
    }) {
        i += 1;
        charge += sign * number(&mut i).unwrap_or(1).min(8) as i32;
    }

    let mut map_number = None;
    if cs.get(i) == Some(&':') {
        i += 1;
        map_number = Some(number(&mut i).ok_or_else(invalid)?).filter(|n| *n > 0);
    }
    if i != cs.len() {
        return Err(invalid());
    }
    Ok(BracketAtom {
        element,
        aromatic,
        isotope,
        hydrogens,
        charge: charge.clamp(-8, 8) as i8,
        map_number,
        chirality,
    })
}

/// Canonical SMILES of the current page (or selected atoms), with stereochemistry.
pub fn export_smiles(page: &Page, selected: &HashSet<u64>) -> String {
    let graph = Graph::new(page);
    let (stereo, _) = perceive(page, &graph, &graph.rings());
    let scope: Vec<bool> = page.atoms.iter().map(|a| selected.is_empty() || selected.contains(&a.id)).collect();
    let map_numbers: Vec<Option<u32>> = page.atoms.iter().map(|a| a.map_number).collect();
    crate::canon::smiles(&graph, &scope, &map_numbers, &stereo)
}

/// Largest atom or bond count that fits the three-digit V2000 counts line.
const V2000_MAX: usize = 999;

/// Export current page to Standard InChI and InChIKey using `chemomer`.
#[allow(dead_code)]
pub fn export_inchi(page: &Page) -> Result<(String, String), String> {
    let mol = export_mol_v2000(page)?;
    let engine = chemomer::Engine::from_molfile(&mol).map_err(|e| e.to_string())?;
    let inchi = engine.inchi_string().map_err(|e| e.to_string())?;
    let key = engine.inchikey().map_err(|e| e.to_string())?;
    Ok((inchi, key))
}

/// Import a Reaction SMILES (`reactants>agents>products` or `reactants>>products`) onto `page`.
#[allow(dead_code)]
pub fn import_reaction_smiles(
    page: &mut Page,
    rxn_smiles: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    let parts: Vec<&str> = rxn_smiles.trim().split('>').collect();
    if parts.len() != 3 {
        return Err("Reaction SMILES must have the form 'reactants>agents>products'.".into());
    }
    let reactants: Vec<&str> = parts[0].split('.').filter(|s| !s.trim().is_empty()).collect();
    let products: Vec<&str> = parts[2].split('.').filter(|s| !s.trim().is_empty()).collect();
    if reactants.is_empty() && products.is_empty() {
        return Err("Reaction SMILES contains no reactants or products.".into());
    }

    let mut all_ids = Vec::new();
    let step_x = bond_len * 4.5_f32;
    let total_items = reactants.len() + products.len() + 1;
    let start_x = center_x - ((total_items as f32 - 1.0_f32) * 0.5_f32) * step_x;
    let mut cursor_x = start_x;

    for (i, smi) in reactants.iter().enumerate() {
        if i > 0 {
            let plus_id = page.alloc_id();
            page.pluses.push(crate::model::ReactionPlus {
                id: plus_id,
                x: cursor_x - step_x * 0.5_f32,
                y: center_y,
            });
        }
        let ids = import_smiles(page, smi, cursor_x, center_y, bond_len)?;
        all_ids.extend(ids.ids);
        cursor_x += step_x;
    }

    let arrow_id = page.alloc_id();
    page.arrows.push(crate::model::ReactionArrow {
        id: arrow_id,
        x1: cursor_x - step_x * 0.35_f32,
        y1: center_y,
        x2: cursor_x + step_x * 0.35_f32,
        y2: center_y,
        kind: crate::model::ArrowKind::Forward,
        above_text: String::new(),
        below_text: String::new(),
    });
    cursor_x += step_x;

    for (i, smi) in products.iter().enumerate() {
        if i > 0 {
            let plus_id = page.alloc_id();
            page.pluses.push(crate::model::ReactionPlus {
                id: plus_id,
                x: cursor_x - step_x * 0.5_f32,
                y: center_y,
            });
        }
        let ids = import_smiles(page, smi, cursor_x, center_y, bond_len)?;
        all_ids.extend(ids.ids);
        cursor_x += step_x;
    }

    Ok(all_ids)
}

/// Import an MDL RXNfile (`$RXN`) onto `page`.
#[allow(dead_code)]
pub fn import_rxn(
    page: &mut Page,
    rxn_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    let mut lines = rxn_text.lines();
    let first = lines.next().unwrap_or("");
    if !first.starts_with("$RXN") {
        return Err("Not an MDL RXN file (missing $RXN header).".into());
    }
    // Skip 3 header lines (name, program/date, comment)
    let _ = (lines.next(), lines.next(), lines.next());
    let counts = lines.next().ok_or("Missing RXN counts line.")?;
    let n_reactants: usize = counts.get(0..3).unwrap_or("").trim().parse().unwrap_or(0);
    let n_products: usize = counts.get(3..6).unwrap_or("").trim().parse().unwrap_or(0);

    let mol_blocks: Vec<&str> = rxn_text.split("$MOL").skip(1).collect();
    if mol_blocks.len() < n_reactants + n_products {
        return Err("RXN file truncated before end of $MOL blocks.".into());
    }

    let mut all_ids = Vec::new();
    let step_x = bond_len * 4.5_f32;
    let total_items = n_reactants + n_products + 1;
    let mut cursor_x = center_x - ((total_items as f32 - 1.0_f32) * 0.5_f32) * step_x;

    for (i, block) in mol_blocks.iter().take(n_reactants).enumerate() {
        if i > 0 {
            let plus_id = page.alloc_id();
            page.pluses.push(crate::model::ReactionPlus {
                id: plus_id,
                x: cursor_x - step_x * 0.5_f32,
                y: center_y,
            });
        }
        let trimmed = block.trim_start_matches(['\r', '\n']);
        let ids = import_mol_v2000(page, trimmed, cursor_x, center_y, bond_len)?;
        all_ids.extend(ids);
        cursor_x += step_x;
    }

    let arrow_id = page.alloc_id();
    page.arrows.push(crate::model::ReactionArrow {
        id: arrow_id,
        x1: cursor_x - step_x * 0.35_f32,
        y1: center_y,
        x2: cursor_x + step_x * 0.35_f32,
        y2: center_y,
        kind: crate::model::ArrowKind::Forward,
        above_text: String::new(),
        below_text: String::new(),
    });
    cursor_x += step_x;

    for (i, block) in mol_blocks
        .iter()
        .skip(n_reactants)
        .take(n_products)
        .enumerate()
    {
        if i > 0 {
            let plus_id = page.alloc_id();
            page.pluses.push(crate::model::ReactionPlus {
                id: plus_id,
                x: cursor_x - step_x * 0.5_f32,
                y: center_y,
            });
        }
        let trimmed = block.trim_start_matches(['\r', '\n']);
        let ids = import_mol_v2000(page, trimmed, cursor_x, center_y, bond_len)?;
        all_ids.extend(ids);
        cursor_x += step_x;
    }

    Ok(all_ids)
}

/// Export current page to MDL Molfile V2000 (.mol) format.
/// Aromatic bonds are written in a Kekulé form, because type 4 is reserved for queries.
pub fn export_mol_v2000(page: &Page) -> Result<String, String> {
    if page.atoms.len() > V2000_MAX || page.bonds.len() > V2000_MAX {
        return export_mol_v3000(page);
    }
    let kekule = kekule_double_bonds(page, None);
    let mut out = String::new();
    out.push_str(&format!("{}\n", page.name.replace(['\r', '\n'], " ")));
    out.push_str("  CheMol 1.0            2D\n\n");
    out.push_str(&format!(
        "{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        page.atoms.len(),
        page.bonds.len()
    ));

    let scale = 1.5 / DEFAULT_BOND_LENGTH;
    let mut id_to_idx: HashMap<u64, usize> = HashMap::new();
    let cx = if page.atoms.is_empty() {
        0.0
    } else {
        page.atoms.iter().map(|a| a.x).sum::<f32>() / page.atoms.len() as f32
    };
    let cy = if page.atoms.is_empty() {
        0.0
    } else {
        page.atoms.iter().map(|a| a.y).sum::<f32>() / page.atoms.len() as f32
    };

    for (idx, a) in page.atoms.iter().enumerate() {
        id_to_idx.insert(a.id, idx + 1);
        let x = (a.x - cx) * scale;
        let y = -(a.y - cy) * scale; // MOL Y is up
        let z = a.z * scale;
        let chg_code = match a.charge {
            3 => 1,
            2 => 2,
            1 => 3,
            -1 => 5,
            -2 => 6,
            -3 => 7,
            _ => 0,
        };
        // The valence field is only needed when readers would infer another hydrogen count
        let h = implicit_hydrogens(page, a);
        let mut automatic = a.clone();
        automatic.explicit_valence = None;
        let valence = if a.custom_label.is_some() || h == default_hydrogens(&automatic, bond_order_sum(page, a.id)) {
            0
        } else {
            match bond_order_sum(page, a.id) + h as i32 {
                0 => 15, // V2000 code for a valence of zero
                v => v.min(14),
            }
        };
        out.push_str(&format!(
            "{:>10.4}{:>10.4}{:>10.4} {:<3} 0{:>3}  0  0  0{:>3}  0  0  0  0  0  0\n",
            x, y, z, a.element, chg_code, valence
        ));
    }

    for b in &page.bonds {
        let (Some(&i1), Some(&i2)) = (id_to_idx.get(&b.a), id_to_idx.get(&b.b)) else {
            continue;
        };
        let btype = match b.order {
            BondOrder::Single => 1,
            BondOrder::Double => 2,
            BondOrder::Triple => 3,
            BondOrder::Aromatic if kekule.contains(&b.id) => 2,
            BondOrder::Aromatic => 1,
            BondOrder::Coordinating => 1,
        };
        let stereo = match b.stereo {
            BondStereo::None => 0,
            BondStereo::UpWedge => 1,
            // Cis or trans, either one
            BondStereo::UndefinedWavy if b.order == BondOrder::Double => 3,
            BondStereo::UndefinedWavy => 4,
            BondStereo::DownHash => 6,
        };
        out.push_str(&format!("{:>3}{:>3}{:>3}{:>3}  0  0  0\n", i1, i2, btype, stereo));
    }

    push_atom_property(&mut out, "CHG", page, |a| (a.charge != 0).then_some(a.charge as i32));
    push_atom_property(&mut out, "RAD", page, |a| match a.radical {
        RadicalKind::None => None,
        RadicalKind::SingletBiradical => Some(1),
        RadicalKind::Monoradical | RadicalKind::RadicalCation | RadicalKind::RadicalAnion => Some(2),
        RadicalKind::TripletBiradical => Some(3),
    });
    push_atom_property(&mut out, "ISO", page, |a| a.isotope.map(i32::from));
    out.push_str("M  END\n");
    Ok(out)
}

/// Append `M  <tag>` property lines (at most eight atoms each) for the atoms that have a value.
fn push_atom_property(out: &mut String, tag: &str, page: &Page, value: impl Fn(&Atom) -> Option<i32>) {
    let entries: Vec<(usize, i32)> = page
        .atoms
        .iter()
        .enumerate()
        .filter_map(|(i, a)| value(a).map(|v| (i + 1, v)))
        .collect();
    for chunk in entries.chunks(8) {
        out.push_str(&format!("M  {}{:>3}", tag, chunk.len()));
        for (idx, v) in chunk {
            out.push_str(&format!(" {:>3} {:>3}", idx, v));
        }
        out.push('\n');
    }
}

/// Read the `(atom index, value)` pairs of an `M  <tag>` line. Indices are zero-based.
fn atom_property_pairs(line: &str, tag: &str, n_atoms: usize) -> Option<Vec<(usize, i32)>> {
    let rest = line.strip_prefix("M  ")?.strip_prefix(tag)?;
    let nums: Vec<i32> = rest.split_whitespace().filter_map(|t| t.parse().ok()).collect();
    let (count, pairs) = nums.split_first()?;
    Some(
        pairs
            .chunks(2)
            .filter(|p| p.len() == 2)
            .take(usize::try_from(*count).unwrap_or(0))
            .filter_map(|p| Some((usize::try_from(p[0]).ok()?.checked_sub(1)?, p[1])))
            .filter(|(i, _)| *i < n_atoms)
            .collect(),
    )
}

/// Export current page to MDL Molfile V3000 (.mol) format.
pub fn export_mol_v3000(page: &Page) -> Result<String, String> {
    let kekule = kekule_double_bonds(page, None);
    let mut out = String::new();
    out.push_str(&format!("{}\n", page.name.replace(['\r', '\n'], " ")));
    out.push_str("  CheMol 1.0            2D\n\n");
    out.push_str("  0  0  0     0  0            999 V3000\n");
    out.push_str("M  V30 BEGIN CTAB\n");
    out.push_str(&format!(
        "M  V30 COUNTS {} {} 0 0 0\n",
        page.atoms.len(),
        page.bonds.len()
    ));

    let mut id_to_idx: HashMap<u64, usize> = HashMap::new();
    let cx = page.atoms.iter().map(|a| a.x).sum::<f32>() / page.atoms.len().max(1) as f32;
    let cy = page.atoms.iter().map(|a| a.y).sum::<f32>() / page.atoms.len().max(1) as f32;
    let scale = 1.5_f32 / 40.0_f32;

    out.push_str("M  V30 BEGIN ATOM\n");
    for (idx, atom) in page.atoms.iter().enumerate() {
        let mol_idx = idx + 1;
        id_to_idx.insert(atom.id, mol_idx);
        let x = (atom.x - cx) * scale;
        let y = -(atom.y - cy) * scale;
        let z = atom.z * scale;
        let sym = if atom.element.is_empty() { "C" } else { &atom.element };
        out.push_str(&format!(
            "M  V30 {} {} {:.4} {:.4} {:.4} 0",
            mol_idx, sym, x, y, z
        ));
        if atom.charge != 0 {
            out.push_str(&format!(" CHG={}", atom.charge));
        }
        if atom.radical != RadicalKind::None {
            out.push_str(" RAD=2");
        }
        if let Some(iso) = atom.isotope {
            out.push_str(&format!(" MASS={}", iso));
        }
        out.push('\n');
    }
    out.push_str("M  V30 END ATOM\n");

    out.push_str("M  V30 BEGIN BOND\n");
    for (idx, bond) in page.bonds.iter().enumerate() {
        let (Some(&a1), Some(&a2)) = (id_to_idx.get(&bond.a), id_to_idx.get(&bond.b)) else {
            continue;
        };
        let bt: u8 = match bond.order {
            BondOrder::Single => 1,
            BondOrder::Double => 2,
            BondOrder::Triple => 3,
            BondOrder::Aromatic => {
                if kekule.contains(&bond.id) { 2 } else { 1 }
            }
            BondOrder::Coordinating => 9,
        };
        out.push_str(&format!("M  V30 {} {} {} {}", idx + 1, bt, a1, a2));
        let cfg = match bond.stereo {
            BondStereo::UpWedge => Some(1),
            BondStereo::DownHash => Some(3),
            BondStereo::UndefinedWavy => Some(2),
            BondStereo::None => None,
        };
        if let Some(c) = cfg {
            out.push_str(&format!(" CFG={}", c));
        }
        out.push('\n');
    }
    out.push_str("M  V30 END BOND\n");
    out.push_str("M  V30 END CTAB\n");
    out.push_str("M  END\n");
    Ok(out)
}

/// Import an MDL Molfile V3000 (.mol) text onto `page`.
pub fn import_mol_v3000(
    page: &mut Page,
    mol_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    // Unfold V3000 continuation lines (lines ending with '-' after "M  V30 ")
    let mut logical_lines: Vec<String> = Vec::new();
    for raw in mol_text.lines() {
        let Some(rest) = raw.strip_prefix("M  V30 ") else {
            if raw.starts_with("M  END") {
                break;
            }
            continue;
        };
        if let Some(last) = logical_lines.last_mut() {
            if last.ends_with('-') {
                last.pop();
                last.push_str(rest);
                continue;
            }
        }
        logical_lines.push(rest.to_string());
    }

    let mut in_atoms = false;
    let mut in_bonds = false;
    let mut raw_atoms: Vec<(usize, Atom, i32)> = Vec::new();
    let mut coords: Vec<(f32, f32, f32)> = Vec::new();
    let mut idx_map: HashMap<usize, usize> = HashMap::new();
    let mut raw_bonds: Vec<(usize, usize, u8, u8)> = Vec::new();

    for line in &logical_lines {
        let trimmed = line.trim();
        if trimmed == "BEGIN ATOM" {
            in_atoms = true;
            continue;
        } else if trimmed == "END ATOM" {
            in_atoms = false;
            continue;
        } else if trimmed == "BEGIN BOND" {
            in_bonds = true;
            continue;
        } else if trimmed == "END BOND" {
            in_bonds = false;
            continue;
        }

        if in_atoms {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() < 5 {
                return Err(format!("Malformed V3000 atom line: {trimmed}"));
            }
            let mol_idx: usize = parts[0]
                .parse()
                .map_err(|_| format!("Invalid V3000 atom index: {}", parts[0]))?;
            let raw_el = parts[1];
            let x: f32 = parts[2].parse().unwrap_or(0.0);
            let y: f32 = parts[3].parse().unwrap_or(0.0);
            let z: f32 = parts[4].parse().unwrap_or(0.0);

            let (el, mut isotope) = match raw_el {
                "D" => ("H".to_string(), Some(2)),
                "T" => ("H".to_string(), Some(3)),
                _ => (raw_el.to_string(), None),
            };
            let mut atom = Atom::new(0, el, 0.0, 0.0);
            let mut valence: i32 = 0;

            for token in parts.iter().skip(6) {
                if let Some((k, v)) = token.split_once('=') {
                    match k {
                        "CHG" => atom.charge = v.parse().unwrap_or(0),
                        "RAD" => {
                            let r: i32 = v.parse().unwrap_or(0);
                            atom.radical = if r == 0 {
                                RadicalKind::None
                            } else {
                                RadicalKind::Monoradical
                            };
                        }
                        "MASS" => {
                            if let Ok(m) = v.parse::<u16>() {
                                isotope = Some(m);
                            }
                        }
                        "VAL" => {
                            let val: i32 = v.parse().unwrap_or(0);
                            valence = if val == -1 { 15 } else { val };
                        }
                        _ => {}
                    }
                }
            }
            atom.isotope = isotope;
            let vec_idx = raw_atoms.len();
            idx_map.insert(mol_idx, vec_idx);
            coords.push((x, y, z));
            raw_atoms.push((mol_idx, atom, valence));
        } else if in_bonds {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() < 4 {
                continue;
            }
            let bt: u8 = parts[1].parse().unwrap_or(1);
            let a1_idx: usize = parts[2].parse().unwrap_or(0);
            let a2_idx: usize = parts[3].parse().unwrap_or(0);
            let mut cfg: u8 = 0;
            for token in parts.iter().skip(4) {
                if let Some(("CFG", v)) = token.split_once('=') {
                    cfg = v.parse().unwrap_or(0);
                }
            }
            if let (Some(&i1), Some(&i2)) = (idx_map.get(&a1_idx), idx_map.get(&a2_idx)) {
                raw_bonds.push((i1, i2, bt, cfg));
            }
        }
    }

    let mut lengths = Vec::new();
    for &(i1, i2, _, _) in &raw_bonds {
        let d = ((coords[i1].0 - coords[i2].0).powi(2)
            + (coords[i1].1 - coords[i2].1).powi(2))
        .sqrt();
        if d > 1e-3 {
            lengths.push(d);
        }
    }
    let avg_len = if lengths.is_empty() {
        1.5
    } else {
        lengths.iter().sum::<f32>() / lengths.len() as f32
    };
    let scale = bond_len / avg_len.max(0.1);
    let mx = coords.iter().map(|a| a.0).sum::<f32>() / coords.len().max(1) as f32;
    let my = coords.iter().map(|a| a.1).sum::<f32>() / coords.len().max(1) as f32;

    let mut ids = Vec::with_capacity(raw_atoms.len());
    for ((_, mut atom, valence), (x, y, z)) in raw_atoms.into_iter().zip(coords) {
        atom.id = page.alloc_id();
        atom.x = center_x + (x - mx) * scale;
        atom.y = center_y - (y - my) * scale;
        atom.z = z * scale;
        if valence != 0 {
            // Preserve explicit valence if needed
            let _ = valence;
        }
        ids.push(atom.id);
        page.atoms.push(atom);
    }

    for (i1, i2, bt, cfg) in raw_bonds {
        let order = match bt {
            2 => BondOrder::Double,
            3 => BondOrder::Triple,
            4 => BondOrder::Aromatic,
            9 => BondOrder::Coordinating,
            _ => BondOrder::Single,
        };
        if let Some(bid) = page.add_bond(ids[i1], ids[i2], order) {
            if let Some(bd) = page.find_bond_mut(bid) {
                bd.stereo = match cfg {
                    1 => BondStereo::UpWedge,
                    2 => BondStereo::UndefinedWavy,
                    3 => BondStereo::DownHash,
                    _ => BondStereo::None,
                };
            }
        }
    }

    Ok(ids)
}

/// Import an MDL Molfile V2000 (.mol) text onto `page`.
pub fn import_mol_v2000(
    page: &mut Page,
    mol_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    let lines: Vec<&str> = mol_text.lines().collect();
    if lines.len() < 4 {
        return Err("MOL file too short (needs at least 4 lines).".into());
    }
    let counts = lines[3];
    if counts.contains("V3000") {
        return import_mol_v3000(page, mol_text, center_x, center_y, bond_len);
    }
    let count_field = |range: std::ops::Range<usize>| {
        counts.get(range).ok_or("Invalid MOL counts line.").map(str::trim)
    };
    let n_atoms: usize = count_field(0..3)?
        .parse()
        .map_err(|_| "Cannot parse atom count in MOL counts line.")?;
    let n_bonds: usize = count_field(3..6)?
        .parse()
        .map_err(|_| "Cannot parse bond count in MOL counts line.")?;

    if lines.len() < 4 + n_atoms + n_bonds {
        return Err("MOL file truncated before end of atom/bond blocks.".into());
    }

    let mut raw_atoms: Vec<(Atom, i32)> = Vec::with_capacity(n_atoms);
    let mut coords: Vec<(f32, f32, f32)> = Vec::with_capacity(n_atoms);
    for i in 0..n_atoms {
        let l = lines[4 + i];
        let parts: Vec<&str> = l.split_whitespace().collect();
        if parts.len() < 4 {
            return Err(format!("Malformed atom line {}", i + 1));
        }
        let x: f32 = parts[0].parse().unwrap_or(0.0);
        let y: f32 = parts[1].parse().unwrap_or(0.0);
        let z: f32 = parts[2].parse().unwrap_or(0.0);
        let el = parts[3].to_string();
        let chg_code: i32 = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(0);
        let chg = match chg_code {
            1 => 3,
            2 => 2,
            3 => 1,
            5 => -1,
            6 => -2,
            7 => -3,
            _ => 0,
        };
        let radical = if chg_code == 4 { RadicalKind::Monoradical } else { RadicalKind::None };
        let mass_diff: i32 = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let valence: i32 = parts.get(9).and_then(|s| s.parse().ok()).unwrap_or(0);
        let (el, isotope) = match el.as_str() {
            "D" => ("H".to_string(), Some(2)),
            "T" => ("H".to_string(), Some(3)),
            _ => {
                let nominal = lookup_element(&el).map_or(0, |e| e.nominal_mass as i32);
                let labelled = (mass_diff != 0 && nominal > 0).then_some(nominal + mass_diff);
                (el, labelled.and_then(|m| u16::try_from(m).ok()))
            }
        };
        coords.push((x, y, z));
        let mut atom = Atom::new(0, el, 0.0, 0.0);
        atom.charge = chg;
        atom.radical = radical;
        atom.isotope = isotope;
        raw_atoms.push((atom, valence));
    }

    // Determine natural bond scale from MOL bonds
    let mut lengths = Vec::new();
    let mut raw_bonds = Vec::with_capacity(n_bonds);
    for i in 0..n_bonds {
        let l = lines[4 + n_atoms + i];
        let (a1, a2, bt, st) = if l.len() >= 12 && l.is_ascii() {
            let a1 = l[0..3].trim().parse::<usize>().unwrap_or(0);
            let a2 = l[3..6].trim().parse::<usize>().unwrap_or(0);
            let bt = l[6..9].trim().parse::<u8>().unwrap_or(1);
            let st = l[9..12].trim().parse::<u8>().unwrap_or(0);
            (a1, a2, bt, st)
        } else {
            let parts: Vec<&str> = l.split_whitespace().collect();
            (
                parts.first().and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
                parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(1),
                parts.get(3).and_then(|s| s.parse().ok()).unwrap_or(0),
            )
        };
        if a1 >= 1 && a1 <= n_atoms && a2 >= 1 && a2 <= n_atoms {
            let d = ((coords[a1 - 1].0 - coords[a2 - 1].0).powi(2)
                + (coords[a1 - 1].1 - coords[a2 - 1].1).powi(2))
            .sqrt();
            if d > 1e-3 {
                lengths.push(d);
            }
            raw_bonds.push((a1 - 1, a2 - 1, bt, st));
        }
    }

    let avg_len = if lengths.is_empty() {
        1.5
    } else {
        lengths.iter().sum::<f32>() / lengths.len() as f32
    };
    let scale = bond_len / avg_len.max(0.1);
    let mx = coords.iter().map(|a| a.0).sum::<f32>() / coords.len().max(1) as f32;
    let my = coords.iter().map(|a| a.1).sum::<f32>() / coords.len().max(1) as f32;

    let mut ids = Vec::with_capacity(n_atoms);
    let mut valences = Vec::with_capacity(n_atoms);
    for ((mut atom, valence), (x, y, z)) in raw_atoms.into_iter().zip(coords) {
        atom.id = page.alloc_id();
        atom.x = center_x + (x - mx) * scale;
        atom.y = center_y - (y - my) * scale;
        atom.z = z * scale;
        ids.push(atom.id);
        valences.push(valence);
        page.atoms.push(atom);
    }

    for (i1, i2, bt, st) in raw_bonds {
        let order = match bt {
            2 => BondOrder::Double,
            3 => BondOrder::Triple,
            4 => BondOrder::Aromatic,
            9 => BondOrder::Coordinating,
            _ => BondOrder::Single,
        };
        if let Some(bid) = page.add_bond(ids[i1], ids[i2], order) {
            if let Some(bd) = page.find_bond_mut(bid) {
                bd.stereo = match st {
                    1 => BondStereo::UpWedge,
                    3 if order == BondOrder::Double => BondStereo::UndefinedWavy,
                    4 => BondStereo::UndefinedWavy,
                    6 => BondStereo::DownHash,
                    _ => BondStereo::None,
                };
            }
        }
    }

    // Property lines supersede every charge, radical or isotope in the atom block
    let mut props: Vec<(&str, usize, i32)> = Vec::new();
    let mut has_charge_or_radical = false;
    let mut has_isotope = false;
    for l in &lines[4 + n_atoms + n_bonds..] {
        if l.starts_with("M  END") {
            break;
        }
        for tag in ["CHG", "RAD", "ISO"] {
            if let Some(pairs) = atom_property_pairs(l, tag, n_atoms) {
                has_charge_or_radical |= tag != "ISO";
                has_isotope |= tag == "ISO";
                props.extend(pairs.into_iter().map(|(i, v)| (tag, i, v)));
            }
        }
    }
    for id in &ids {
        if let Some(a) = page.find_atom_mut(*id) {
            if has_charge_or_radical {
                a.charge = 0;
                a.radical = RadicalKind::None;
            }
            if has_isotope && a.element != "H" {
                a.isotope = None;
            }
        }
    }
    for (tag, i, v) in props {
        let Some(a) = page.find_atom_mut(ids[i]) else {
            continue;
        };
        match tag {
            "CHG" => a.charge = v.clamp(-8, 8) as i8,
            "RAD" => {
                a.radical = match v {
                    1 => RadicalKind::SingletBiradical,
                    2 => RadicalKind::Monoradical,
                    3 => RadicalKind::TripletBiradical,
                    _ => RadicalKind::None,
                }
            }
            _ => a.isotope = u16::try_from(v).ok().filter(|m| *m > 0),
        }
    }

    // A declared valence fixes the hydrogen count
    let declared: Vec<(u64, u8)> = ids
        .iter()
        .zip(valences)
        .filter(|(_, v)| (1..=15).contains(v))
        .map(|(id, v)| {
            let total = if v == 15 { 0 } else { v };
            (*id, (total - bond_order_sum(page, *id)).clamp(0, 8) as u8)
        })
        .collect();
    for (id, h) in declared {
        if let Some(a) = page.find_atom_mut(id) {
            a.explicit_h = Some(h);
        }
    }

    Ok(ids)
}

/// Escape text for use inside an XML element, dropping control characters XML does not allow.
pub fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Export all pages in a Document as a multi-record MDL SDfile (.sdf).
pub fn export_sdf(doc: &Document) -> Result<String, String> {
    let mut out = String::new();
    let empty_sel = HashSet::new();
    for page in &doc.pages {
        if page.atoms.is_empty() && doc.pages.len() > 1 {
            continue;
        }
        out.push_str(&export_mol_v2000(page)?);
        let props = calculate_properties(page, &empty_sel);
        out.push_str(&format!("> <PAGE_NAME>\n{}\n\n", page.name));
        if !props.formula_plain.is_empty() {
            out.push_str(&format!("> <FORMULA>\n{}\n\n", props.formula_plain));
            out.push_str(&format!(
                "> <MOLECULAR_WEIGHT>\n{:.4}\n\n",
                props.formula_weight
            ));
        }
        out.push_str("$$$$\n");
    }
    if out.is_empty() {
        out.push_str(&export_mol_v2000(doc.page())?);
        out.push_str("$$$$\n");
    }
    Ok(out)
}

/// Import a multi-record MDL SDfile (.sdf) into a list of Pages (one per record).
pub fn import_sdf(
    sdf_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<Page>, String> {
    let mut pages = Vec::new();
    for (idx, chunk) in sdf_text.split("$$$$").enumerate() {
        // Drop only the end of the delimiter line: a record may start with a blank title
        let trimmed = if idx == 0 {
            chunk
        } else {
            chunk.split_once('\n').map_or("", |(_, rest)| rest)
        };
        if trimmed.trim().is_empty() {
            continue;
        }
        // Extract optional title or <PAGE_NAME> tag
        let mut page_name = trimmed
            .lines()
            .next()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with("MolSketch") && !s.starts_with("CheMol"))
            .unwrap_or_else(|| format!("Page {}", idx + 1));
        let lines: Vec<&str> = trimmed.lines().collect();
        for w in lines.windows(2) {
            if w[0].trim().eq_ignore_ascii_case("> <PAGE_NAME>") && !w[1].trim().is_empty() {
                page_name = w[1].trim().to_string();
                break;
            }
        }
        let mut page = Page::new(page_name);
        import_mol_v2000(&mut page, trimmed, center_x, center_y, bond_len)
            .map_err(|e| format!("Record {}: {}", idx + 1, e))?;
        pages.push(page);
    }
    if pages.is_empty() {
        return Err("No valid molecule records found in SDF file.".into());
    }
    Ok(pages)
}

/// Export all pages with structures as a standard .smi file (one SMILES + tab + name per line).
pub fn export_smiles_file(doc: &Document) -> String {
    let empty_sel = HashSet::new();
    let mut lines = Vec::new();
    for page in &doc.pages {
        if page.atoms.is_empty() {
            continue;
        }
        let smi = export_smiles(page, &empty_sel);
        if !smi.is_empty() {
            lines.push(format!("{}\t{}", smi, page.name));
        }
    }
    lines.join("\n") + if lines.is_empty() { "" } else { "\n" }
}

/// Import a .smi / .smiles file (one SMILES per line) into one Page per molecule.
pub fn import_smiles_file(
    smi_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<(Vec<Page>, usize), String> {
    let mut pages = Vec::new();
    let mut lost_stereo = 0;
    for (idx, raw_line) in smi_text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_whitespace());
        let smi = parts.next().unwrap_or("").trim();
        if smi.is_empty() {
            continue;
        }
        let name = parts
            .next()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Page {}", idx + 1));
        let mut page = Page::new(name);
        let read = import_smiles(&mut page, smi, center_x, center_y, bond_len)
            .map_err(|e| format!("Line {}: {}", idx + 1, e))?;
        lost_stereo += read.lost_stereo;
        pages.push(page);
    }
    if pages.is_empty() {
        return Err("No valid SMILES lines found in file.".into());
    }
    Ok((pages, lost_stereo))
}

/// Export the current page to standard XYZ molecular coordinates (in Angstroms).
pub fn export_xyz(page: &Page, style: &StructureStyle) -> String {
    let n = page.atoms.len();
    let mut out = format!("{}\n{} — exported from CheMol\n", n, page.name);
    if n == 0 {
        return out;
    }
    let scale = 1.54 / style.bond_length_px().max(1.0);
    let cx = page.atoms.iter().map(|a| a.x).sum::<f32>() / n as f32;
    let cy = page.atoms.iter().map(|a| a.y).sum::<f32>() / n as f32;
    let cz = page.atoms.iter().map(|a| a.z).sum::<f32>() / n as f32;
    for a in &page.atoms {
        let x = (a.x - cx) * scale;
        let y = -(a.y - cy) * scale;
        let z = (a.z - cz) * scale;
        out.push_str(&format!("{:<3} {:>12.6} {:>12.6} {:>12.6}\n", a.element, x, y, z));
    }
    out
}

fn covalent_radius_angstrom(el: &str) -> f32 {
    match el {
        "H" => 0.31,
        "B" => 0.84,
        "C" => 0.76,
        "N" => 0.71,
        "O" => 0.66,
        "F" => 0.57,
        "Si" => 1.11,
        "P" => 1.07,
        "S" => 1.05,
        "Cl" => 1.02,
        "Br" => 1.20,
        "I" => 1.39,
        _ => 1.10,
    }
}

/// Import an XYZ coordinate file onto `page`, automatically perceiving covalent bonds.
pub fn import_xyz(
    page: &mut Page,
    xyz_text: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    let lines: Vec<&str> = xyz_text.lines().collect();
    if lines.len() < 3 {
        return Err("XYZ file too short (needs atom count, comment, and coordinates).".into());
    }
    let declared: usize = lines[0]
        .trim()
        .parse()
        .map_err(|_| "First line of XYZ file must be the atom count.")?;
    let mut raw = Vec::new();
    for line in lines.iter().skip(2).take(declared) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let el = parts[0].to_string();
        let x: f32 = parts[1].parse().map_err(|_| "Invalid X coordinate in XYZ file.")?;
        let y: f32 = parts[2].parse().map_err(|_| "Invalid Y coordinate in XYZ file.")?;
        let z: f32 = parts[3].parse().map_err(|_| "Invalid Z coordinate in XYZ file.")?;
        raw.push((el, x, y, z));
    }
    if raw.is_empty() {
        return Err("No atoms found in XYZ file.".into());
    }

    let mx = raw.iter().map(|a| a.1).sum::<f32>() / raw.len() as f32;
    let my = raw.iter().map(|a| a.2).sum::<f32>() / raw.len() as f32;
    let mz = raw.iter().map(|a| a.3).sum::<f32>() / raw.len() as f32;
    let scale = bond_len / 1.54;

    let mut ids = Vec::with_capacity(raw.len());
    for (el, x, y, z) in &raw {
        let id = page.add_atom(el.clone(), center_x + (x - mx) * scale, center_y - (y - my) * scale);
        if let Some(a) = page.find_atom_mut(id) {
            a.z = (z - mz) * scale;
        }
        ids.push(id);
    }

    // Distance-based covalent bond perception
    for i in 0..raw.len() {
        let r1 = covalent_radius_angstrom(&raw[i].0);
        for j in (i + 1)..raw.len() {
            let r2 = covalent_radius_angstrom(&raw[j].0);
            let dx = raw[i].1 - raw[j].1;
            let dy = raw[i].2 - raw[j].2;
            let dz = raw[i].3 - raw[j].3;
            let d = (dx * dx + dy * dy + dz * dz).sqrt();
            if d >= 0.4 && d <= (r1 + r2) * 1.25 {
                let order = if d < (r1 + r2) * 0.82 && raw[i].0 != "H" && raw[j].0 != "H" {
                    BondOrder::Triple
                } else if d < (r1 + r2) * 0.92 && raw[i].0 != "H" && raw[j].0 != "H" {
                    BondOrder::Double
                } else {
                    BondOrder::Single
                };
                page.add_bond(ids[i], ids[j], order);
            }
        }
    }

    Ok(ids)
}
