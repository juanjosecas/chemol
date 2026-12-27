use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use crate::aromaticity::kekule_double_bonds;
use crate::elements::lookup_element;
use crate::isotopes::isotope_mass;
use crate::model::{Atom, BondOrder, BondStereo, Page, DEFAULT_BOND_LENGTH};

/// Electron mass in Da (CODATA, rounded), used to correct ion m/z values.
pub const ELECTRON_MASS_DA: f64 = 0.0005486;

/// Masses below this are treated as zero, which avoids dividing by an empty structure's weight.
pub const MASS_ZERO_THRESHOLD_DA: f64 = 1e-6;

/// Monoisotopic hydrogen atom mass (1H) used for [M+H]+ and [M-H]- ions.
pub const HYDROGEN_MONO_MASS_DA: f64 = 1.007825;

/// Ion m/z from a neutral mass (see DESIGN.md, section 2):
/// z = max(z_charge, 1); positive ions subtract ELECTRON_MASS_DA, negative ions add ELECTRON_MASS_DA.
pub fn calc_ion_mz(mass: f64, positive: bool, z_charge: u32) -> f64 {
    let z = z_charge.max(1) as f64;
    if positive {
        (mass / z - ELECTRON_MASS_DA).max(0.0)
    } else {
        mass / z + ELECTRON_MASS_DA
    }
}

/// Calculated mass properties and estimated physicochemical properties.
#[derive(Clone, Debug, Default)]
pub struct MolecularProperties {
    pub formula_plain: String,
    pub formula_pretty: String,
    pub formula_weight: f64,
    pub composition: Vec<(String, f64)>,
    pub monoisotopic_mass: f64,
    pub nominal_mass: u64,
    pub m_plus: f64,
    pub m_minus: f64,
    pub m_plus_h: f64,
    pub m_minus_h: f64,
    pub molar_refractivity: f64,
    pub molar_volume: f64,
    pub parachor: f64,
    pub index_of_refraction: f64,
    pub surface_tension: f64,
    pub density: f64,
    pub polarizability: f64,
    pub boiling_point_c: f64,
    pub fragment_count: usize,
    pub atom_count_heavy: usize,
    pub atom_count_total: usize,
    pub bond_count: usize,
    pub ring_count: usize,
}

/// Bond-order sum for an atom, with aromatic bonds resolved to a Kekulé form.
pub fn bond_order_sum(page: &Page, atom_id: u64) -> i32 {
    let mut sum = 0;
    let mut aromatic = Vec::new();
    for b in page.bonds.iter().filter(|b| b.a == atom_id || b.b == atom_id) {
        if b.order == BondOrder::Aromatic {
            sum += 1;
            aromatic.push(b.id);
        } else {
            sum += b.order.valence_contribution() as i32;
        }
    }
    if !aromatic.is_empty() {
        let doubles = kekule_double_bonds(page, Some(atom_id));
        if aromatic.iter().any(|id| doubles.contains(id)) {
            sum += 1;
        }
    }
    sum
}

/// Standard valences of an atom adjusted for its formal charge, in ascending order.
///
/// C, Si: any charge removes one bonding position per unit (CH3+, CH3-).
/// N, P, O, S, Se, halogens: positive adds, negative removes (NH4+, OH-).
/// B: negative adds (BH4-).
pub fn charged_valences(atom: &Atom) -> Vec<i32> {
    let Some(el) = lookup_element(&atom.element) else {
        return Vec::new();
    };
    let charge = atom.charge as i32;
    el.valences
        .iter()
        .map(|&v| {
            let v = v as i32;
            match el.symbol {
                "B" => (v - charge).max(0),
                "N" | "P" | "O" | "S" | "Se" | "F" | "Cl" | "Br" | "I" => (v + charge).max(0),
                _ => (v - charge.abs()).max(0),
            }
        })
        .collect()
}

/// Implicit hydrogens on an atom: a declared count if there is one, otherwise the number
/// that fills the lowest standard valence.
pub fn implicit_hydrogens(page: &Page, atom: &Atom) -> u8 {
    if atom.custom_label.is_some() {
        return 0;
    }
    if atom.explicit_valence.is_none() {
        if let Some(h) = atom.explicit_h {
            return h;
        }
    }
    default_hydrogens(page, atom)
}

/// Implicit hydrogens from the valence rules alone, ignoring any declared count on this atom.
pub fn default_hydrogens(page: &Page, atom: &Atom) -> u8 {
    // Only common main-group nonmetals and metalloids are filled automatically
    if !matches!(
        atom.element.as_str(),
        "B" | "C" | "N" | "O" | "F" | "Si" | "P" | "S" | "Cl" | "As" | "Se" | "Br" | "I"
    ) {
        return 0;
    }
    let used = bond_order_sum(page, atom.id) + atom.radical.electron_count() as i32;
    if let Some(v) = atom.explicit_valence {
        return (v as i32 - used).clamp(0, 8) as u8;
    }
    charged_valences(atom)
        .into_iter()
        .find(|&v| v >= used)
        .map_or(0, |v| (v - used).clamp(0, 8) as u8)
}

/// Check if an atom exceeds its maximum standard valence (for gentle warning indicator).
pub fn is_overvalent(page: &Page, atom: &Atom) -> bool {
    let Some(el) = lookup_element(&atom.element) else {
        return false;
    };
    let max_v = atom
        .explicit_valence
        .unwrap_or_else(|| *el.valences.last().unwrap_or(&4)) as i32
        + atom.charge.unsigned_abs() as i32;
    let declared_h = if atom.explicit_valence.is_none() { atom.explicit_h.unwrap_or(0) } else { 0 };
    bond_order_sum(page, atom.id) + atom.radical.electron_count() as i32 + declared_h as i32 > max_v
}

/// Find connected fragments (sets of atom IDs).
pub fn connected_fragments(page: &Page) -> Vec<Vec<u64>> {
    let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
    for a in &page.atoms {
        adj.entry(a.id).or_default();
    }
    for b in &page.bonds {
        adj.entry(b.a).or_default().push(b.b);
        adj.entry(b.b).or_default().push(b.a);
    }

    let mut visited = HashSet::new();
    let mut frags = Vec::new();
    for a in &page.atoms {
        if visited.contains(&a.id) {
            continue;
        }
        let mut q = VecDeque::new();
        let mut comp = Vec::new();
        visited.insert(a.id);
        q.push_back(a.id);
        while let Some(u) = q.pop_front() {
            comp.push(u);
            if let Some(nbs) = adj.get(&u) {
                for &v in nbs {
                    if visited.insert(v) {
                        q.push_back(v);
                    }
                }
            }
        }
        frags.push(comp);
    }
    frags
}

