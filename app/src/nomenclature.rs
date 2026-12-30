//! Local systematic IUPAC nomenclature generation.
//!
//! Encapsulates structure validation, SMILES conversion, and invocation of the
//! offline `chematic-chem` / `chematic-iupac` engine without exposing external
//! crate types to the UI.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;

use chematic_chem::iupac_name_stereo;
use chematic_iupac::IupacError;

use crate::chemistry::{connected_fragments, is_overvalent};
use crate::elements::lookup_element;
use crate::formats::export_smiles;
use crate::model::{BondStereo, Page, RadicalKind};

/// Result of generating an IUPAC name for a drawn molecule or selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IupacResult {
    /// Generated IUPAC (or retained) name.
    pub name: String,
    /// Canonical isomeric SMILES used as input to the nomenclature engine.
    pub smiles: String,
    /// Human-readable description of what was named (`"Selected molecule"` or `"Active molecule"`).
    pub scope_label: &'static str,
    /// Disclaimer clarifying that the name is not guaranteed to be a Preferred IUPAC Name (PIN).
    pub note: &'static str,
}

/// Errors that can occur when validating a structure or generating its IUPAC name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NomenclatureError {
    EmptyDocument,
    EmptyMolecule,
    IncompleteSelection(String),
    MultipleMolecules(usize),
    ReactionOrPolymerPresent(String),
    GenericOrCustomAtoms(Vec<String>),
    RadicalsNotSupported,
    IsotopesNotSupported,
    InvalidValence(String),
    UnsupportedStereochemistry(String),
    SmilesSerialization(String),
    SmilesParse(String),
    UnsupportedStructure(String),
}

impl fmt::Display for NomenclatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "The active page is empty. Draw or open a molecule first."),
            Self::EmptyMolecule => write!(f, "No atoms are present in the target molecule."),
            Self::IncompleteSelection(detail) => write!(
                f,
                "Incomplete selection: {detail}. Select an entire connected molecule or clear the selection."
            ),
            Self::MultipleMolecules(count) => write!(
                f,
                "Found {count} disconnected molecules/fragments (such as mixtures or salts). Select a single complete molecule to generate its IUPAC name."
            ),
            Self::ReactionOrPolymerPresent(kind) => write!(
                f,
                "Cannot name a whole {kind}. Select a single complete molecule first."
            ),
            Self::GenericOrCustomAtoms(labels) => write!(
                f,
                "Unsupported generic, R-group, or non-element atom labels: {}.",
                labels.join(", ")
            ),
            Self::RadicalsNotSupported => write!(
                f,
                "Radicals are not supported by the IUPAC nomenclature engine."
            ),
            Self::IsotopesNotSupported => write!(
                f,
                "Isotopically labeled atoms are not supported by the IUPAC nomenclature engine."
            ),
            Self::InvalidValence(detail) => write!(f, "Invalid valence: {detail}"),
            Self::UnsupportedStereochemistry(detail) => {
                write!(f, "Unsupported stereochemistry: {detail}")
            }
            Self::SmilesSerialization(detail) => write!(f, "Could not serialize structure to SMILES: {detail}"),
            Self::SmilesParse(detail) => write!(f, "Could not parse SMILES: {detail}"),
            Self::UnsupportedStructure(detail) => write!(f, "{detail}"),
        }
    }
}

impl std::error::Error for NomenclatureError {}

/// Generate an IUPAC name from a SMILES string using the local `chematic` engine.
pub fn generate_iupac_name(smiles: &str) -> Result<String, NomenclatureError> {
    let trimmed = smiles.trim();
    if trimmed.is_empty() {
        return Err(NomenclatureError::EmptyMolecule);
    }
    let mol = chematic_smiles::parse(trimmed)
        .map_err(|e| NomenclatureError::SmilesParse(e.to_string()))?;
    if mol.atom_count() == 0 {
        return Err(NomenclatureError::EmptyMolecule);
    }
    // Reject disconnected inputs (salts, mixtures, multi-component SMILES) explicitly.
    let n = mol.atom_count();
    if n > 1 {
        let mut visited = HashMap::with_capacity(n);
        let mut q = VecDeque::new();
        if let Some((first, _)) = mol.atoms().next() {
            visited.insert(first, true);
            q.push_back(first);
        }
        while let Some(u) = q.pop_front() {
            for (v, _) in mol.neighbors(u) {
                if visited.insert(v, true).is_none() {
                    q.push_back(v);
                }
            }
        }
        if visited.len() < n {
            return Err(NomenclatureError::MultipleMolecules(2));
        }
    }
    // Reject isotopes rather than silently dropping them.
    for (_, atom) in mol.atoms() {
        if atom.isotope.is_some_and(|m| m > 0) {
            return Err(NomenclatureError::IsotopesNotSupported);
        }
    }
    iupac_name_stereo(&mol).or_else(|e| match e {
        IupacError::Empty => Err(NomenclatureError::EmptyMolecule),
        IupacError::NotSupported => {
            rustchem_io::smiles::parse(trimmed)
                .ok()
                .and_then(|rc_mol| rustchem_iupac::iupac_name(&rc_mol).ok())
                .ok_or_else(|| {
                    NomenclatureError::UnsupportedStructure(
                        "This structure is outside the supported coverage of the local IUPAC engine (for example: polycyclic/fused heterocycles, multiple principal functional groups, radicals, or unresolved stereocentres)."
                            .to_string(),
                    )
                })
        }
    })
}

