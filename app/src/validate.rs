//! Checks on a drawn structure.

use std::collections::HashMap;

use crate::chemistry::is_overvalent;
use crate::elements::lookup_element;
use crate::graph::Graph;
use crate::layout::crossing;
use crate::model::{BondOrder, BondStereo, Page};
use crate::stereo::{perceive, points};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Chemically wrong, or read differently from what it shows.
    Error,
    /// Possibly intended, worth a look.
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub message: String,
    pub atoms: Vec<u64>,
    pub bonds: Vec<u64>,
}

/// Atoms nearer than this share of the median bond length count as overlapping.
const OVERLAP: f64 = 0.3;

/// Problems found on a page, errors first.
pub fn check(page: &Page) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut add = |severity, message: String, atoms: Vec<u64>, bonds: Vec<u64>| {
        out.push(Issue { severity, message, atoms, bonds });
    };
    let name = |i: usize| page.atoms[i].custom_label.clone().unwrap_or_else(|| page.atoms[i].element.clone());

    for a in page.atoms.iter().filter(|a| a.custom_label.is_none()) {
        let el = &a.element;
        if lookup_element(el).is_none() {
            add(Severity::Error, format!("{el} is not an element"), vec![a.id], vec![]);
        } else if is_overvalent(page, a) {
            let bonds = page.neighbors(a.id).len();
            let hint = if a.charge == 0 && matches!(el.as_str(), "N" | "O") && bonds > 2 {
                ": it may need a positive charge"
            } else {
                ""
            };
            add(Severity::Error, format!("{el} has more bonds than its valence allows{hint}"), vec![a.id], vec![]);
        }
        if let Some(limits) = usual_charges(el).filter(|r| !r.contains(&a.charge)) {
            let range = format!("{:+} to {:+}", limits.start(), limits.end());
            add(Severity::Warning, format!("Charge {:+} on {el} is unusual ({range})", a.charge), vec![a.id], vec![]);
        }
    }

    let graph = Graph::new(page);
    let (stereo, open) = perceive(page, &graph, &graph.rings());
    for a in open.centers {
        // A wavy bond states that the configuration is unknown or mixed
        if graph.adj[a].iter().any(|e| page.bonds[e.bond].stereo == BondStereo::UndefinedWavy) {
            continue;
        }
        add(Severity::Warning, format!("Stereocentre {} has no configuration", name(a)), vec![page.atoms[a].id], vec![]);
    }
    for (i, b) in page.bonds.iter().enumerate() {
        let ends = vec![b.a, b.b];
        let (Some(first), Some(_)) = (page.find_atom(b.a), page.find_atom(b.b)) else { continue };
        if open.doubles.contains(&i) && b.stereo != BondStereo::UndefinedWavy {
            add(Severity::Warning, "Double bond drawn without a clear E or Z form".into(), ends, vec![b.id]);
        } else if b.order == BondOrder::Single && matches!(b.stereo, BondStereo::UpWedge | BondStereo::DownHash) {
            let centre = graph.nodes.iter().position(|n| n.id == first.id);
            if centre.is_some_and(|c| !stereo.centers.contains_key(&c)) {
                let text = "Wedge or hash bond that defines no configuration at its narrow end";
                add(Severity::Warning, text.into(), ends, vec![b.id]);
            }
        }
    }

    let at = points(page);
    let place: HashMap<u64, usize> = page.atoms.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let lines: Vec<(usize, usize, u64)> =
        page.bonds.iter().filter_map(|b| Some((*place.get(&b.a)?, *place.get(&b.b)?, b.id))).collect();
    let distance = |i: usize, j: usize| (at[i][0] - at[j][0]).hypot(at[i][1] - at[j][1]);
    let mut lengths: Vec<f64> = lines.iter().map(|l| distance(l.0, l.1)).collect();
    lengths.sort_by(f64::total_cmp);
    let usual = lengths.get(lengths.len() / 2).copied().unwrap_or(f64::from(crate::model::DEFAULT_BOND_LENGTH));
    for i in 0..at.len() {
        for j in i + 1..at.len() {
            if distance(i, j) < OVERLAP * usual {
                let ids = vec![page.atoms[i].id, page.atoms[j].id];
                add(Severity::Error, format!("{} and {} overlap", name(i), name(j)), ids, vec![]);
            }
        }
    }
    for (k, &(a, b, first)) in lines.iter().enumerate() {
        for &(c, d, second) in &lines[k + 1..] {
            if a != c && a != d && b != c && b != d && crossing(at[a], at[b], at[c], at[d]) {
                let ids = [a, b, c, d].map(|i| page.atoms[i].id).to_vec();
                add(Severity::Warning, "Two bonds cross".into(), ids, vec![first, second]);
            }
        }
    }
    out.sort_by_key(|i| i.severity);
    out
}

/// Formal charges that are common for an element in organic structures.
fn usual_charges(element: &str) -> Option<std::ops::RangeInclusive<i8>> {
    Some(match element {
        "H" | "B" | "C" => -1..=1,
        "N" => -1..=1,
        "O" | "S" | "Se" => -2..=1,
        "P" => -1..=1,
        "F" | "Cl" | "Br" | "I" => -1..=1,
        _ => return None,
    })
}