/// Find small chordless rings (size 3..=8) as ordered lists of atom IDs.
pub fn find_small_rings(page: &Page) -> Vec<Vec<u64>> {
    let mut adj: HashMap<u64, Vec<u64>> = HashMap::new();
    for b in &page.bonds {
        adj.entry(b.a).or_default().push(b.b);
        adj.entry(b.b).or_default().push(b.a);
    }

    let mut unique_sets: Vec<HashSet<u64>> = Vec::new();
    let mut rings: Vec<Vec<u64>> = Vec::new();

    // For each bond (u, v), BFS shortest path from u to v without using direct edge (u, v)
    for b in &page.bonds {
        let start = b.a;
        let goal = b.b;
        let mut q = VecDeque::new();
        let mut parent: HashMap<u64, u64> = HashMap::new();
        let mut dist: HashMap<u64, usize> = HashMap::new();
        q.push_back(start);
        dist.insert(start, 0);

        let mut found = false;
        while let Some(u) = q.pop_front() {
            let d = dist[&u];
            if d >= 7 {
                continue;
            }
            if let Some(nbs) = adj.get(&u) {
                for &v in nbs {
                    if (u == start && v == goal) || (u == goal && v == start) {
                        continue;
                    }
                    if let std::collections::hash_map::Entry::Vacant(e) = dist.entry(v) {
                        e.insert(d + 1);
                        parent.insert(v, u);
                        if v == goal {
                            found = true;
                            break;
                        }
                        q.push_back(v);
                    }
                }
            }
            if found {
                break;
            }
        }

        if found {
            let mut cycle = vec![goal];
            let mut cur = goal;
            while cur != start {
                cur = parent[&cur];
                cycle.push(cur);
            }
            if (3..=8).contains(&cycle.len()) {
                let set: HashSet<u64> = cycle.iter().copied().collect();
                if !unique_sets.contains(&set) {
                    unique_sets.push(set);
                    rings.push(cycle);
                }
            }
        }
    }
    rings
}

/// Detect whether a ring is drawn as aromatic: six atoms that all carry a ring double or aromatic
/// bond, or five atoms where the only one without it is N, O, S or Se.
pub fn is_ring_aromatic(page: &Page, ring: &[u64]) -> bool {
    let n = ring.len();
    if n != 5 && n != 6 {
        return false;
    }
    let mut has_pi: HashSet<u64> = HashSet::new();
    let mut aromatic_count = 0;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % n];
        let Some(bd) = page
            .bonds
            .iter()
            .find(|bd| (bd.a == a && bd.b == b) || (bd.a == b && bd.b == a))
        else {
            return false;
        };
        match bd.order {
            BondOrder::Aromatic => aromatic_count += 1,
            BondOrder::Double => {
                has_pi.extend([a, b]);
            }
            BondOrder::Single => {}
            _ => return false,
        }
    }
    if aromatic_count == n {
        return true;
    }
    for bd in page.bonds.iter().filter(|bd| bd.order == BondOrder::Aromatic) {
        has_pi.extend([bd.a, bd.b]);
    }
    let without: Vec<u64> = ring.iter().copied().filter(|id| !has_pi.contains(id)).collect();
    match (n, without.as_slice()) {
        (6, []) => true,
        (5, [id]) => page
            .find_atom(*id)
            .is_some_and(|a| matches!(a.element.as_str(), "N" | "O" | "S" | "Se")),
        _ => false,
    }
}

/// Calculate full molecular properties for selected atoms (or whole page if selection is empty).
pub fn calculate_properties(page: &Page, selected_atoms: &HashSet<u64>) -> MolecularProperties {
    let mut props = MolecularProperties::default();
    let atom_ids: HashSet<u64> = if selected_atoms.is_empty() {
        page.atoms.iter().map(|a| a.id).collect()
    } else {
        selected_atoms.clone()
    };

    if atom_ids.is_empty() {
        return props;
    }

    let frags = connected_fragments(page);
    props.fragment_count = if selected_atoms.is_empty() {
        frags.len()
    } else {
        frags
            .iter()
            .filter(|f| f.iter().any(|id| atom_ids.contains(id)))
            .count()
    };

    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut heavy_count = 0usize;
    let mut total_atoms = 0usize;
    let mut mr = 0.0f64;
    let mut mv = 0.0f64;
    let mut parachor = 0.0f64;
    let mut bp_sum = 0.0f64;

    for a in &page.atoms {
        if !atom_ids.contains(&a.id) {
            continue;
        }
        *counts.entry(a.element.clone()).or_insert(0) += 1;
        total_atoms += 1;
        if a.element != "H" {
            heavy_count += 1;
        }

        let ih = implicit_hydrogens(page, a) as usize;
        if ih > 0 {
            *counts.entry("H".to_string()).or_insert(0) += ih;
            total_atoms += ih;
        }

        // Additive fragment contributions (Wildman-Crippen / Sugden / Joback approximation)
        let (a_mr, a_mv, a_p, a_bp) = atomic_physicochem(&a.element, ih);
        mr += a_mr;
        mv += a_mv;
        parachor += a_p;
        bp_sum += a_bp;
    }

    // Ring & multiple bond corrections
    let rings = find_small_rings(page);
    let sel_rings: Vec<&Vec<u64>> = rings
        .iter()
        .filter(|r| r.iter().all(|id| atom_ids.contains(id)))
        .collect();
    props.ring_count = sel_rings.len();
    props.bond_count = page
        .bonds
        .iter()
        .filter(|b| atom_ids.contains(&b.a) && atom_ids.contains(&b.b))
        .count();

    for b in &page.bonds {
        if !atom_ids.contains(&b.a) || !atom_ids.contains(&b.b) {
            continue;
        }
        match b.order {
            BondOrder::Double => {
                mr += 1.73;
                parachor += 19.0;
                mv -= 3.5;
            }
            BondOrder::Triple => {
                mr += 2.40;
                parachor += 38.0;
                mv -= 7.0;
            }
            BondOrder::Aromatic => {
                mr += 0.85;
                parachor += 9.5;
                mv -= 1.8;
            }
            _ => {}
        }
    }
    // Ring closure correction
    for r in &sel_rings {
        mv -= 6.5;
        parachor += if r.len() == 6 { 6.1 } else { 8.5 };
        bp_sum += 18.0;
    }

    // Hill System Molecular Formula: C first, H second, then alphabetical
    let mut ordered: Vec<(String, usize)> = Vec::new();
    if let Some(&c) = counts.get("C") {
        ordered.push(("C".into(), c));
        if let Some(&h) = counts.get("H") {
            ordered.push(("H".into(), h));
        }
        for (sym, &cnt) in &counts {
            if sym != "C" && sym != "H" {
                ordered.push((sym.clone(), cnt));
            }
        }
    } else {
        for (sym, &cnt) in &counts {
            ordered.push((sym.clone(), cnt));
        }
    }

    let mut plain = String::new();
    let mut pretty = String::new();
    let mut mono = 0.0f64;
    let mut nom = 0u64;
    let mut element_mass: HashMap<&str, f64> = HashMap::new();

    for (sym, cnt) in &ordered {
        plain.push_str(sym);
        pretty.push_str(sym);
        if *cnt > 1 {
            plain.push_str(&cnt.to_string());
            pretty.push_str(&to_subscript(*cnt));
        }
        if let Some(el) = lookup_element(sym) {
            element_mass.insert(el.symbol, el.atomic_weight * (*cnt as f64));
            mono += el.monoisotopic_mass * (*cnt as f64);
            nom += (el.nominal_mass as u64) * (*cnt as u64);
        }
    }

    // Labelled atoms contribute the mass of their isotope instead of the natural average
    for a in page.atoms.iter().filter(|a| atom_ids.contains(&a.id)) {
        let (Some(iso), Some(el)) = (a.isotope, lookup_element(&a.element)) else {
            continue;
        };
        let exact = isotope_mass(el.symbol, iso).unwrap_or(iso as f64);
        mono += exact - el.monoisotopic_mass;
        nom = nom.saturating_add(iso as u64).saturating_sub(el.nominal_mass as u64);
        *element_mass.entry(el.symbol).or_insert(0.0) += exact - el.atomic_weight;
    }

    let fw: f64 = element_mass.values().sum();
    let mut composition = Vec::new();
    if fw >= MASS_ZERO_THRESHOLD_DA {
        for (sym, _) in &ordered {
            if let Some(mass) = element_mass.get(sym.as_str()) {
                composition.push((sym.clone(), 100.0 * mass / fw));
            }
        }
    }

    let mv = mv.max(12.0);
    let mr = mr.max(1.0);
    let parachor = parachor.max(10.0);
    let ratio = (mr / mv).clamp(0.05, 0.48);
    let n_d = ((1.0 + 2.0 * ratio) / (1.0 - ratio)).sqrt();
    let surface_tension = (parachor / mv).powi(4);
    let density = fw / mv;
    let polarizability = mr * 0.39643; // MR * 3 / (4 * pi * N_A) in 10^-24 cm^3
    let bp_k = (198.2 + bp_sum).clamp(70.0, 1200.0);

    props.formula_plain = plain;
    props.formula_pretty = pretty;
    props.formula_weight = fw;
    props.composition = composition;
    props.monoisotopic_mass = mono;
    props.nominal_mass = nom;
    props.m_plus = calc_ion_mz(mono, true, 1);
    props.m_minus = calc_ion_mz(mono, false, 1);
    props.m_plus_h = calc_ion_mz(mono + HYDROGEN_MONO_MASS_DA, true, 1);
    props.m_minus_h = calc_ion_mz((mono - HYDROGEN_MONO_MASS_DA).max(0.0), false, 1);
    props.molar_refractivity = mr;
    props.molar_volume = mv;
    props.parachor = parachor;
    props.index_of_refraction = n_d;
    props.surface_tension = surface_tension;
    props.density = density;
    props.polarizability = polarizability;
    props.boiling_point_c = bp_k - 273.15;
    props.atom_count_heavy = heavy_count;
    props.atom_count_total = total_atoms;
    props
}