/// Validate the active molecule (or explicit selection) on `page` and generate its IUPAC name.
/// Does not mutate `page`.
pub fn generate_iupac_name_for_page(
    page: &Page,
    selected_atoms: &HashSet<u64>,
) -> Result<IupacResult, NomenclatureError> {
    if page.atoms.is_empty() {
        return Err(NomenclatureError::EmptyDocument);
    }

    let using_selection = !selected_atoms.is_empty();
    let target_ids: HashSet<u64> = if using_selection {
        selected_atoms
            .iter()
            .copied()
            .filter(|id| page.find_atom(*id).is_some())
            .collect()
    } else {
        page.atoms.iter().map(|a| a.id).collect()
    };

    if target_ids.is_empty() {
        return Err(NomenclatureError::EmptyMolecule);
    }

    if !using_selection {
        if !page.arrows.is_empty() || !page.pluses.is_empty() {
            return Err(NomenclatureError::ReactionOrPolymerPresent(
                "reaction scheme".into(),
            ));
        }
        if !page.brackets.is_empty() {
            return Err(NomenclatureError::ReactionOrPolymerPresent(
                "polymer structure".into(),
            ));
        }
    } else {
        // Ensure the selection does not cut through a bond of a larger molecule.
        for b in &page.bonds {
            let a_in = target_ids.contains(&b.a);
            let b_in = target_ids.contains(&b.b);
            if a_in != b_in {
                return Err(NomenclatureError::IncompleteSelection(
                    "the selection crosses a bond to an unselected atom".into(),
                ));
            }
        }
    }

    // Check connectivity within target_ids.
    let fragments = connected_fragments_subset(page, &target_ids);
    if fragments.is_empty() {
        return Err(NomenclatureError::EmptyMolecule);
    }
    if fragments.len() > 1 {
        return Err(NomenclatureError::MultipleMolecules(fragments.len()));
    }

    // Validate atom properties without silently stripping anything.
    let mut custom_labels = Vec::new();
    for atom in &page.atoms {
        if !target_ids.contains(&atom.id) {
            continue;
        }
        if let Some(lbl) = &atom.custom_label {
            custom_labels.push(lbl.clone());
            continue;
        }
        if lookup_element(&atom.element).is_none() {
            custom_labels.push(atom.element.clone());
            continue;
        }
        if atom.radical != RadicalKind::None {
            return Err(NomenclatureError::RadicalsNotSupported);
        }
        if atom.isotope.is_some() {
            return Err(NomenclatureError::IsotopesNotSupported);
        }
        if is_overvalent(page, atom) {
            return Err(NomenclatureError::InvalidValence(format!(
                "atom {} exceeds its allowed valence",
                atom.element
            )));
        }
    }
    if !custom_labels.is_empty() {
        return Err(NomenclatureError::GenericOrCustomAtoms(custom_labels));
    }

    // Reject undefined wavy stereobonds explicitly.
    for bond in &page.bonds {
        if target_ids.contains(&bond.a)
            && target_ids.contains(&bond.b)
            && bond.stereo == BondStereo::UndefinedWavy
        {
            return Err(NomenclatureError::UnsupportedStereochemistry(
                "wavy (undefined/mixed) stereobonds cannot be assigned a unique IUPAC stereo descriptor".into(),
            ));
        }
    }

    let smiles = export_smiles(page, &target_ids);
    if smiles.trim().is_empty() {
        return Err(NomenclatureError::SmilesSerialization(
            "SMILES exporter returned an empty string".into(),
        ));
    }

    let name = generate_iupac_name(&smiles)?;

    Ok(IupacResult {
        name,
        smiles,
        scope_label: if using_selection {
            "Selected molecule"
        } else {
            "Active molecule"
        },
        note: "Generated locally via chematic-chem/chematic-iupac. Valid systematic or retained IUPAC name; not guaranteed to be a Preferred IUPAC Name (PIN).",
    })
}

