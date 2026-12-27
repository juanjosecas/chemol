use std::collections::{HashMap, HashSet, VecDeque};

use crate::chemistry::{calculate_properties, clean_structure, implicit_hydrogens};
use crate::elements::lookup_element;
use crate::model::{
    BondOrder, BondStereo, CarbonLabelMode, ColorScheme, Document, ImplicitHMode, Page,
    StructureStyle, DEFAULT_BOND_LENGTH,
};

/// Parse a SMILES string and lay out clean 2D coordinates onto a new or existing Page.
pub fn import_smiles(
    page: &mut Page,
    smiles: &str,
    center_x: f32,
    center_y: f32,
    bond_len: f32,
) -> Result<Vec<u64>, String> {
    let s = smiles.trim();
    if s.is_empty() {
        return Err("SMILES string is empty.".into());
    }

    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut stack: Vec<u64> = Vec::new();
    let mut ring_open: HashMap<u32, (u64, Option<BondOrder>)> = HashMap::new();
    let mut prev_atom: Option<u64> = None;
    let mut pending_bond: Option<BondOrder> = None;
    let mut created: Vec<u64> = Vec::new();
    let mut aromatic_atoms: HashSet<u64> = HashSet::new();

    while i < chars.len() {
        let ch = chars[i];
        match ch {
            ' ' | '\t' | '\n' | '\r' => {
                break; // SMILES stops at whitespace (name may follow)
            }
            '.' => {
                prev_atom = None;
                pending_bond = None;
                i += 1;
            }
            '(' => {
                if let Some(p) = prev_atom {
                    stack.push(p);
                } else {
                    return Err(format!("Unexpected '(' at position {}", i));
                }
                i += 1;
            }
            ')' => {
                prev_atom = stack.pop();
                pending_bond = None;
                i += 1;
            }
            '-' => {
                pending_bond = Some(BondOrder::Single);
                i += 1;
            }
            '=' => {
                pending_bond = Some(BondOrder::Double);
                i += 1;
            }
            '#' => {
                pending_bond = Some(BondOrder::Triple);
                i += 1;
            }
            ':' => {
                pending_bond = Some(BondOrder::Aromatic);
                i += 1;
            }
            '/' | '\\' => {
                pending_bond = Some(BondOrder::Single);
                i += 1;
            }
            '%' | '0'..='9' => {
                let rnum = if ch == '%' {
                    if i + 2 >= chars.len() {
                        return Err("Truncated two-digit ring closure".into());
                    }
                    let d1 = chars[i + 1].to_digit(10);
                    let d2 = chars[i + 2].to_digit(10);
                    i += 3;
                    match (d1, d2) {
                        (Some(a), Some(b)) => a * 10 + b,
                        _ => return Err("Invalid % ring number".into()),
                    }
                } else {
                    let d = ch.to_digit(10).unwrap();
                    i += 1;
                    d
                };
                let Some(cur) = prev_atom else {
                    return Err(format!("Ring digit {} without preceding atom", rnum));
                };
                if let Some((other, open_bond)) = ring_open.remove(&rnum) {
                    let order = pending_bond
                        .or(open_bond)
                        .unwrap_or_else(|| {
                            if aromatic_atoms.contains(&cur) && aromatic_atoms.contains(&other) {
                                BondOrder::Aromatic
                            } else {
                                BondOrder::Single
                            }
                        });
                    page.add_bond(cur, other, order);
                } else {
                    ring_open.insert(rnum, (cur, pending_bond));
                }
                pending_bond = None;
            }
            '[' => {
                // Bracket atom: [isotope? symbol stereo? Hcount? charge?]
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err("Unclosed '[' in SMILES".into());
                }
                let inner: String = chars[start..i].iter().collect();
                i += 1;
                let (el, iso, charge, is_arom) = parse_bracket_atom(&inner)?;
                let id = page.add_atom(el, center_x, center_y);
                if let Some(a) = page.find_atom_mut(id) {
                    a.isotope = iso;
                    a.charge = charge;
                }
                if is_arom {
                    aromatic_atoms.insert(id);
                }
                if let Some(p) = prev_atom {
                    let order = pending_bond.unwrap_or_else(|| {
                        if is_arom && aromatic_atoms.contains(&p) {
                            BondOrder::Aromatic
                        } else {
                            BondOrder::Single
                        }
                    });
                    page.add_bond(p, id, order);
                }
                created.push(id);
                prev_atom = Some(id);
                pending_bond = None;
            }
            _ if ch.is_ascii_alphabetic() => {
                let (el, is_arom, adv) = parse_organic_atom(&chars[i..])?;
                i += adv;
                let id = page.add_atom(el, center_x, center_y);
                if is_arom {
                    aromatic_atoms.insert(id);
                }
                if let Some(p) = prev_atom {
                    let order = pending_bond.unwrap_or_else(|| {
                        if is_arom && aromatic_atoms.contains(&p) {
                            BondOrder::Aromatic
                        } else {
                            BondOrder::Single
                        }
                    });
                    page.add_bond(p, id, order);
                }
                created.push(id);
                prev_atom = Some(id);
                pending_bond = None;
            }
            _ => {
                return Err(format!("Unsupported character '{}' at position {}", ch, i));
            }
        }
    }

    if created.is_empty() {
        return Err("No atoms parsed from SMILES.".into());
    }

    // Generate clean initial 2D coordinates via BFS tree layout + clean_structure
    layout_imported_atoms(page, &created, center_x, center_y, bond_len);
    let sel: HashSet<u64> = created.iter().copied().collect();
    clean_structure(page, bond_len, &sel);

    Ok(created)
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
    Ok((c0.to_string(), false, 1))
}