fn atomic_physicochem(symbol: &str, impl_h: usize) -> (f64, f64, f64, f64) {
    // Returns (MR, MV, Parachor, Joback-like dTb)
    let h = impl_h as f64;
    let (mr, mv, p, bp) = match symbol {
        "C" => (2.50, 11.4, 10.5, 22.8),
        "H" => (1.06, 3.1, 16.5, 0.0),
        "N" => (2.32, 9.4, 17.5, 38.0),
        "O" => (1.76, 8.2, 21.0, 42.0),
        "F" => (1.05, 10.2, 25.7, -0.03),
        "Cl" => (5.84, 19.6, 54.3, 38.1),
        "Br" => (8.74, 24.0, 68.0, 66.9),
        "I" => (13.95, 31.0, 91.0, 93.8),
        "S" => (7.70, 19.2, 48.2, 52.0),
        "P" => (6.92, 18.0, 37.7, 50.0),
        "Si" => (7.20, 21.0, 28.0, 32.0),
        "B" => (3.50, 14.0, 16.0, 30.0),
        _ => (5.0, 16.0, 35.0, 40.0),
    };
    (
        mr + h * 1.06,
        mv + h * 3.1,
        p + h * 16.5,
        bp + if symbol == "O" && impl_h > 0 { 52.0 } else if symbol == "N" && impl_h > 0 { 26.0 } else { 0.0 },
    )
}

pub fn to_subscript(n: usize) -> String {
    const SUBS: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];
    n.to_string()
        .chars()
        .map(|c| {
            c.to_digit(10)
                .map(|d| SUBS[d as usize])
                .unwrap_or(c)
        })
        .collect()
}

pub fn to_superscript(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '+',
            '-' => '-',
            _ => c,
        })
        .collect()
}

/// Choose the cleanest angle (in radians) to sprout a new bond from an existing atom.
pub fn best_sprout_angle(page: &Page, atom_id: u64) -> f32 {
    let Some(atom) = page.find_atom(atom_id) else {
        return -std::f32::consts::FRAC_PI_6;
    };
    let mut angles: Vec<f32> = page
        .neighbors(atom_id)
        .into_iter()
        .filter_map(|(nid, _)| {
            page.find_atom(nid)
                .map(|nb| (nb.y - atom.y).atan2(nb.x - atom.x))
        })
        .collect();

    if angles.is_empty() {
        return -std::f32::consts::FRAC_PI_6; // -30 deg (up-right)
    }
    if angles.len() == 1 {
        let a = angles[0];
        // Prefer 120° away in direction that keeps zigzag horizontal
        let c1 = a + 2.0 * std::f32::consts::FRAC_PI_3;
        let c2 = a - 2.0 * std::f32::consts::FRAC_PI_3;
        // Pick the one pointing more to the right (+x)
        return if c1.cos() >= c2.cos() { c1 } else { c2 };
    }
    // Find largest angular gap and bisect it
    angles.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut best_gap = -1.0f32;
    let mut best_mid = 0.0f32;
    for i in 0..angles.len() {
        let a1 = angles[i];
        let a2 = if i + 1 < angles.len() {
            angles[i + 1]
        } else {
            angles[0] + std::f32::consts::TAU
        };
        let gap = a2 - a1;
        if gap > best_gap {
            best_gap = gap;
            best_mid = a1 + gap * 0.5;
        }
    }
    best_mid
}

