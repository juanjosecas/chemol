//! What a document would lose if it were written to a chemistry interchange format.

use crate::chemistry::find_small_rings;
use crate::model::{BondOrder, BondStereo, Document, Page, RadicalKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterchangeFormat {
    Mol,
    Sdf,
    Smiles,
    Xyz,
}

/// Human-readable list of the content that `format` cannot store. Empty means nothing is lost.
pub fn lost_content(doc: &Document, format: InterchangeFormat) -> Vec<&'static str> {
    use InterchangeFormat::*;
    let all_pages = matches!(format, Sdf | Smiles);
    let pages: Vec<&Page> = if all_pages { doc.pages.iter().collect() } else { vec![doc.page()] };
    let any_atom = |f: &dyn Fn(&crate::model::Atom) -> bool| pages.iter().any(|p| p.atoms.iter().any(f));
    let any_bond = |f: &dyn Fn(&crate::model::Bond) -> bool| pages.iter().any(|p| p.bonds.iter().any(f));

    let mut lost = Vec::new();
    if !all_pages && doc.pages.len() > 1 {
        lost.push("All pages except the current one");
    }
    if pages.iter().any(|p| !p.arrows.is_empty() || !p.pluses.is_empty()) {
        lost.push("Reaction arrows and plus signs");
    }
    if pages.iter().any(|p| !p.brackets.is_empty()) {
        lost.push("Polymer brackets");
    }
    if pages.iter().any(|p| !p.draw_objects.is_empty()) {
        lost.push("Shapes and text annotations");
    }
    if any_atom(&|a| a.custom_label.is_some()) {
        lost.push("Custom atom labels");
    }
    if any_atom(&|a| a.color_override.is_some()) || any_bond(&|b| b.color_override.is_some()) {
        lost.push("Custom colours");
    }
    if any_atom(&|a| a.atom_number.is_some() || (format != Smiles && a.map_number.is_some())) {
        lost.push("Atom numbering");
    }
    if any_bond(&|b| b.order == BondOrder::Coordinating) {
        lost.push("Coordinating bonds (saved as single bonds)");
    }

    match format {
        Mol | Sdf => {
            if any_atom(&|a| matches!(a.radical, RadicalKind::RadicalCation | RadicalKind::RadicalAnion)) {
                lost.push("Radical ion type (saved as a plain radical)");
            }
        }
        Smiles => {
            if any_atom(&|_| true) {
                lost.push("The 2D layout (it is redrawn when the file is opened)");
            }
            if pages.iter().any(|p| has_stereochemistry(p)) {
                lost.push("Stereochemistry (R/S and E/Z)");
            }
            if any_atom(&|a| a.radical != RadicalKind::None) {
                lost.push("Radical type");
            }
        }
        Xyz => {
            if any_bond(&|_| true) {
                lost.push("Bonds and stereochemistry (bonds are guessed when the file is opened)");
            }
            if any_atom(&|a| a.charge != 0 || a.isotope.is_some() || a.radical != RadicalKind::None) {
                lost.push("Charges, isotopes and radicals");
            }
        }
    }
    lost
}

/// Whether a page has wedge, hash or wavy bonds, or a double bond that could be E or Z.
pub fn has_stereochemistry(page: &Page) -> bool {
    if page.bonds.iter().any(|b| b.stereo != BondStereo::None) {
        return true;
    }
    let rings = find_small_rings(page);
    page.bonds.iter().any(|b| {
        b.order == BondOrder::Double
            && !rings.iter().any(|r| r.contains(&b.a) && r.contains(&b.b))
            && has_distinct_sides(page, b.a, b.b)
            && has_distinct_sides(page, b.b, b.a)
    })
}

/// False when an sp2 atom has no substituent, or two identical terminal ones, away from `partner`.
fn has_distinct_sides(page: &Page, atom_id: u64, partner: u64) -> bool {
    let nbs = page.neighbors(atom_id);
    if nbs.iter().any(|(id, b)| *id != partner && b.order != BondOrder::Single) {
        return false; // allenes, sulfones and similar centres
    }
    let subs: Vec<u64> = nbs.iter().map(|(id, _)| *id).filter(|id| *id != partner).collect();
    let is_leaf = |id: u64| page.neighbors(id).len() == 1;
    match subs.as_slice() {
        [_] => true,
        [x, y] => {
            let same_element = page.find_atom(*x).map(|a| &a.element) == page.find_atom(*y).map(|a| &a.element);
            !(same_element && is_leaf(*x) && is_leaf(*y))
        }
        _ => false,
    }
}

/// Whether a SMILES string carries stereochemistry, which the importer does not read yet.
pub fn smiles_has_stereo(smiles: &str) -> bool {
    smiles
        .split_whitespace()
        .next()
        .is_some_and(|s| s.contains(['@', '/', '\\']))
}