fn parse_bracket_atom(inner: &str) -> Result<(String, Option<u16>, i8, bool), String> {
    let cs: Vec<char> = inner.chars().collect();
    let mut i = 0;
    let mut iso_str = String::new();
    while i < cs.len() && cs[i].is_ascii_digit() {
        iso_str.push(cs[i]);
        i += 1;
    }
    let iso = if iso_str.is_empty() {
        None
    } else {
        iso_str.parse::<u16>().ok()
    };
    if i >= cs.len() {
        return Err(format!("Empty bracket atom '[{}]'", inner));
    }
    let is_arom = cs[i].is_ascii_lowercase();
    let mut sym = String::new();
    sym.push(cs[i].to_ascii_uppercase());
    i += 1;
    if i < cs.len() && cs[i].is_ascii_lowercase() {
        sym.push(cs[i]);
        i += 1;
    }
    let mut charge: i8 = 0;
    while i < cs.len() {
        match cs[i] {
            '+' => {
                i += 1;
                if i < cs.len() && cs[i].is_ascii_digit() {
                    charge = charge.saturating_add(cs[i].to_digit(10).unwrap() as i8);
                    i += 1;
                } else {
                    charge = charge.saturating_add(1);
                }
            }
            '-' => {
                i += 1;
                if i < cs.len() && cs[i].is_ascii_digit() {
                    charge = charge.saturating_sub(cs[i].to_digit(10).unwrap() as i8);
                    i += 1;
                } else {
                    charge = charge.saturating_sub(1);
                }
            }
            _ => i += 1,
        }
    }
    Ok((sym, iso, charge.clamp(-8, 8), is_arom))
}

fn layout_imported_atoms(page: &mut Page, ids: &[u64], cx: f32, cy: f32, bond_len: f32) {
    let id_set: HashSet<u64> = ids.iter().copied().collect();
    let mut placed: HashSet<u64> = HashSet::new();
    let mut frag_offset = 0.0f32;

    for &start in ids {
        if placed.contains(&start) {
            continue;
        }
        let mut q = VecDeque::new();
        let mut parent_angle: HashMap<u64, f32> = HashMap::new();
        if let Some(a) = page.find_atom_mut(start) {
            a.x = cx + frag_offset;
            a.y = cy;
        }
        placed.insert(start);
        parent_angle.insert(start, -std::f32::consts::FRAC_PI_6);
        q.push_back(start);

        while let Some(u) = q.pop_front() {
            let (ux, uy) = page
                .find_atom(u)
                .map(|a| (a.x, a.y))
                .unwrap_or((cx, cy));
            let base_ang = parent_angle.get(&u).copied().unwrap_or(0.0);
            let nbs: Vec<u64> = page
                .neighbors(u)
                .into_iter()
                .map(|(nid, _)| nid)
                .filter(|nid| id_set.contains(nid) && !placed.contains(nid))
                .collect();

            let k = nbs.len();
            for (idx, v) in nbs.into_iter().enumerate() {
                let offset = match (k, idx) {
                    (1, 0) => {
                        // Zigzag alternating up/down
                        if base_ang.sin() >= 0.0 {
                            -std::f32::consts::FRAC_PI_3
                        } else {
                            std::f32::consts::FRAC_PI_3
                        }
                    }
                    (2, 0) => -std::f32::consts::FRAC_PI_3,
                    (2, 1) => std::f32::consts::FRAC_PI_3,
                    _ => -std::f32::consts::FRAC_PI_2 + (idx as f32) * std::f32::consts::FRAC_PI_2,
                };
                let ang = base_ang + offset;
                if let Some(av) = page.find_atom_mut(v) {
                    av.x = ux + ang.cos() * bond_len;
                    av.y = uy + ang.sin() * bond_len;
                }
                placed.insert(v);
                parent_angle.insert(v, ang);
                q.push_back(v);
            }
        }
        frag_offset += bond_len * 3.5;
    }

    // Center the whole imported structure at (cx, cy)
    let mut mx = 0.0;
    let mut my = 0.0;
    for &id in ids {
        if let Some(a) = page.find_atom(id) {
            mx += a.x;
            my += a.y;
        }
    }
    mx /= ids.len().max(1) as f32;
    my /= ids.len().max(1) as f32;
    for &id in ids {
        if let Some(a) = page.find_atom_mut(id) {
            a.x += cx - mx;
            a.y += cy - my;
        }
    }
}