/// Clean Structure (F9): normalize bond lengths, regularize rings, open bond angles to 120°/180°,
/// and gently resolve non-bonded atom clashes while preserving fragment centroids.
pub fn clean_structure(page: &mut Page, target_bond_len: f32, selected: &HashSet<u64>) {
    if page.atoms.is_empty() {
        return;
    }
    let scope: HashSet<u64> = if selected.is_empty() {
        page.atoms.iter().map(|a| a.id).collect()
    } else {
        selected.clone()
    };

    // Remember centroid before cleaning so structure doesn't drift away
    let mut cx0 = 0.0f32;
    let mut cy0 = 0.0f32;
    let mut cnt = 0.0f32;
    for a in &page.atoms {
        if scope.contains(&a.id) {
            cx0 += a.x;
            cy0 += a.y;
            cnt += 1.0;
        }
    }
    if cnt > 0.0 {
        cx0 /= cnt;
        cy0 /= cnt;
    }

    // Flatten Z during 2D clean
    for a in &mut page.atoms {
        if scope.contains(&a.id) {
            a.z = 0.0;
        }
    }

    let rings = find_small_rings(page);
    let idx_map: HashMap<u64, usize> = page
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id, i))
        .collect();

    // First, gently regularize each ring polygon toward its ideal regular circumradius
    for _iter in 0..90 {
        let n = page.atoms.len();
        let mut fx = vec![0.0f32; n];
        let mut fy = vec![0.0f32; n];

        // 1. Bond length spring force
        for b in &page.bonds {
            if !scope.contains(&b.a) || !scope.contains(&b.b) {
                continue;
            }
            let (Some(&i), Some(&j)) = (idx_map.get(&b.a), idx_map.get(&b.b)) else {
                continue;
            };
            let dx = page.atoms[j].x - page.atoms[i].x;
            let dy = page.atoms[j].y - page.atoms[i].y;
            let dist = (dx * dx + dy * dy).sqrt().max(1e-3);
            let diff = (dist - target_bond_len) * 0.25;
            let ux = dx / dist;
            let uy = dy / dist;
            fx[i] += ux * diff;
            fy[i] += uy * diff;
            fx[j] -= ux * diff;
            fy[j] -= uy * diff;
        }

        // 2. Ring circularity / regular polygon idealization
        for ring in &rings {
            if !ring.iter().all(|id| scope.contains(id)) {
                continue;
            }
            let k = ring.len() as f32;
            let r_ideal = target_bond_len / (2.0 * (std::f32::consts::PI / k).sin());
            let mut rcx = 0.0;
            let mut rcy = 0.0;
            for &id in ring {
                if let Some(&idx) = idx_map.get(&id) {
                    rcx += page.atoms[idx].x;
                    rcy += page.atoms[idx].y;
                }
            }
            rcx /= k;
            rcy /= k;
            for &id in ring {
                if let Some(&idx) = idx_map.get(&id) {
                    let dx = page.atoms[idx].x - rcx;
                    let dy = page.atoms[idx].y - rcy;
                    let dist = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let pull = (r_ideal - dist) * 0.14;
                    fx[idx] += (dx / dist) * pull;
                    fy[idx] += (dy / dist) * pull;
                }
            }
        }

        // 3. Angle repulsion between neighbors of the same atom (pushes toward 120°/180°)
        for a in &page.atoms {
            if !scope.contains(&a.id) {
                continue;
            }
            let nbs: Vec<(usize, BondOrder)> = page
                .neighbors(a.id)
                .into_iter()
                .filter_map(|(nid, bd)| idx_map.get(&nid).map(|&idx| (idx, bd.order)))
                .collect();
            let deg = nbs.len();
            if deg < 2 {
                continue;
            }
            let has_triple = nbs.iter().any(|(_, o)| *o == BondOrder::Triple);
            let target_sep = if deg == 2 && has_triple {
                target_bond_len * 2.0
            } else if deg == 2 || deg == 3 {
                target_bond_len * 1.732 // 120 deg
            } else {
                target_bond_len * 1.414 // 90 deg
            };
            for p in 0..deg {
                for q in (p + 1)..deg {
                    let i = nbs[p].0;
                    let j = nbs[q].0;
                    let dx = page.atoms[j].x - page.atoms[i].x;
                    let dy = page.atoms[j].y - page.atoms[i].y;
                    let dist = (dx * dx + dy * dy).sqrt().max(1e-3);
                    if dist < target_sep {
                        let push = (target_sep - dist) * 0.08;
                        let ux = dx / dist;
                        let uy = dy / dist;
                        fx[i] -= ux * push;
                        fy[i] -= uy * push;
                        fx[j] += ux * push;
                        fy[j] += uy * push;
                    }
                }
            }
        }

        // 4. Short-range non-bonded steric repulsion
        let min_sep = target_bond_len * 0.85;
        for i in 0..n {
            if !scope.contains(&page.atoms[i].id) {
                continue;
            }
            for j in (i + 1)..n {
                if !scope.contains(&page.atoms[j].id) {
                    continue;
                }
                let dx = page.atoms[j].x - page.atoms[i].x;
                let dy = page.atoms[j].y - page.atoms[i].y;
                let d2 = dx * dx + dy * dy;
                if d2 < min_sep * min_sep && d2 > 1e-4 {
                    let d = d2.sqrt();
                    let push = (min_sep - d) * 0.12;
                    let ux = dx / d;
                    let uy = dy / d;
                    fx[i] -= ux * push;
                    fy[i] -= uy * push;
                    fx[j] += ux * push;
                    fy[j] += uy * push;
                }
            }
        }

        for i in 0..n {
            if scope.contains(&page.atoms[i].id) {
                page.atoms[i].x += fx[i].clamp(-8.0, 8.0);
                page.atoms[i].y += fy[i].clamp(-8.0, 8.0);
            }
        }
    }

    // Restore original centroid
    let mut cx1 = 0.0f32;
    let mut cy1 = 0.0f32;
    for a in &page.atoms {
        if scope.contains(&a.id) {
            cx1 += a.x;
            cy1 += a.y;
        }
    }
    if cnt > 0.0 {
        cx1 /= cnt;
        cy1 /= cnt;
        let dx = cx0 - cx1;
        let dy = cy0 - cy1;
        for a in &mut page.atoms {
            if scope.contains(&a.id) {
                a.x += dx;
                a.y += dy;
            }
        }
    }
}