fn connected_fragments_subset(page: &Page, subset: &HashSet<u64>) -> Vec<Vec<u64>> {
    if subset.is_empty() {
        return Vec::new();
    }
    let all_fragments = connected_fragments(page);
    all_fragments
        .into_iter()
        .map(|frag| frag.into_iter().filter(|id| subset.contains(id)).collect::<Vec<_>>())
        .filter(|frag| !frag.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::import_smiles;
    use crate::model::{BondOrder, PolymerBracket, ReactionArrow};

    fn assert_name_in(smiles: &str, accepted: &[&str]) {
        let got = generate_iupac_name(smiles)
            .unwrap_or_else(|e| panic!("expected name for '{smiles}', got error: {e}"));
        assert!(
            accepted.contains(&got.as_str()),
            "for '{smiles}', got '{got}', expected one of {accepted:?}"
        );
    }

    #[test]
    fn reference_structures_coverage() {
        let cases: &[(&str, &[&str])] = &[
            ("C", &["methane"]),
            ("CC", &["ethane"]),
            ("CCCC", &["butane"]),
            ("CC(C)C", &["2-methylpropane"]),
            ("CC(C)(C)C", &["2,2-dimethylpropane"]),
            ("C=C", &["ethene"]),
            ("CC#C", &["propyne"]),
            ("CCO", &["ethanol"]),
            ("CC(C)O", &["propan-2-ol"]),
            ("CC(C)CCO", &["3-methylbutan-1-ol"]),
            ("CC=O", &["ethanal"]),
            ("CC(=O)CC", &["butan-2-one"]),
            ("CC(=O)O", &["ethanoic acid", "acetic acid"]),
            ("CCOC(=O)C", &["ethyl ethanoate", "ethyl acetate"]),
            ("COC", &["methoxymethane"]),
            ("CCN", &["ethanamine", "ethan-1-amine"]),
            ("CC(=O)N", &["ethanamide", "acetamide"]),
            ("CCCl", &["chloroethane"]),
            ("C1CCCCC1", &["cyclohexane"]),
            ("c1ccccc1", &["benzene"]),
            ("c1ccccc1O", &["phenol"]),
            ("c1ccncc1", &["pyridine"]),
            ("C/C=C/C", &["(2E)-but-2-ene", "(E)-but-2-ene"]),
            ("C/C=C\\C", &["(2Z)-but-2-ene", "(Z)-but-2-ene"]),
            (
                "C[C@H](O)C(=O)O",
                &["(2S)-2-hydroxypropanoic acid", "(S)-2-hydroxypropanoic acid"],
            ),
            (
                "C[C@@H](O)C(=O)O",
                &["(2R)-2-hydroxypropanoic acid", "(R)-2-hydroxypropanoic acid"],
            ),
        ];

        for &(smiles, accepted) in cases {
            assert_name_in(smiles, accepted);
        }
    }

    #[test]
    fn equivalent_smiles_and_kekule_forms_give_same_name() {
        assert_eq!(
            generate_iupac_name("OCC").unwrap(),
            generate_iupac_name("CCO").unwrap()
        );
        assert_eq!(
            generate_iupac_name("CC(=O)OC").unwrap(),
            generate_iupac_name("COC(=O)C").unwrap()
        );
        assert_eq!(
            generate_iupac_name("c1ccccc1").unwrap(),
            generate_iupac_name("C1=CC=CC=C1").unwrap()
        );
        assert_eq!(
            generate_iupac_name("c1ccccc1O").unwrap(),
            generate_iupac_name("OC1=CC=CC=C1").unwrap()
        );
    }

    #[test]
    fn isomers_and_stereoisomers_are_distinguished() {
        // Constitutional isomers
        assert_ne!(
            generate_iupac_name("CCO").unwrap(),
            generate_iupac_name("COC").unwrap()
        );
        assert_ne!(
            generate_iupac_name("CCCC").unwrap(),
            generate_iupac_name("CC(C)C").unwrap()
        );
        // Enantiomers
        let s_name = generate_iupac_name("C[C@H](O)C(=O)O").unwrap();
        let r_name = generate_iupac_name("C[C@@H](O)C(=O)O").unwrap();
        assert_ne!(s_name, r_name);
        // E/Z diastereomers
        let e_name = generate_iupac_name("C/C=C/C").unwrap();
        let z_name = generate_iupac_name("C/C=C\\C").unwrap();
        assert_ne!(e_name, z_name);
    }

    #[test]
    fn invalid_and_unsupported_inputs_return_explicit_errors() {
        assert!(matches!(
            generate_iupac_name(""),
            Err(NomenclatureError::EmptyMolecule)
        ));
        assert!(matches!(
            generate_iupac_name("not_a_smiles"),
            Err(NomenclatureError::SmilesParse(_))
        ));
        assert!(matches!(
            generate_iupac_name("C.C"),
            Err(NomenclatureError::MultipleMolecules(2))
        ));
        assert!(matches!(
            generate_iupac_name("[13CH4]"),
            Err(NomenclatureError::IsotopesNotSupported)
        ));
        assert!(matches!(
            generate_iupac_name("[CH3]"),
            Err(NomenclatureError::UnsupportedStructure(_))
        ));
        assert!(generate_iupac_name("[Fe]").is_ok());
    }

    #[test]
    fn page_validation_and_immutability() {
        let mut page = Page::new("Test");
        assert!(matches!(
            generate_iupac_name_for_page(&page, &HashSet::new()),
            Err(NomenclatureError::EmptyDocument)
        ));

        // Import two disconnected molecules: ethanol and benzene.
        let eth_ids = import_smiles(&mut page, "CCO", 100.0, 100.0, 46.0).unwrap();
        let _benz_ids = import_smiles(&mut page, "c1ccccc1", 300.0, 100.0, 46.0).unwrap();

        let snapshot_atoms = page.atoms.len();
        let snapshot_bonds = page.bonds.len();

        // Without selection, multiple molecules must be rejected.
        assert!(matches!(
            generate_iupac_name_for_page(&page, &HashSet::new()),
            Err(NomenclatureError::MultipleMolecules(2))
        ));

        // Incomplete selection (only 1 atom of ethanol) must be rejected.
        let partial: HashSet<u64> = [eth_ids.ids[0]].into_iter().collect();
        assert!(matches!(
            generate_iupac_name_for_page(&page, &partial),
            Err(NomenclatureError::IncompleteSelection(_))
        ));

        // Complete selection of ethanol succeeds without mutating page.
        let eth_set: HashSet<u64> = eth_ids.ids.iter().copied().collect();
        let res = generate_iupac_name_for_page(&page, &eth_set).unwrap();
        assert_eq!(res.name, "ethanol");
        assert_eq!(res.scope_label, "Selected molecule");
        assert_eq!(page.atoms.len(), snapshot_atoms);
        assert_eq!(page.bonds.len(), snapshot_bonds);
    }

    #[test]
    fn page_rejects_reactions_polymers_custom_labels_radicals_and_overvalence() {
        // Reaction scheme without selection
        let mut rxn_page = Page::new("Rxn");
        import_smiles(&mut rxn_page, "CCO", 100.0, 100.0, 46.0).unwrap();
        rxn_page.arrows.push(ReactionArrow {
            id: 999,
            x1: 150.0,
            y1: 100.0,
            x2: 220.0,
            y2: 100.0,
            kind: crate::model::ArrowKind::Forward,
            above_text: String::new(),
            below_text: String::new(),
        });
        assert!(matches!(
            generate_iupac_name_for_page(&rxn_page, &HashSet::new()),
            Err(NomenclatureError::ReactionOrPolymerPresent(_))
        ));

        // Polymer bracket without selection
        let mut poly_page = Page::new("Poly");
        import_smiles(&mut poly_page, "CC", 100.0, 100.0, 46.0).unwrap();
        poly_page.brackets.push(PolymerBracket {
            id: 998,
            x1: 80.0,
            y1: 80.0,
            x2: 140.0,
            y2: 120.0,
            subscript: "n".into(),
        });
        assert!(matches!(
            generate_iupac_name_for_page(&poly_page, &HashSet::new()),
            Err(NomenclatureError::ReactionOrPolymerPresent(_))
        ));

        // Custom R-group label
        let mut r_page = Page::new("R");
        let a = r_page.add_atom("C", 0.0, 0.0);
        let b = r_page.add_atom("C", 46.0, 0.0);
        r_page.atoms[1].custom_label = Some("R1".into());
        r_page.add_bond(a, b, BondOrder::Single);
        assert!(matches!(
            generate_iupac_name_for_page(&r_page, &HashSet::new()),
            Err(NomenclatureError::GenericOrCustomAtoms(_))
        ));

        // Radical
        let mut rad_page = Page::new("Rad");
        rad_page.add_atom("C", 0.0, 0.0);
        rad_page.atoms[0].radical = RadicalKind::Monoradical;
        assert!(matches!(
            generate_iupac_name_for_page(&rad_page, &HashSet::new()),
            Err(NomenclatureError::RadicalsNotSupported)
        ));

        // Overvalent carbon (5 bonds)
        let mut ov_page = Page::new("OV");
        let c = ov_page.add_atom("C", 0.0, 0.0);
        for k in 0..5 {
            let h = ov_page.add_atom("C", 40.0 * (k as f32 + 1.0), 0.0);
            ov_page.add_bond(c, h, BondOrder::Single);
        }
        assert!(matches!(
            generate_iupac_name_for_page(&ov_page, &HashSet::new()),
            Err(NomenclatureError::InvalidValence(_))
        ));
    }
}