/// Generate a SMILES string for the current page (or selected atoms).
pub fn export_smiles(page: &Page, selected: &HashSet<u64>) -> String {
    let scope: Vec<u64> = page
        .atoms
        .iter()
        .filter(|a| selected.is_empty() || selected.contains(&a.id))
        .map(|a| a.id)
        .collect();
    if scope.is_empty() {
        return String::new();
    }
    let scope_set: HashSet<u64> = scope.iter().copied().collect();

    // First pass: DFS to find back-edges (ring closures)
    let mut visited = HashSet::new();
    let mut parent: HashMap<u64, u64> = HashMap::new();
    let mut ring_closures: HashMap<(u64, u64), u32> = HashMap::new();
    let mut next_ring = 1u32;

    fn dfs_rings(
        u: u64,
        page: &Page,
        scope: &HashSet<u64>,
        visited: &mut HashSet<u64>,
        parent: &mut HashMap<u64, u64>,
        ring_closures: &mut HashMap<(u64, u64), u32>,
        next_ring: &mut u32,
    ) {
        visited.insert(u);
        for (v, _) in page.neighbors(u) {
            if !scope.contains(&v) {
                continue;
            }
            if !visited.contains(&v) {
                parent.insert(v, u);
                dfs_rings(v, page, scope, visited, parent, ring_closures, next_ring);
            } else if parent.get(&u) != Some(&v) {
                let key = if u < v { (u, v) } else { (v, u) };
                ring_closures.entry(key).or_insert_with(|| {
                    let r = *next_ring;
                    *next_ring += 1;
                    r
                });
            }
        }
    }

    for &id in &scope {
        if !visited.contains(&id) {
            dfs_rings(
                id,
                page,
                &scope_set,
                &mut visited,
                &mut parent,
                &mut ring_closures,
                &mut next_ring,
            );
        }
    }

    // Second pass: emit SMILES
    let mut emitted = HashSet::new();
    let mut out_parts = Vec::new();

    fn emit_dfs(
        u: u64,
        from: Option<u64>,
        page: &Page,
        scope: &HashSet<u64>,
        emitted: &mut HashSet<u64>,
        ring_closures: &HashMap<(u64, u64), u32>,
        buf: &mut String,
    ) {
        emitted.insert(u);
        if let Some(a) = page.find_atom(u) {
            let needs_bracket = a.charge != 0
                || a.isotope.is_some()
                || !matches!(
                    a.element.as_str(),
                    "B" | "C" | "N" | "O" | "P" | "S" | "F" | "Cl" | "Br" | "I"
                );
            if needs_bracket {
                buf.push('[');
                if let Some(iso) = a.isotope {
                    buf.push_str(&iso.to_string());
                }
                buf.push_str(&a.element);
                let ih = implicit_hydrogens(page, a);
                if ih == 1 {
                    buf.push('H');
                } else if ih > 1 {
                    buf.push_str(&format!("H{}", ih));
                }
                if a.charge > 0 {
                    buf.push('+');
                    if a.charge > 1 {
                        buf.push_str(&a.charge.to_string());
                    }
                } else if a.charge < 0 {
                    buf.push('-');
                    if a.charge < -1 {
                        buf.push_str(&(-a.charge).to_string());
                    }
                }
                buf.push(']');
            } else {
                buf.push_str(&a.element);
            }
        }

        // Emit ring digits attached to u
        let nbs = page.neighbors(u);
        for &(v, bd) in &nbs {
            if !scope.contains(&v) {
                continue;
            }
            let key = if u < v { (u, v) } else { (v, u) };
            if let Some(&rnum) = ring_closures.get(&key) {
                if !emitted.contains(&v) {
                    buf.push_str(bond_smiles_char(bd.order));
                }
                if rnum >= 10 {
                    buf.push_str(&format!("%{}", rnum));
                } else {
                    buf.push_str(&rnum.to_string());
                }
            }
        }

        // Tree children
        let children: Vec<(u64, BondOrder)> = nbs
            .into_iter()
            .filter(|&(v, _)| {
                scope.contains(&v)
                    && Some(v) != from
                    && !emitted.contains(&v)
                    && !ring_closures.contains_key(&if u < v { (u, v) } else { (v, u) })
            })
            .map(|(v, bd)| (v, bd.order))
            .collect();

        for (idx, (v, order)) in children.iter().enumerate() {
            let is_last = idx + 1 == children.len();
            if !is_last {
                buf.push('(');
            }
            buf.push_str(bond_smiles_char(*order));
            emit_dfs(*v, Some(u), page, scope, emitted, ring_closures, buf);
            if !is_last {
                buf.push(')');
            }
        }
    }

    for &id in &scope {
        if !emitted.contains(&id) {
            let mut s = String::new();
            emit_dfs(
                id,
                None,
                page,
                &scope_set,
                &mut emitted,
                &ring_closures,
                &mut s,
            );
            out_parts.push(s);
        }
    }
    out_parts.join(".")
}

fn bond_smiles_char(order: BondOrder) -> &'static str {
    match order {
        BondOrder::Single | BondOrder::Coordinating => "",
        BondOrder::Double => "=",
        BondOrder::Triple => "#",
        BondOrder::Aromatic => ":",
    }
}