/// 3D Structure Optimization (Ctrl+Shift+3):
/// Gives sp3/stereocenter atoms real 3D coordinates (Z displacement + chair-like pucker in saturated rings)
/// and minimizes 3D bond lengths, 3D tetrahedral/trigonal angles, and steric clashes.
pub fn optimize_3d(page: &mut Page, target_bond_len: f32, selected: &HashSet<u64>) {
    if page.atoms.is_empty() {
        return;
    }
    let scope: HashSet<u64> = if selected.is_empty() {
        page.atoms.iter().map(|a| a.id).collect()
    } else {
        selected.clone()
    };

    let rings = find_small_rings(page);
    let aromatic_atoms: HashSet<u64> = rings
        .iter()
        .filter(|r| is_ring_aromatic(page, r))
        .flat_map(|r| r.iter().copied())
        .collect();

    // Initial Z seeding: give stereo bonds & sp3 atoms out-of-plane Z seeds
    for (idx, a) in page.atoms.iter_mut().enumerate() {
        if !scope.contains(&a.id) {
            continue;
        }
        if !aromatic_atoms.contains(&a.id) && a.z.abs() < 0.01 {
            // Deterministic alternating seed so saturated rings buckle into chairs/envelopes
            let sign = if idx % 2 == 0 { 1.0 } else { -1.0 };
            a.z = sign * target_bond_len * 0.25;
        }
    }
    // Honor UpWedge / DownHash stereo hints
    let stereo_hints: Vec<(u64, f32)> = page
        .bonds
        .iter()
        .filter_map(|b| match b.stereo {
            BondStereo::UpWedge => Some((b.b, target_bond_len * 0.6)),
            BondStereo::DownHash => Some((b.b, -target_bond_len * 0.6)),
            _ => None,
        })
        .collect();
    for (aid, z) in stereo_hints {
        if scope.contains(&aid) {
            if let Some(a) = page.find_atom_mut(aid) {
                a.z = z;
            }
        }
    }

    let idx_map: HashMap<u64, usize> = page
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| (a.id, i))
        .collect();

    for _iter in 0..110 {
        let n = page.atoms.len();
        let mut fx = vec![0.0f32; n];
        let mut fy = vec![0.0f32; n];
        let mut fz = vec![0.0f32; n];

        // 1. 3D bond stretching with order-specific equilibrium lengths
        for b in &page.bonds {
            if !scope.contains(&b.a) || !scope.contains(&b.b) {
                continue;
            }
            let (Some(&i), Some(&j)) = (idx_map.get(&b.a), idx_map.get(&b.b)) else {
                continue;
            };
            let r0 = match b.order {
                BondOrder::Single | BondOrder::Coordinating => target_bond_len,
                BondOrder::Aromatic => target_bond_len * 0.91,
                BondOrder::Double => target_bond_len * 0.87,
                BondOrder::Triple => target_bond_len * 0.78,
            };
            let dx = page.atoms[j].x - page.atoms[i].x;
            let dy = page.atoms[j].y - page.atoms[i].y;
            let dz = page.atoms[j].z - page.atoms[i].z;
            let d = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-3);
            let pull = (d - r0) * 0.25;
            fx[i] += (dx / d) * pull;
            fy[i] += (dy / d) * pull;
            fz[i] += (dz / d) * pull;
            fx[j] -= (dx / d) * pull;
            fy[j] -= (dy / d) * pull;
            fz[j] -= (dz / d) * pull;
        }

        // 2. 3D angle bending (109.5° tetrahedral sp3 vs 120° trigonal sp2 vs 180° linear sp)
        for a in &page.atoms {
            if !scope.contains(&a.id) {
                continue;
            }
            let nbs: Vec<(usize, BondOrder)> = page
                .neighbors(a.id)
                .into_iter()
                .filter_map(|(nid, bd)| idx_map.get(&nid).map(|&idx| (idx, bd.order)))
                .collect();
            let deg = nbs.len();
            if deg < 2 {
                continue;
            }
            let has_triple = nbs.iter().any(|(_, o)| *o == BondOrder::Triple);
            let has_double = nbs
                .iter()
                .any(|(_, o)| matches!(o, BondOrder::Double | BondOrder::Aromatic));
            let target_sep = if has_triple {
                target_bond_len * 1.95
            } else if has_double || aromatic_atoms.contains(&a.id) {
                target_bond_len * 1.732 // 120°
            } else {
                target_bond_len * 1.633 // 109.47° tetrahedral (2 * sin(54.735°))
            };
            for p in 0..deg {
                for q in (p + 1)..deg {
                    let i = nbs[p].0;
                    let j = nbs[q].0;
                    let dx = page.atoms[j].x - page.atoms[i].x;
                    let dy = page.atoms[j].y - page.atoms[i].y;
                    let dz = page.atoms[j].z - page.atoms[i].z;
                    let d = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-3);
                    let diff = (target_sep - d) * 0.09;
                    fx[i] -= (dx / d) * diff;
                    fy[i] -= (dy / d) * diff;
                    fz[i] -= (dz / d) * diff;
                    fx[j] += (dx / d) * diff;
                    fy[j] += (dy / d) * diff;
                    fz[j] += (dz / d) * diff;
                }
            }
        }

        // 3. Keep aromatic rings planar (pull toward mean Z of the ring)
        for ring in &rings {
            if !is_ring_aromatic(page, ring) || !ring.iter().all(|id| scope.contains(id)) {
                continue;
            }
            let mean_z: f32 = ring
                .iter()
                .filter_map(|id| idx_map.get(id).map(|&i| page.atoms[i].z))
                .sum::<f32>()
                / (ring.len() as f32);
            for &id in ring {
                if let Some(&i) = idx_map.get(&id) {
                    fz[i] += (mean_z - page.atoms[i].z) * 0.25;
                }
            }
        }

        // 4. 3D steric repulsion
        let min_sep = target_bond_len * 0.9;
        for i in 0..n {
            if !scope.contains(&page.atoms[i].id) {
                continue;
            }
            for j in (i + 1)..n {
                if !scope.contains(&page.atoms[j].id) {
                    continue;
                }
                let dx = page.atoms[j].x - page.atoms[i].x;
                let dy = page.atoms[j].y - page.atoms[i].y;
                let dz = page.atoms[j].z - page.atoms[i].z;
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 < min_sep * min_sep && d2 > 1e-4 {
                    let d = d2.sqrt();
                    let push = (min_sep - d) * 0.1;
                    fx[i] -= (dx / d) * push;
                    fy[i] -= (dy / d) * push;
                    fz[i] -= (dz / d) * push;
                    fx[j] += (dx / d) * push;
                    fy[j] += (dy / d) * push;
                    fz[j] += (dz / d) * push;
                }
            }
        }

        for i in 0..n {
            if scope.contains(&page.atoms[i].id) {
                page.atoms[i].x += fx[i].clamp(-7.0, 7.0);
                page.atoms[i].y += fy[i].clamp(-7.0, 7.0);
                page.atoms[i].z += fz[i].clamp(-7.0, 7.0);
            }
        }
    }
}

