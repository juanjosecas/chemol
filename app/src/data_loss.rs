//! What a document would lose if it were written to a chemistry interchange format.

use crate::model::{BondOrder, Document, Page, RadicalKind};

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