/// Export current page to MDL Molfile V2000 (.mol) format.
pub fn export_mol_v2000(page: &Page) -> String {
    let mut out = String::new();
    out.push_str(&format!("{}\n", page.name));
    out.push_str("  CheMol 1.0            2D\n\n");
    out.push_str(&format!(
        "{:>3}{:>3}  0  0  0  0  0  0  0  0999 V2000\n",
        page.atoms.len().min(999),
        page.bonds.len().min(999)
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
        out.push_str(&format!(
            "{:>10.4}{:>10.4}{:>10.4} {:<3} 0{:>3}  0  0  0  0  0  0  0  0  0  0\n",
            x, y, z, a.element, chg_code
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
            BondOrder::Aromatic => 4,
            BondOrder::Coordinating => 1,
        };
        let stereo = match b.stereo {
            BondStereo::None => 0,
            BondStereo::UpWedge => 1,
            BondStereo::UndefinedWavy => 4,
            BondStereo::DownHash => 6,
        };
        out.push_str(&format!("{:>3}{:>3}{:>3}{:>3}  0  0  0\n", i1, i2, btype, stereo));
    }

    // M  CHG lines for exact charges
    let charged: Vec<(usize, i8)> = page
        .atoms
        .iter()
        .enumerate()
        .filter(|(_, a)| a.charge != 0)
        .map(|(i, a)| (i + 1, a.charge))
        .collect();
    if !charged.is_empty() {
        for chunk in charged.chunks(8) {
            out.push_str(&format!("M  CHG{:>3}", chunk.len()));
            for (idx, chg) in chunk {
                out.push_str(&format!(" {:>3} {:>3}", idx, chg));
            }
            out.push('\n');
        }
    }
    out.push_str("M  END\n");
    out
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
    if counts.len() < 6 {
        return Err("Invalid MOL counts line.".into());
    }
    let n_atoms: usize = counts[0..3]
        .trim()
        .parse()
        .map_err(|_| "Cannot parse atom count in MOL counts line.")?;
    let n_bonds: usize = counts[3..6]
        .trim()
        .parse()
        .map_err(|_| "Cannot parse bond count in MOL counts line.")?;

    if lines.len() < 4 + n_atoms + n_bonds {
        return Err("MOL file truncated before end of atom/bond blocks.".into());
    }

    let mut raw_atoms = Vec::with_capacity(n_atoms);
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
        raw_atoms.push((x, y, z, el, chg));
    }

    // Determine natural bond scale from MOL bonds
    let mut lengths = Vec::new();
    let mut raw_bonds = Vec::with_capacity(n_bonds);
    for i in 0..n_bonds {
        let l = lines[4 + n_atoms + i];
        let (a1, a2, bt, st) = if l.len() >= 12 {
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
            let d = ((raw_atoms[a1 - 1].0 - raw_atoms[a2 - 1].0).powi(2)
                + (raw_atoms[a1 - 1].1 - raw_atoms[a2 - 1].1).powi(2))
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
    let mx = raw_atoms.iter().map(|a| a.0).sum::<f32>() / raw_atoms.len().max(1) as f32;
    let my = raw_atoms.iter().map(|a| a.1).sum::<f32>() / raw_atoms.len().max(1) as f32;

    let mut ids = Vec::with_capacity(n_atoms);
    for (x, y, z, el, chg) in raw_atoms {
        let id = page.add_atom(el, center_x + (x - mx) * scale, center_y - (y - my) * scale);
        if let Some(a) = page.find_atom_mut(id) {
            a.z = z * scale;
            a.charge = chg;
        }
        ids.push(id);
    }

    for (i1, i2, bt, st) in raw_bonds {
        let order = match bt {
            2 => BondOrder::Double,
            3 => BondOrder::Triple,
            4 => BondOrder::Aromatic,
            _ => BondOrder::Single,
        };
        if let Some(bid) = page.add_bond(ids[i1], ids[i2], order) {
            if let Some(bd) = page.find_bond_mut(bid) {
                bd.stereo = match st {
                    1 => BondStereo::UpWedge,
                    4 => BondStereo::UndefinedWavy,
                    6 => BondStereo::DownHash,
                    _ => BondStereo::None,
                };
            }
        }
    }

    // Parse M  CHG overrides
    for l in &lines[4 + n_atoms + n_bonds..] {
        if let Some(rest) = l.strip_prefix("M  CHG") {
            let nums: Vec<i32> = rest
                .split_whitespace()
                .filter_map(|t| t.parse::<i32>().ok())
                .collect();
            if nums.len() >= 3 {
                let cnt = nums[0] as usize;
                for k in 0..cnt {
                    if 1 + 2 * k + 1 < nums.len() {
                        let aidx = nums[1 + 2 * k] as usize;
                        let chg = nums[1 + 2 * k + 1] as i8;
                        if aidx >= 1 && aidx <= ids.len() {
                            if let Some(a) = page.find_atom_mut(ids[aidx - 1]) {
                                a.charge = chg.clamp(-8, 8);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(ids)
}

/// Export the current page as a clean scalable SVG string honoring StructureStyle (margin, font, thickness, color scheme).
pub fn export_svg(page: &Page, style: &StructureStyle) -> String {
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for a in &page.atoms {
        min_x = min_x.min(a.x);
        min_y = min_y.min(a.y);
        max_x = max_x.max(a.x);
        max_y = max_y.max(a.y);
    }
    if min_x > max_x {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 400.0;
        max_y = 300.0;
    }
    let pad = style.margin_px().max(12.0);
    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + 2.0 * pad).max(120.0);
    let vh = (max_y - min_y + 2.0 * pad).max(120.0);
    let sw = style.wireframe_width_px();
    let sep = style.double_bond_spacing_px() * 0.5;
    let bond_hex = match style.color_scheme {
        ColorScheme::Shapely => "#6c24a8",
        _ => "#141414",
    };

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{:.1} {:.1} {:.1} {:.1}\" width=\"{:.0}\" height=\"{:.0}\">\n<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#ffffff\"/>\n",
        vx, vy, vw, vh, vw, vh, vx, vy, vw, vh
    );

    for b in &page.bonds {
        let (Some(a1), Some(a2)) = (page.find_atom(b.a), page.find_atom(b.b)) else {
            continue;
        };
        let dx = a2.x - a1.x;
        let dy = a2.y - a1.y;
        let len = dx.hypot(dy).max(1.0);
        let nx = -dy / len * sep;
        let ny = dx / len * sep;
        match b.order {
            BondOrder::Single | BondOrder::Coordinating => {
                svg.push_str(&format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>\n",
                    a1.x, a1.y, a2.x, a2.y, bond_hex, sw
                ));
            }
            BondOrder::Double | BondOrder::Aromatic => {
                svg.push_str(&format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
                    a1.x + nx, a1.y + ny, a2.x + nx, a2.y + ny, bond_hex, sw
                ));
                svg.push_str(&format!(
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
                    a1.x - nx, a1.y - ny, a2.x - nx, a2.y - ny, bond_hex, sw
                ));
            }
            BondOrder::Triple => {
                for s in [-1.5f32, 0.0, 1.5] {
                    svg.push_str(&format!(
                        "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"{:.2}\"/>\n",
                        a1.x + nx * s, a1.y + ny * s, a2.x + nx * s, a2.y + ny * s, bond_hex, sw * 0.9
                    ));
                }
            }
        }
    }

    let font_fam = style.atom_font.svg_family();
    let fsize = style.font_size_px();
    for a in &page.atoms {
        let deg = page.neighbors(a.id).len();
        let is_c = a.element == "C" && a.custom_label.is_none();
        let show = if !is_c || a.charge != 0 || a.isotope.is_some() || deg == 0 {
            true
        } else {
            match style.carbon_label_mode {
                CarbonLabelMode::All => true,
                CarbonLabelMode::Terminal => deg == 1,
                CarbonLabelMode::Off => false,
            }
        };
        if !show {
            continue;
        }
        let raw_ih = implicit_hydrogens(page, a);
        let ih = match style.implicit_h_mode {
            ImplicitHMode::Off => 0,
            ImplicitHMode::Hetero => if is_c { 0 } else { raw_ih },
            ImplicitHMode::HeteroAndTerminal => if !is_c || deg <= 1 { raw_ih } else { 0 },
            ImplicitHMode::All => raw_ih,
        };
        let mut label = a.custom_label.clone().unwrap_or_else(|| a.element.clone());
        if a.custom_label.is_none() && ih > 0 {
            label.push('H');
            if ih > 1 {
                label.push_str(&ih.to_string());
            }
        }
        let col_hex = match style.color_scheme {
            ColorScheme::Monochrome => "#141414".to_string(),
            ColorScheme::Shapely => "#6c24a8".to_string(),
            ColorScheme::Cpk => {
                let c = lookup_element(&a.element)
                    .map(|e| e.canvas_color())
                    .unwrap_or(egui::Color32::from_rgb(20, 20, 20));
                format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
            }
        };
        svg.push_str(&format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#ffffff\"/>\n<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"{}\" font-size=\"{:.1}\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n",
            a.x, a.y, fsize * 0.72, a.x, a.y + fsize * 0.35, font_fam, fsize, col_hex, label
        ));
    }

    svg.push_str("</svg>\n");
    svg
}

/// Export all pages in a Document as a multi-record MDL SDfile (.sdf).
pub fn export_sdf(doc: &Document) -> String {
    let mut out = String::new();
    let empty_sel = HashSet::new();
    for page in &doc.pages {
        if page.atoms.is_empty() && doc.pages.len() > 1 {
            continue;
        }
        out.push_str(&export_mol_v2000(page));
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
        out.push_str(&export_mol_v2000(doc.page()));
        out.push_str("$$$$\n");
    }
    out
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
        let trimmed = chunk.trim_matches(|c| c == '\r' || c == '\n');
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
        import_mol_v2000(&mut page, trimmed, center_x, center_y, bond_len)?;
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
) -> Result<Vec<Page>, String> {
    let mut pages = Vec::new();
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
        import_smiles(&mut page, smi, center_x, center_y, bond_len)?;
        pages.push(page);
    }
    if pages.is_empty() {
        return Err("No valid SMILES lines found in file.".into());
    }
    Ok(pages)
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

/// Export the current page as a crisp raster PNG image honoring the active StructureStyle.
pub fn export_png(page: &Page, style: &StructureStyle, scale: f32) -> Result<Vec<u8>, String> {
    let scale = scale.clamp(1.0, 4.0);
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for a in &page.atoms {
        min_x = min_x.min(a.x);
        min_y = min_y.min(a.y);
        max_x = max_x.max(a.x);
        max_y = max_y.max(a.y);
    }
    if min_x > max_x {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 400.0;
        max_y = 260.0;
    }
    let pad = style.margin_px().max(24.0);
    let vx = min_x - pad;
    let vy = min_y - pad;
    let w = (((max_x - min_x + 2.0 * pad).max(160.0)) * scale).ceil() as u32;
    let h = (((max_y - min_y + 2.0 * pad).max(120.0)) * scale).ceil() as u32;

    let mut img = image::RgbaImage::from_pixel(w, h, image::Rgba([255, 255, 255, 255]));
    let to_px = |x: f32, y: f32| -> (f32, f32) { ((x - vx) * scale, (y - vy) * scale) };

    let sw = (style.wireframe_width_px() * scale).max(1.2);
    let sep = style.double_bond_spacing_px() * 0.5 * scale;
    let bond_col = match style.color_scheme {
        ColorScheme::Shapely => [108, 36, 168, 255],
        _ => [20, 20, 20, 255],
    };

    for b in &page.bonds {
        let (Some(a1), Some(a2)) = (page.find_atom(b.a), page.find_atom(b.b)) else {
            continue;
        };
        let (x1, y1) = to_px(a1.x, a1.y);
        let (x2, y2) = to_px(a2.x, a2.y);
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = dx.hypot(dy).max(1.0);
        let nx = -dy / len;
        let ny = dx / len;

        match b.stereo {
            BondStereo::UpWedge => {
                let hw = style.wedge_end_half_width_px() * scale;
                raster_filled_triangle(
                    &mut img,
                    (x1, y1),
                    (x2 + nx * hw, y2 + ny * hw),
                    (x2 - nx * hw, y2 - ny * hw),
                    bond_col,
                );
                continue;
            }
            BondStereo::DownHash => {
                let hw = style.wedge_end_half_width_px() * scale;
                let steps = ((len / (style.hash_spacing_px() * scale).max(3.0)).round() as i32).clamp(4, 14);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let mx = x1 + dx * t;
                    let my = y1 + dy * t;
                    let w_here = hw * t;
                    raster_thick_line(
                        &mut img,
                        mx - nx * w_here,
                        my - ny * w_here,
                        mx + nx * w_here,
                        my + ny * w_here,
                        sw * 0.85,
                        bond_col,
                    );
                }
                continue;
            }
            _ => {}
        }

        match b.order {
            BondOrder::Single | BondOrder::Coordinating => {
                raster_thick_line(&mut img, x1, y1, x2, y2, sw, bond_col);
            }
            BondOrder::Double | BondOrder::Aromatic => {
                raster_thick_line(&mut img, x1 + nx * sep, y1 + ny * sep, x2 + nx * sep, y2 + ny * sep, sw, bond_col);
                raster_thick_line(&mut img, x1 - nx * sep, y1 - ny * sep, x2 - nx * sep, y2 - ny * sep, sw, bond_col);
            }
            BondOrder::Triple => {
                for s in [-1.45_f32, 0.0, 1.45] {
                    raster_thick_line(
                        &mut img,
                        x1 + nx * sep * s,
                        y1 + ny * sep * s,
                        x2 + nx * sep * s,
                        y2 + ny * sep * s,
                        sw * 0.9,
                        bond_col,
                    );
                }
            }
        }
    }

    let font_px = (style.font_size_px() * scale).clamp(11.0, 44.0);
    for a in &page.atoms {
        let deg = page.neighbors(a.id).len();
        let is_c = a.element == "C" && a.custom_label.is_none();
        let show = if !is_c || a.charge != 0 || a.isotope.is_some() || deg == 0 {
            true
        } else {
            match style.carbon_label_mode {
                CarbonLabelMode::All => true,
                CarbonLabelMode::Terminal => deg == 1,
                CarbonLabelMode::Off => false,
            }
        };
        if !show {
            continue;
        }
        let raw_ih = implicit_hydrogens(page, a);
        let ih = match style.implicit_h_mode {
            ImplicitHMode::Off => 0,
            ImplicitHMode::Hetero => if is_c { 0 } else { raw_ih },
            ImplicitHMode::HeteroAndTerminal => if !is_c || deg <= 1 { raw_ih } else { 0 },
            ImplicitHMode::All => raw_ih,
        };
        let mut label = a.custom_label.clone().unwrap_or_else(|| a.element.clone());
        if a.custom_label.is_none() && ih > 0 {
            label.push('H');
            if ih > 1 {
                label.push_str(&ih.to_string());
            }
        }
        if a.charge > 0 {
            if a.charge > 1 {
                label.push_str(&a.charge.to_string());
            }
            label.push('+');
        } else if a.charge < 0 {
            if a.charge < -1 {
                label.push_str(&(-a.charge).to_string());
            }
            label.push('-');
        }
        let col = match style.color_scheme {
            ColorScheme::Monochrome => [20, 20, 20, 255],
            ColorScheme::Shapely => [108, 36, 168, 255],
            ColorScheme::Cpk => {
                let c = lookup_element(&a.element)
                    .map(|e| e.canvas_color())
                    .unwrap_or(egui::Color32::from_rgb(20, 20, 20));
                [c.r(), c.g(), c.b(), 255]
            }
        };
        let (ax, ay) = to_px(a.x, a.y);
        let bg_r = (font_px * 0.65).max(8.0);
        raster_filled_circle(&mut img, ax, ay, bg_r, [255, 255, 255, 255]);
        raster_vector_text(&mut img, &label, ax, ay, font_px, col);
    }

    let mut buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    image::ImageEncoder::write_image(
        encoder,
        img.as_raw(),
        img.width(),
        img.height(),
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| format!("PNG encoding failed: {}", e))?;
    Ok(buf)
}

fn blend_pixel(img: &mut image::RgbaImage, x: i32, y: i32, col: [u8; 4], alpha: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let px = img.get_pixel_mut(x as u32, y as u32);
    for c in 0..3 {
        px[c] = ((col[c] as f32) * a + (px[c] as f32) * (1.0 - a)).round() as u8;
    }
    px[3] = 255;
}

fn raster_filled_circle(img: &mut image::RgbaImage, cx: f32, cy: f32, r: f32, col: [u8; 4]) {
    let x0 = (cx - r - 1.0).floor() as i32;
    let x1 = (cx + r + 1.0).ceil() as i32;
    let y0 = (cy - r - 1.0).floor() as i32;
    let y1 = (cy + r + 1.0).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if d <= r + 0.5 {
                let alpha = (r + 0.5 - d).clamp(0.0, 1.0);
                blend_pixel(img, x, y, col, alpha);
            }
        }
    }
}

fn raster_thick_line(
    img: &mut image::RgbaImage,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    width: f32,
    col: [u8; 4],
) {
    let hw = (width * 0.5).max(0.6);
    let min_x = (x1.min(x2) - hw - 1.5).floor() as i32;
    let max_x = (x1.max(x2) + hw + 1.5).ceil() as i32;
    let min_y = (y1.min(y2) - hw - 1.5).floor() as i32;
    let max_y = (y1.max(y2) + hw + 1.5).ceil() as i32;
    let vx = x2 - x1;
    let vy = y2 - y1;
    let len2 = (vx * vx + vy * vy).max(1e-6);
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let t = (((x as f32 - x1) * vx + (y as f32 - y1) * vy) / len2).clamp(0.0, 1.0);
            let px = x1 + t * vx;
            let py = y1 + t * vy;
            let d = ((x as f32 - px).powi(2) + (y as f32 - py).powi(2)).sqrt();
            if d <= hw + 0.7 {
                let alpha = (hw + 0.7 - d).clamp(0.0, 1.0);
                blend_pixel(img, x, y, col, alpha);
            }
        }
    }
}