/// Rotate atoms in 3D space around their centroid (interactive 3D Rotation tool).
pub fn rotate_3d(page: &mut Page, selected: &HashSet<u64>, yaw: f32, pitch: f32) {
    let scope: Vec<usize> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| selected.is_empty() || selected.contains(&a.id))
        .map(|(i, _)| i)
        .collect();
    if scope.is_empty() {
        return;
    }
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;
    for &i in &scope {
        cx += page.atoms[i].x;
        cy += page.atoms[i].y;
        cz += page.atoms[i].z;
    }
    let k = scope.len() as f32;
    cx /= k;
    cy /= k;
    cz /= k;

    let (sy, cy_cos) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();

    for &i in &scope {
        let x0 = page.atoms[i].x - cx;
        let y0 = page.atoms[i].y - cy;
        let z0 = page.atoms[i].z - cz;
        // Yaw around Y axis
        let x1 = x0 * cy_cos + z0 * sy;
        let z1 = -x0 * sy + z0 * cy_cos;
        // Pitch around X axis
        let y2 = y0 * cp - z1 * sp;
        let z2 = y0 * sp + z1 * cp;
        page.atoms[i].x = cx + x1;
        page.atoms[i].y = cy + y2;
        page.atoms[i].z = cz + z2;
    }
}

/// Add explicit hydrogens to all atoms (or selected atoms).
pub fn add_explicit_hydrogens(page: &mut Page, bond_len: f32, selected: &HashSet<u64>) -> usize {
    let targets: Vec<(u64, u8)> = page
        .atoms
        .iter()
        .filter(|a| selected.is_empty() || selected.contains(&a.id))
        .map(|a| (a.id, implicit_hydrogens(page, a)))
        .filter(|(_, h)| *h > 0)
        .collect();

    let h_len = bond_len * 0.78;
    let mut added = 0;
    for &(aid, count) in &targets {
        for _ in 0..count {
            let angle = best_sprout_angle(page, aid);
            let Some(atom) = page.find_atom(aid) else {
                continue;
            };
            let hx = atom.x + angle.cos() * h_len;
            let hy = atom.y + angle.sin() * h_len;
            let hid = page.add_atom("H", hx, hy);
            page.add_bond(aid, hid, BondOrder::Single);
            added += 1;
        }
    }
    for (aid, _) in targets {
        declare_hydrogens(page, aid, 0);
    }
    added
}

/// Pin the implicit hydrogen count of an atom when the valence rules would give another one.
fn declare_hydrogens(page: &mut Page, atom_id: u64, count: u8) {
    let differs = page
        .find_atom(atom_id)
        .is_some_and(|a| implicit_hydrogens(page, a) != count);
    if differs {
        if let Some(a) = page.find_atom_mut(atom_id) {
            a.explicit_h = Some(count);
        }
    }
}

/// Remove explicit non-charged, non-isotopic, non-stereo hydrogen atoms attached to heavy atoms.
pub fn remove_explicit_hydrogens(page: &mut Page, selected: &HashSet<u64>) -> usize {
    let mut to_remove = Vec::new();
    let mut expected: BTreeMap<u64, u8> = BTreeMap::new();
    for a in &page.atoms {
        if a.element != "H"
            || a.charge != 0
            || a.isotope.is_some()
            || !(selected.is_empty() || selected.contains(&a.id))
        {
            continue;
        }
        let nbs = page.neighbors(a.id);
        let [(heavy_id, bond)] = nbs.as_slice() else {
            continue;
        };
        if bond.stereo != BondStereo::None {
            continue;
        }
        to_remove.push(a.id);
        if let Some(heavy) = page.find_atom(*heavy_id) {
            *expected.entry(*heavy_id).or_insert_with(|| implicit_hydrogens(page, heavy)) += 1;
        }
    }

    page.remove_atoms(&to_remove);
    for (id, count) in expected {
        declare_hydrogens(page, id, count);
    }
    to_remove.len()
}

/// Detect and toggle common prototropic tautomerisms (keto <-> enol, amide <-> imidic acid).
pub fn toggle_tautomer(page: &mut Page, selected: &HashSet<u64>) -> Option<String> {
    let scope: HashSet<u64> = if selected.is_empty() {
        page.atoms.iter().map(|a| a.id).collect()
    } else {
        selected.clone()
    };

    // Pattern 1: Keto -> Enol: O=C-CH  =>  HO-C=C
    let bond_snapshot = page.bonds.clone();
    for b_co in &bond_snapshot {
        if b_co.order != BondOrder::Double || !scope.contains(&b_co.a) || !scope.contains(&b_co.b) {
            continue;
        }
        let (Some(a1), Some(a2)) = (page.find_atom(b_co.a), page.find_atom(b_co.b)) else {
            continue;
        };
        let (c_id, het_id) = if a1.element == "C" && matches!(a2.element.as_str(), "O" | "N") {
            (a1.id, a2.id)
        } else if a2.element == "C" && matches!(a1.element.as_str(), "O" | "N") {
            (a2.id, a1.id)
        } else {
            continue;
        };
        for (nb_id, b_cc) in page.neighbors(c_id) {
            if nb_id == het_id || b_cc.order != BondOrder::Single {
                continue;
            }
            if let Some(nb) = page.find_atom(nb_id) {
                if matches!(nb.element.as_str(), "C" | "N") && implicit_hydrogens(page, nb) >= 1 {
                    let b_co_id = b_co.id;
                    let b_cc_id = b_cc.id;
                    if let Some(b1) = page.find_bond_mut(b_co_id) {
                        b1.order = BondOrder::Single;
                    }
                    if let Some(b2) = page.find_bond_mut(b_cc_id) {
                        b2.order = BondOrder::Double;
                    }
                    page.reset_hydrogens(&[c_id, het_id, nb_id]);
                    return Some("Converted keto/amide form → enol/imidic tautomer".into());
                }
            }
        }
    }

    // Pattern 2: Enol -> Keto: HO-C=C  =>  O=C-CH
    for b_cc in &bond_snapshot {
        if b_cc.order != BondOrder::Double || !scope.contains(&b_cc.a) || !scope.contains(&b_cc.b) {
            continue;
        }
        for &(c_id, other_id) in &[(b_cc.a, b_cc.b), (b_cc.b, b_cc.a)] {
            let Some(c_atom) = page.find_atom(c_id) else {
                continue;
            };
            if c_atom.element != "C" {
                continue;
            }
            for (het_id, b_ch) in page.neighbors(c_id) {
                if het_id == other_id || b_ch.order != BondOrder::Single {
                    continue;
                }
                if let Some(het) = page.find_atom(het_id) {
                    if matches!(het.element.as_str(), "O" | "N") && implicit_hydrogens(page, het) >= 1
                    {
                        let b_cc_id = b_cc.id;
                        let b_ch_id = b_ch.id;
                        if let Some(b1) = page.find_bond_mut(b_cc_id) {
                            b1.order = BondOrder::Single;
                        }
                        if let Some(b2) = page.find_bond_mut(b_ch_id) {
                            b2.order = BondOrder::Double;
                        }
                        page.reset_hydrogens(&[c_id, het_id, other_id]);
                        return Some("Converted enol/imidic form → keto/amide tautomer".into());
                    }
                }
            }
        }
    }
    None
}

/// Auto-number atoms left-to-right, top-to-bottom.
pub fn auto_renumber(page: &mut Page, selected: &HashSet<u64>) {
    let mut order: Vec<(usize, f32, f32)> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| selected.is_empty() || selected.contains(&a.id))
        .map(|(i, a)| (i, a.x, a.y))
        .collect();
    order.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
    });
    for (num, (idx, _, _)) in order.into_iter().enumerate() {
        page.atoms[idx].atom_number = Some((num + 1) as u32);
    }
}

pub fn clear_numbering(page: &mut Page) {
    for a in &mut page.atoms {
        a.atom_number = None;
    }
}

/// Outcome of a stereodescriptor pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StereoSummary {
    pub assigned: usize,
    /// Drawn stereocentres left without a descriptor because their priorities could not be ranked.
    pub undetermined: usize,
}

/// Experimental R/S descriptors for tetrahedral centres drawn with a wedge or hash bond.
///
/// Priorities compare only the atomic number of the direct neighbours. When two neighbours tie,
/// the centre gets no descriptor, because ranking them needs the full CIP rules.
pub fn generate_stereo_descriptors(page: &mut Page) -> StereoSummary {
    let mut summary = StereoSummary::default();
    let descriptors: Vec<Option<String>> = page
        .atoms
        .iter()
        .map(|atom| {
            let nbs = page.neighbors(atom.id);
            let mut ligands: Vec<(u8, [f32; 3])> = Vec::new();
            let mut has_stereo = false;
            for (nb_id, bond) in &nbs {
                if bond.order != BondOrder::Single {
                    return None;
                }
                let nb = page.find_atom(*nb_id)?;
                let (dx, dy) = (nb.x - atom.x, atom.y - nb.y); // screen Y points down
                let len = dx.hypot(dy).max(1e-3);
                // A wedge describes the atom at its narrow end only
                let z = match bond.stereo {
                    BondStereo::UpWedge if bond.a == atom.id => 0.6,
                    BondStereo::DownHash if bond.a == atom.id => -0.6,
                    _ => 0.0,
                };
                has_stereo |= z != 0.0;
                ligands.push((lookup_element(&nb.element)?.z, [dx / len, dy / len, z]));
            }
            if !has_stereo {
                return None;
            }
            match (ligands.len(), implicit_hydrogens(page, atom)) {
                (4, 0) => {}
                (3, 1) => {
                    let opposite = |k: usize| -ligands.iter().map(|l| l.1[k]).sum::<f32>();
                    let h = [opposite(0), opposite(1), opposite(2)];
                    ligands.push((1, h));
                }
                _ => return None,
            }
            ligands.sort_by_key(|l| std::cmp::Reverse(l.0));
            if ligands.windows(2).any(|w| w[0].0 == w[1].0) {
                summary.undetermined += 1;
                return None;
            }
            let from_lowest = |i: usize| {
                let (p, d) = (ligands[i].1, ligands[3].1);
                [p[0] - d[0], p[1] - d[1], p[2] - d[2]]
            };
            let (a, b, c) = (from_lowest(0), from_lowest(1), from_lowest(2));
            let volume = a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0]);
            if volume.abs() < 1e-3 {
                summary.undetermined += 1;
                return None;
            }
            summary.assigned += 1;
            Some(if volume < 0.0 { "(R)".into() } else { "(S)".into() })
        })
        .collect();
    for (atom, descriptor) in page.atoms.iter_mut().zip(descriptors) {
        atom.stereo_descriptor = descriptor;
    }
    summary
}

/// Flip selected atoms (or all atoms) horizontally or vertically around their centroid.
pub fn flip_atoms(page: &mut Page, selected: &HashSet<u64>, horizontal: bool) {
    let scope: Vec<usize> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| selected.is_empty() || selected.contains(&a.id))
        .map(|(i, _)| i)
        .collect();
    if scope.is_empty() {
        return;
    }
    let cx = scope.iter().map(|&i| page.atoms[i].x).sum::<f32>() / scope.len() as f32;
    let cy = scope.iter().map(|&i| page.atoms[i].y).sum::<f32>() / scope.len() as f32;
    for &i in &scope {
        if horizontal {
            page.atoms[i].x = 2.0 * cx - page.atoms[i].x;
        } else {
            page.atoms[i].y = 2.0 * cy - page.atoms[i].y;
        }
    }
}

/// Rotate the fragment containing `bond_id` so the bond lies horizontally or vertically.
pub fn align_bond_axis(page: &mut Page, bond_id: u64, vertical: bool) {
    let Some(bond) = page.find_bond(bond_id).cloned() else {
        return;
    };
    let (Some(a1), Some(a2)) = (page.find_atom(bond.a), page.find_atom(bond.b)) else {
        return;
    };
    let cur = (a2.y - a1.y).atan2(a2.x - a1.x);
    let target = if vertical {
        std::f32::consts::FRAC_PI_2
    } else {
        0.0
    };
    let delta = target - cur;
    let cx = (a1.x + a2.x) * 0.5;
    let cy = (a1.y + a2.y) * 0.5;

    let frag = connected_fragments(page)
        .into_iter()
        .find(|f| f.contains(&bond.a))
        .unwrap_or_default();
    let (s, c) = delta.sin_cos();
    for aid in frag {
        if let Some(a) = page.find_atom_mut(aid) {
            let dx = a.x - cx;
            let dy = a.y - cy;
            a.x = cx + dx * c - dy * s;
            a.y = cy + dx * s + dy * c;
        }
    }
}

/// Flip the smaller substituent across a bond axis ("Flip on Bond").
pub fn flip_on_bond(page: &mut Page, bond_id: u64) {
    let Some(bond) = page.find_bond(bond_id).cloned() else {
        return;
    };
    let (Some(a1), Some(a2)) = (page.find_atom(bond.a), page.find_atom(bond.b)) else {
        return;
    };
    let (x1, y1, x2, y2) = (a1.x, a1.y, a2.x, a2.y);
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len2 = (dx * dx + dy * dy).max(1e-6);

    // Reflect entire fragment containing this bond across the bond line
    let frag = connected_fragments(page)
        .into_iter()
        .find(|f| f.contains(&bond.a))
        .unwrap_or_default();
    for aid in frag {
        if let Some(a) = page.find_atom_mut(aid) {
            let t = ((a.x - x1) * dx + (a.y - y1) * dy) / len2;
            let px = x1 + t * dx;
            let py = y1 + t * dy;
            a.x = 2.0 * px - a.x;
            a.y = 2.0 * py - a.y;
        }
    }
}