fn raster_filled_triangle(
    img: &mut image::RgbaImage,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    col: [u8; 4],
) {
    let min_x = p0.0.min(p1.0).min(p2.0).floor() as i32 - 1;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil() as i32 + 1;
    let min_y = p0.1.min(p1.1).min(p2.1).floor() as i32 - 1;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil() as i32 + 1;
    let edge = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| -> f32 {
        (p.0 - a.0) * (b.1 - a.1) - (p.1 - a.1) * (b.0 - a.0)
    };
    let area = edge(p0, p1, p2);
    if area.abs() < 1e-4 {
        return;
    }
    let sign = area.signum();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            if edge(p0, p1, p) * sign >= 0.0
                && edge(p1, p2, p) * sign >= 0.0
                && edge(p2, p0, p) * sign >= 0.0
            {
                blend_pixel(img, x, y, col, 1.0);
            }
        }
    }
}

type GlyphSegment = ((f32, f32), (f32, f32));

/// Minimal stroke-vector glyph map (normalized 0..1 x 0..1 box) for crisp PNG atom labels.
fn glyph_strokes(ch: char) -> &'static [GlyphSegment] {
    match ch {
        'A' => &[((0.05, 1.0), (0.5, 0.0)), ((0.5, 0.0), (0.95, 1.0)), ((0.22, 0.65), (0.78, 0.65))],
        'B' => &[((0.1, 0.0), (0.1, 1.0)), ((0.1, 0.0), (0.72, 0.0)), ((0.72, 0.0), (0.85, 0.25)), ((0.85, 0.25), (0.72, 0.48)), ((0.1, 0.48), (0.72, 0.48)), ((0.72, 0.48), (0.9, 0.72)), ((0.9, 0.72), (0.75, 1.0)), ((0.75, 1.0), (0.1, 1.0))],
        'C' => &[((0.88, 0.18), (0.65, 0.0)), ((0.65, 0.0), (0.3, 0.0)), ((0.3, 0.0), (0.1, 0.25)), ((0.1, 0.25), (0.1, 0.75)), ((0.1, 0.75), (0.3, 1.0)), ((0.3, 1.0), (0.65, 1.0)), ((0.65, 1.0), (0.88, 0.82))],
        'D' => &[((0.12, 0.0), (0.12, 1.0)), ((0.12, 0.0), (0.62, 0.0)), ((0.62, 0.0), (0.88, 0.25)), ((0.88, 0.25), (0.88, 0.75)), ((0.88, 0.75), (0.62, 1.0)), ((0.62, 1.0), (0.12, 1.0))],
        'E' => &[((0.15, 0.0), (0.15, 1.0)), ((0.15, 0.0), (0.85, 0.0)), ((0.15, 0.5), (0.75, 0.5)), ((0.15, 1.0), (0.85, 1.0))],
        'F' => &[((0.15, 0.0), (0.15, 1.0)), ((0.15, 0.0), (0.85, 0.0)), ((0.15, 0.5), (0.72, 0.5))],
        'G' => &[((0.88, 0.18), (0.65, 0.0)), ((0.65, 0.0), (0.3, 0.0)), ((0.3, 0.0), (0.1, 0.25)), ((0.1, 0.25), (0.1, 0.75)), ((0.1, 0.75), (0.3, 1.0)), ((0.3, 1.0), (0.75, 1.0)), ((0.75, 1.0), (0.88, 0.78)), ((0.88, 0.78), (0.88, 0.52)), ((0.55, 0.52), (0.88, 0.52))],
        'H' => &[((0.14, 0.0), (0.14, 1.0)), ((0.86, 0.0), (0.86, 1.0)), ((0.14, 0.5), (0.86, 0.5))],
        'I' => &[((0.25, 0.0), (0.75, 0.0)), ((0.5, 0.0), (0.5, 1.0)), ((0.25, 1.0), (0.75, 1.0))],
        'K' => &[((0.15, 0.0), (0.15, 1.0)), ((0.85, 0.0), (0.15, 0.55)), ((0.32, 0.44), (0.88, 1.0))],
        'L' => &[((0.18, 0.0), (0.18, 1.0)), ((0.18, 1.0), (0.85, 1.0))],
        'M' => &[((0.08, 1.0), (0.08, 0.0)), ((0.08, 0.0), (0.5, 0.6)), ((0.5, 0.6), (0.92, 0.0)), ((0.92, 0.0), (0.92, 1.0))],
        'N' => &[((0.14, 1.0), (0.14, 0.0)), ((0.14, 0.0), (0.86, 1.0)), ((0.86, 1.0), (0.86, 0.0))],
        'O' => &[((0.32, 0.0), (0.68, 0.0)), ((0.68, 0.0), (0.9, 0.25)), ((0.9, 0.25), (0.9, 0.75)), ((0.9, 0.75), (0.68, 1.0)), ((0.68, 1.0), (0.32, 1.0)), ((0.32, 1.0), (0.1, 0.75)), ((0.1, 0.75), (0.1, 0.25)), ((0.1, 0.25), (0.32, 0.0))],
        'P' => &[((0.15, 1.0), (0.15, 0.0)), ((0.15, 0.0), (0.72, 0.0)), ((0.72, 0.0), (0.88, 0.2)), ((0.88, 0.2), (0.88, 0.38)), ((0.88, 0.38), (0.72, 0.54)), ((0.72, 0.54), (0.15, 0.54))],
        'R' => &[((0.15, 1.0), (0.15, 0.0)), ((0.15, 0.0), (0.72, 0.0)), ((0.72, 0.0), (0.86, 0.22)), ((0.86, 0.22), (0.72, 0.5)), ((0.72, 0.5), (0.15, 0.5)), ((0.52, 0.5), (0.88, 1.0))],
        'S' => &[((0.85, 0.16), (0.65, 0.0)), ((0.65, 0.0), (0.3, 0.0)), ((0.3, 0.0), (0.12, 0.2)), ((0.12, 0.2), (0.28, 0.45)), ((0.28, 0.45), (0.72, 0.55)), ((0.72, 0.55), (0.88, 0.78)), ((0.88, 0.78), (0.68, 1.0)), ((0.68, 1.0), (0.3, 1.0)), ((0.3, 1.0), (0.12, 0.84))],
        'T' => &[((0.08, 0.0), (0.92, 0.0)), ((0.5, 0.0), (0.5, 1.0))],
        'U' => &[((0.14, 0.0), (0.14, 0.76)), ((0.14, 0.76), (0.35, 1.0)), ((0.35, 1.0), (0.65, 1.0)), ((0.65, 1.0), (0.86, 0.76)), ((0.86, 0.76), (0.86, 0.0))],
        'V' => &[((0.1, 0.0), (0.5, 1.0)), ((0.5, 1.0), (0.9, 0.0))],
        'W' => &[((0.05, 0.0), (0.25, 1.0)), ((0.25, 1.0), (0.5, 0.35)), ((0.5, 0.35), (0.75, 1.0)), ((0.75, 1.0), (0.95, 0.0))],
        'X' => &[((0.12, 0.0), (0.88, 1.0)), ((0.88, 0.0), (0.12, 1.0))],
        'Y' => &[((0.1, 0.0), (0.5, 0.5)), ((0.9, 0.0), (0.5, 0.5)), ((0.5, 0.5), (0.5, 1.0))],
        'Z' => &[((0.12, 0.0), (0.88, 0.0)), ((0.88, 0.0), (0.12, 1.0)), ((0.12, 1.0), (0.88, 1.0))],
        'l' | 'i' => &[((0.5, 0.12), (0.5, 1.0))],
        'r' => &[((0.25, 0.35), (0.25, 1.0)), ((0.25, 0.52), (0.48, 0.35)), ((0.48, 0.35), (0.78, 0.35))],
        'a' => &[((0.25, 0.42), (0.72, 0.42)), ((0.72, 0.42), (0.78, 1.0)), ((0.75, 0.65), (0.25, 0.68)), ((0.25, 0.68), (0.2, 0.85)), ((0.2, 0.85), (0.35, 1.0)), ((0.35, 1.0), (0.75, 1.0))],
        'e' => &[((0.18, 0.68), (0.82, 0.68)), ((0.82, 0.68), (0.78, 0.44)), ((0.78, 0.44), (0.48, 0.36)), ((0.48, 0.36), (0.18, 0.54)), ((0.18, 0.54), (0.18, 0.84)), ((0.18, 0.84), (0.48, 1.0)), ((0.48, 1.0), (0.8, 0.92))],
        'g' => &[((0.78, 0.38), (0.28, 0.38)), ((0.28, 0.38), (0.18, 0.6)), ((0.18, 0.6), (0.28, 0.82)), ((0.28, 0.82), (0.78, 0.82)), ((0.78, 0.38), (0.78, 1.0)), ((0.78, 1.0), (0.35, 1.08))],
        'n' => &[((0.2, 0.38), (0.2, 1.0)), ((0.2, 0.52), (0.45, 0.38)), ((0.45, 0.38), (0.78, 0.48)), ((0.78, 0.48), (0.78, 1.0))],
        'u' => &[((0.2, 0.38), (0.2, 0.85)), ((0.2, 0.85), (0.45, 1.0)), ((0.45, 1.0), (0.78, 0.85)), ((0.78, 0.38), (0.78, 1.0))],
        '0' => &[((0.3, 0.0), (0.7, 0.0)), ((0.7, 0.0), (0.86, 0.25)), ((0.86, 0.25), (0.86, 0.75)), ((0.86, 0.75), (0.7, 1.0)), ((0.7, 1.0), (0.3, 1.0)), ((0.3, 1.0), (0.14, 0.75)), ((0.14, 0.75), (0.14, 0.25)), ((0.14, 0.25), (0.3, 0.0))],
        '1' => &[((0.28, 0.2), (0.52, 0.0)), ((0.52, 0.0), (0.52, 1.0)), ((0.25, 1.0), (0.78, 1.0))],
        '2' => &[((0.16, 0.22), (0.38, 0.0)), ((0.38, 0.0), (0.72, 0.0)), ((0.72, 0.0), (0.86, 0.24)), ((0.86, 0.24), (0.16, 1.0)), ((0.16, 1.0), (0.88, 1.0))],
        '3' => &[((0.18, 0.14), (0.45, 0.0)), ((0.45, 0.0), (0.78, 0.14)), ((0.78, 0.14), (0.78, 0.36)), ((0.78, 0.36), (0.45, 0.48)), ((0.45, 0.48), (0.82, 0.62)), ((0.82, 0.62), (0.82, 0.86)), ((0.82, 0.86), (0.48, 1.0)), ((0.48, 1.0), (0.16, 0.86))],
        '4' => &[((0.7, 1.0), (0.7, 0.0)), ((0.7, 0.0), (0.14, 0.66)), ((0.14, 0.66), (0.88, 0.66))],
        '5' => &[((0.84, 0.0), (0.2, 0.0)), ((0.2, 0.0), (0.18, 0.44)), ((0.18, 0.44), (0.68, 0.44)), ((0.68, 0.44), (0.86, 0.65)), ((0.86, 0.65), (0.72, 1.0)), ((0.72, 1.0), (0.2, 1.0))],
        '6' => &[((0.78, 0.08), (0.38, 0.0)), ((0.38, 0.0), (0.16, 0.3)), ((0.16, 0.3), (0.16, 0.8)), ((0.16, 0.8), (0.42, 1.0)), ((0.42, 1.0), (0.78, 0.85)), ((0.78, 0.85), (0.78, 0.56)), ((0.78, 0.56), (0.42, 0.46)), ((0.42, 0.46), (0.16, 0.6))],
        '7' => &[((0.14, 0.0), (0.86, 0.0)), ((0.86, 0.0), (0.36, 1.0))],
        '8' => &[((0.32, 0.0), (0.68, 0.0)), ((0.68, 0.0), (0.84, 0.22)), ((0.84, 0.22), (0.68, 0.48)), ((0.68, 0.48), (0.32, 0.48)), ((0.32, 0.48), (0.16, 0.22)), ((0.16, 0.22), (0.32, 0.0)), ((0.32, 0.48), (0.14, 0.76)), ((0.14, 0.76), (0.32, 1.0)), ((0.32, 1.0), (0.68, 1.0)), ((0.68, 1.0), (0.86, 0.76)), ((0.86, 0.76), (0.68, 0.48))],
        '9' => &[((0.22, 0.92), (0.62, 1.0)), ((0.62, 1.0), (0.84, 0.7)), ((0.84, 0.7), (0.84, 0.2)), ((0.84, 0.2), (0.58, 0.0)), ((0.58, 0.0), (0.22, 0.16)), ((0.22, 0.16), (0.22, 0.44)), ((0.22, 0.44), (0.58, 0.54)), ((0.58, 0.54), (0.84, 0.4))],
        '+' => &[((0.15, 0.5), (0.85, 0.5)), ((0.5, 0.15), (0.5, 0.85))],
        '-' => &[((0.15, 0.5), (0.85, 0.5))],
        _ => &[],
    }
}

fn raster_vector_text(
    img: &mut image::RgbaImage,
    text: &str,
    cx: f32,
    cy: f32,
    height: f32,
    col: [u8; 4],
) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }
    let cw = height * 0.62;
    let gap = height * 0.14;
    let total_w = chars.len() as f32 * cw + (chars.len().saturating_sub(1)) as f32 * gap;
    let mut x = cx - total_w * 0.5;
    let y_top = cy - height * 0.5;
    let stroke_w = (height * 0.13).clamp(1.3, 3.6);
    for ch in chars {
        let is_sub = ch.is_ascii_digit();
        let (gh, gw, oy) = if is_sub {
            (height * 0.68, cw * 0.78, y_top + height * 0.36)
        } else {
            (height, cw, y_top)
        };
        for &((x1, y1), (x2, y2)) in glyph_strokes(ch) {
            raster_thick_line(
                img,
                x + x1 * gw,
                oy + y1 * gh,
                x + x2 * gw,
                oy + y2 * gh,
                stroke_w,
                col,
            );
        }
        x += gw + gap;
    }
}