/// Rotate selected (or all) atoms in 2D by `angle_rad` around their centroid.
pub fn rotate_2d(page: &mut Page, selected: &HashSet<u64>, angle_rad: f32) {
    let scope: Vec<usize> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| selected.is_empty() || selected.contains(&a.id))
        .map(|(i, _)| i)
        .collect();
    if scope.is_empty() {
        return;
    }
    let cx = scope.iter().map(|&i| page.atoms[i].x).sum::<f32>() / scope.len() as f32;
    let cy = scope.iter().map(|&i| page.atoms[i].y).sum::<f32>() / scope.len() as f32;
    let (s, c) = angle_rad.sin_cos();
    for &i in &scope {
        let dx = page.atoms[i].x - cx;
        let dy = page.atoms[i].y - cy;
        page.atoms[i].x = cx + dx * c - dy * s;
        page.atoms[i].y = cy + dx * s + dy * c;
    }
}

pub fn scale_2d(page: &mut Page, selected: &HashSet<u64>, factor: f32) {
    let scope: Vec<usize> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| selected.is_empty() || selected.contains(&a.id))
        .map(|(i, _)| i)
        .collect();
    if scope.is_empty() {
        return;
    }
    let cx = scope.iter().map(|&i| page.atoms[i].x).sum::<f32>() / scope.len() as f32;
    let cy = scope.iter().map(|&i| page.atoms[i].y).sum::<f32>() / scope.len() as f32;
    for &i in &scope {
        page.atoms[i].x = cx + (page.atoms[i].x - cx) * factor;
        page.atoms[i].y = cy + (page.atoms[i].y - cy) * factor;
    }
}

/// Build a welcoming default Caffeine molecule cleanly laid out on Page 1.
pub fn build_caffeine_demo(cx: f32, cy: f32) -> Page {
    let mut page = Page::new("Page 1");
    let l = DEFAULT_BOND_LENGTH;
    // 6-membered pyrimidinedione ring (flat top/bottom oriented neatly)
    let r6 = l;
    let mut ring6 = Vec::new();
    let elems6 = ["N", "C", "N", "C", "C", "C"];
    for (i, &elem) in elems6.iter().enumerate() {
        let ang = std::f32::consts::PI / 6.0 + (i as f32) * std::f32::consts::FRAC_PI_3;
        let x = cx - l * 0.55 + r6 * ang.cos();
        let y = cy + r6 * ang.sin();
        ring6.push(page.add_atom(elem, x, y));
    }
    // ring6 indices:
    // 0: bottom-right (30°), 1: bottom (90°), 2: bottom-left (150°),
    // 3: top-left (210°), 4: top (270°), 5: top-right (330°)
    // Let's re-label for exact caffeine connectivity:
    // 5 (top-right) = C4, 0 (bottom-right) = C5 (shared with imidazole!)
    // 1 (bottom) = C6(=O), 2 (bottom-left) = N1(-CH3), 3 (top-left) = C2(=O), 4 (top) = N3(-CH3)
    let correct_elems = ["C", "C", "N", "C", "N", "C"];
    for (i, &id) in ring6.iter().enumerate() {
        if let Some(a) = page.find_atom_mut(id) {
            a.element = correct_elems[i].into();
        }
    }
    page.add_bond(ring6[0], ring6[1], BondOrder::Single);
    page.add_bond(ring6[1], ring6[2], BondOrder::Single);
    page.add_bond(ring6[2], ring6[3], BondOrder::Single);
    page.add_bond(ring6[3], ring6[4], BondOrder::Single);
    page.add_bond(ring6[4], ring6[5], BondOrder::Single);
    page.add_bond(ring6[5], ring6[0], BondOrder::Double);

    // 5-membered imidazole fused along edge ring6[5] (top-right) - ring6[0] (bottom-right)
    let (pt_x, pt_y) = {
        let a = page.find_atom(ring6[5]).unwrap();
        (a.x, a.y)
    };
    let (pb_x, pb_y) = {
        let a = page.find_atom(ring6[0]).unwrap();
        (a.x, a.y)
    };
    let mx = (pt_x + pb_x) * 0.5;
    let my = (pt_y + pb_y) * 0.5;
    let n7 = page.add_atom("N", pt_x + l * (18.0_f32.to_radians()).cos(), pt_y - l * (18.0_f32.to_radians()).sin());
    let n9 = page.add_atom("N", pb_x + l * (18.0_f32.to_radians()).cos(), pb_y + l * (18.0_f32.to_radians()).sin());
    let c8 = page.add_atom(
        "C",
        mx + l * ((18.0_f32.to_radians()).cos() + (54.0_f32.to_radians()).cos()),
        my,
    );
    page.add_bond(ring6[5], n7, BondOrder::Single);
    page.add_bond(n7, c8, BondOrder::Double);
    page.add_bond(c8, n9, BondOrder::Single);
    page.add_bond(n9, ring6[0], BondOrder::Single);

    // Carbonyl oxygens on C6 (ring6[1]) and C2 (ring6[3])
    let (c6x, c6y) = {
        let a = page.find_atom(ring6[1]).unwrap();
        (a.x, a.y)
    };
    let o6 = page.add_atom("O", c6x, c6y + l);
    page.add_bond(ring6[1], o6, BondOrder::Double);

    let (c2x, c2y) = {
        let a = page.find_atom(ring6[3]).unwrap();
        (a.x, a.y)
    };
    let o2 = page.add_atom("O", c2x - l * 0.866, c2y - l * 0.5);
    page.add_bond(ring6[3], o2, BondOrder::Double);

    // Three methyl groups: on N1 (ring6[2]), N3 (ring6[4]), and N9 (n9)
    let (n1x, n1y) = {
        let a = page.find_atom(ring6[2]).unwrap();
        (a.x, a.y)
    };
    let m1 = page.add_atom("C", n1x - l * 0.866, n1y + l * 0.5);
    page.add_bond(ring6[2], m1, BondOrder::Single);

    let (n3x, n3y) = {
        let a = page.find_atom(ring6[4]).unwrap();
        (a.x, a.y)
    };
    let m3 = page.add_atom("C", n3x, n3y - l);
    page.add_bond(ring6[4], m3, BondOrder::Single);

    let (n9x, n9y) = {
        let a = page.find_atom(n9).unwrap();
        (a.x, a.y)
    };
    let m9 = page.add_atom("C", n9x + l * 0.5, n9y + l * 0.866);
    page.add_bond(n9, m9, BondOrder::Single);

    page
}
