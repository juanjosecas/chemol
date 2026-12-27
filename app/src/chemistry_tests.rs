//! Regression tests for formulas, masses, stereodescriptors and file round trips.

use std::collections::HashSet;

use crate::aromaticity::set_aromaticity;
use crate::chemistry::*;
use crate::data_loss::{has_stereochemistry, lost_content, smiles_has_stereo, InterchangeFormat};
use crate::export::export_svg;
use crate::formats::*;
use crate::model::*;
use crate::storage::write_atomic;

const REFERENCE: &str = include_str!("../tests/data/reference_molecules.tsv");

struct Reference {
    name: &'static str,
    smiles: &'static str,
    formula: &'static str,
    mono: f64,
    weight: f64,
    weight_tolerance: f64,
}

fn references() -> Vec<Reference> {
    let rows: Vec<Reference> = REFERENCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let decimals = f[4].split_once('.').map_or(0, |(_, d)| d.len()) as i32;
            Reference {
                name: f[0],
                smiles: f[1],
                formula: f[2].trim_end_matches(['+', '-']),
                mono: f[3].parse().unwrap(),
                weight: f[4].parse().unwrap(),
                // One unit in the last published digit. The floor allows for PubChem rounding
                // sulfur to 32.07, where IUPAC gives 32.06.
                weight_tolerance: 10f64.powi(-decimals).max(0.015),
            }
        })
        .collect();
    assert!(rows.len() >= 50);
    rows
}

fn read(smiles: &str) -> Page {
    let mut page = Page::new("t");
    import_smiles(&mut page, smiles, 0.0, 0.0, 46.0).unwrap_or_else(|e| panic!("{smiles}: {e}"));
    page
}

fn props(page: &Page) -> MolecularProperties {
    calculate_properties(page, &HashSet::new())
}

fn formula(page: &Page) -> String {
    props(page).formula_plain
}

fn write_smiles(page: &Page) -> String {
    export_smiles(page, &HashSet::new())
}

fn through_mol(page: &Page) -> Page {
    let mol = export_mol_v2000(page).unwrap();
    let mut back = Page::new("back");
    import_mol_v2000(&mut back, &mol, 0.0, 0.0, 46.0).unwrap_or_else(|e| panic!("{e}\n{mol}"));
    back
}

fn overvalent(page: &Page) -> usize {
    page.atoms.iter().filter(|a| is_overvalent(page, a)).count()
}

#[test]
fn formulas_and_masses_match_pubchem() {
    let mut errors = Vec::new();
    for r in references() {
        let page = read(r.smiles);
        let p = props(&page);
        if p.formula_plain != r.formula {
            errors.push(format!("{}: formula {} instead of {}", r.name, p.formula_plain, r.formula));
        }
        if (p.monoisotopic_mass - r.mono).abs() > 2e-4 {
            errors.push(format!("{}: exact mass {} instead of {}", r.name, p.monoisotopic_mass, r.mono));
        }
        if (p.formula_weight - r.weight).abs() > r.weight_tolerance {
            errors.push(format!("{}: weight {} instead of {}", r.name, p.formula_weight, r.weight));
        }
        if overvalent(&page) > 0 {
            errors.push(format!("{}: overvalent atoms", r.name));
        }
        let percent: f64 = p.composition.iter().map(|c| c.1).sum();
        if (percent - 100.0).abs() > 1e-6 {
            errors.push(format!("{}: composition adds up to {}", r.name, percent));
        }
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

#[test]
fn round_trips_and_edits_keep_formula_and_mass() {
    let mut errors = Vec::new();
    for r in references() {
        let page = read(r.smiles);
        let want = props(&page);
        let mut kekule = page.clone();
        set_aromaticity(&mut kekule, false);
        let mut aromatic = kekule.clone();
        set_aromaticity(&mut aromatic, true);
        let mut with_h = page.clone();
        add_explicit_hydrogens(&mut with_h, 46.0, &HashSet::new());
        let mut without_h = with_h.clone();
        remove_explicit_hydrogens(&mut without_h, &HashSet::new());

        let results = [
            ("SMILES", read(&write_smiles(&page))),
            ("SMILES from Kekulé", read(&write_smiles(&kekule))),
            ("MOL", through_mol(&page)),
            ("Kekulé", kekule),
            ("aromatic", aromatic),
            ("explicit H", with_h),
            ("implicit H", without_h),
        ];
        for (step, got) in results {
            let p = props(&got);
            if p.formula_plain != want.formula_plain
                || (p.monoisotopic_mass - want.monoisotopic_mass).abs() > 1e-6
                || overvalent(&got) > 0
            {
                errors.push(format!("{} after {}: {}", r.name, step, p.formula_plain));
            }
        }
    }
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

#[test]
fn kekule_forms_leave_no_aromatic_carbon_without_a_double_bond() {
    for r in references().iter().filter(|r| r.smiles.contains('c')) {
        let page = read(r.smiles);
        let mut kekule = page.clone();
        set_aromaticity(&mut kekule, false);
        for a in page.atoms.iter().filter(|a| a.element == "C" && a.charge == 0) {
            let was_aromatic = page.neighbors(a.id).iter().any(|(_, b)| b.order == BondOrder::Aromatic);
            let doubles = kekule.neighbors(a.id).iter().filter(|(_, b)| b.order == BondOrder::Double).count();
            assert!(!was_aromatic || doubles == 1, "{}: carbon with {} double bonds", r.name, doubles);
        }
    }
}

#[test]
fn naphthalene_becomes_aromatic_from_any_kekule_form() {
    for smiles in ["C1=CC=C2C=CC=CC2=C1", "C1=CC2=CC=CC=C2C=C1", "C1=CC2=C(C=C1)C=CC=C2"] {
        let mut page = read(smiles);
        assert_eq!(set_aromaticity(&mut page, true), 11, "{smiles}");
    }
    let mut quinone = read("O=C1C=CC(=O)C=C1");
    assert_eq!(set_aromaticity(&mut quinone, true), 0);
}

#[test]
fn bracket_atoms_are_read_and_written_back() {
    assert_eq!(formula(&read("[CH3]")), "CH3");
    assert!((props(&read("[CH3]")).monoisotopic_mass - 15.023475).abs() < 1e-5);
    assert_eq!(formula(&read("[C]")), "C");
    assert_eq!(formula(&read("[H][H]")), "H2");
    assert_eq!(read("[Fe++]").atoms[0].charge, 2);
    assert_eq!(read("[O-2]").atoms[0].charge, -2);
    let mapped = read("[CH3:7]O");
    assert_eq!((formula(&mapped).as_str(), mapped.atoms[0].map_number), ("CH4O", Some(7)));
    for s in ["[CH3]", "[NH4+]", "[13CH4]", "[CH3:7]O", "c1cc[nH]c1", "c1ccc(-c2ccccc2)cc1", "[Fe+2]"] {
        let once = write_smiles(&read(s));
        assert_eq!(write_smiles(&read(&once)), once, "{s}");
    }
    assert_eq!(write_smiles(&read("[CH3]")), "[CH3]");
}

#[test]
fn rings_joined_without_a_dash_get_a_single_bond() {
    let page = read("c1ccccc1c1ccccc1");
    assert_eq!(page.bonds.iter().filter(|b| b.order == BondOrder::Single).count(), 1);
}

#[test]
fn invalid_smiles_leave_the_page_unchanged() {
    for s in ["CC[Xx]", "C1CC", "CC[NH", "CX", "C[N@@Q]", "C(C)C$"] {
        let mut page = read("CCO");
        assert!(import_smiles(&mut page, s, 0.0, 0.0, 46.0).is_err(), "{s}");
        assert_eq!((page.atoms.len(), page.bonds.len()), (3, 2), "{s}");
    }
}

#[test]
fn editing_an_atom_releases_its_declared_hydrogens() {
    let mut page = read("[CH3]");
    let c = page.atoms[0].id;
    let o = page.add_atom("O", 46.0, 0.0);
    page.add_bond(c, o, BondOrder::Single);
    assert_eq!(formula(&page), "CH4O");

    let mut acid = read("C[O-]");
    acid.atoms[1].set_charge(0);
    assert_eq!(formula(&acid), "CH4O");

    let mut pyrrole = read("Cn1cccc1");
    let methyl = pyrrole.atoms[0].id;
    pyrrole.remove_atoms(&[methyl]);
    assert_eq!(formula(&pyrrole), "C4H5N");
}

#[test]
fn mol_keeps_isotopes_radicals_and_charges() {
    let mut page = read("[13CH4].CC.[2H]O[2H].[O-]C");
    page.atoms[1].set_radical(RadicalKind::Monoradical);
    page.atoms[2].set_radical(RadicalKind::TripletBiradical);
    let back = through_mol(&page);
    for (a, b) in page.atoms.iter().zip(&back.atoms) {
        assert_eq!((a.isotope, a.radical, a.charge), (b.isotope, b.radical, b.charge));
    }
    assert_eq!(formula(&back), formula(&page));
}

#[test]
fn mol_v2000_limits_and_bad_files_are_reported() {
    let v3000 = "t\n\n\n  0  0  0  0  0  0            999 V3000\nM  V30 BEGIN CTAB\nM  END\n";
    let err = import_mol_v2000(&mut Page::new("p"), v3000, 0.0, 0.0, 46.0).unwrap_err();
    assert!(err.contains("V3000"));
    for text in ["", "a\nb\nc\n  é  0\n", "a\nb\nc\néééééé\n", "a\nb\nc\n  2  1  0 V2000\n"] {
        assert!(import_mol_v2000(&mut Page::new("p"), text, 0.0, 0.0, 46.0).is_err(), "{text:?}");
    }

    let mut page = Page::new("big");
    for i in 0..999 {
        page.add_atom("C", i as f32 * 46.0, 0.0);
    }
    assert_eq!(through_mol(&page).atoms.len(), 999);
    page.add_atom("C", 0.0, 46.0);
    assert!(export_mol_v2000(&page).is_err());
}

#[test]
fn sdf_records_with_blank_titles_are_read() {
    let mol = export_mol_v2000(&read("CCO")).unwrap();
    let untitled = mol.split_once('\n').unwrap().1;
    for eol in ["\n", "\r\n"] {
        let sdf = format!("\n{untitled}$$$$\n\n{untitled}$$$$\n").replace('\n', eol);
        let pages = import_sdf(&sdf, 0.0, 0.0, 46.0).unwrap();
        assert_eq!(pages.len(), 2);
        assert!(pages.iter().all(|p| formula(p) == "C2H6O"));
    }
}

/// Four-coordinate carbon drawn with three neighbours clockwise from the top.
fn center(elements: [&str; 3], stereo: BondStereo, wide_end_at_center: bool) -> Page {
    let mut page = Page::new("c");
    let c = page.add_atom("C", 0.0, 0.0);
    for (i, (el, (x, y))) in elements.iter().zip([(0.0, -46.0), (40.0, 23.0), (-40.0, 23.0)]).enumerate() {
        let id = page.add_atom(*el, x, y);
        let (a, b) = if wide_end_at_center { (id, c) } else { (c, id) };
        let bond = page.add_bond(a, b, BondOrder::Single).unwrap();
        if i == 0 {
            page.find_bond_mut(bond).unwrap().stereo = stereo;
        }
    }
    page
}

#[test]
fn stereodescriptors_are_right_or_absent() {
    let label = |mut page: Page| {
        let summary = generate_stereo_descriptors(&mut page);
        (page.atoms[0].stereo_descriptor.clone(), summary.undetermined)
    };
    use BondStereo::{DownHash, UpWedge};
    let r = Some("(R)".to_string());
    let s = Some("(S)".to_string());
    // Hydrogen points away from the viewer: Br, Cl, F clockwise is R
    assert_eq!(label(center(["Br", "Cl", "F"], UpWedge, false)), (r.clone(), 0));
    assert_eq!(label(center(["Br", "Cl", "F"], DownHash, false)), (s.clone(), 0));
    assert_eq!(label(center(["Br", "F", "Cl"], UpWedge, false)), (s, 0));
    assert_eq!(label(center(["F", "Br", "Cl"], UpWedge, false)), (r, 0));
    // The wide end of a wedge says nothing about this atom
    assert_eq!(label(center(["Br", "Cl", "F"], UpWedge, true)), (None, 0));
    // Alanine-like tie between two carbons needs the full CIP rules
    assert_eq!(label(center(["N", "C", "C"], UpWedge, false)), (None, 1));
}

#[test]
fn lost_content_is_listed_per_format() {
    use InterchangeFormat::*;
    let mut doc = Document::new();
    doc.pages[0] = read("CCO");
    assert!(lost_content(&doc, Mol).is_empty());
    assert!(lost_content(&doc, Sdf).is_empty());
    assert!(!lost_content(&doc, Xyz).is_empty());
    doc.pages.push(read("CC"));
    assert_eq!(lost_content(&doc, Mol).len(), 1);
    assert!(lost_content(&doc, Sdf).is_empty());
    doc.pages[0].atoms[0].custom_label = Some("R".into());
    assert_eq!(lost_content(&doc, Sdf).len(), 1);
}

#[test]
fn stereochemistry_that_smiles_would_lose_is_detected() {
    assert!(smiles_has_stereo("N[C@@H](C)C(=O)O alanine"));
    assert!(smiles_has_stereo("F/C=C/F"));
    assert!(!smiles_has_stereo("CCO name/with@signs"));
    assert!(has_stereochemistry(&read("FC=CF")));
    assert!(has_stereochemistry(&center(["Br", "Cl", "F"], BondStereo::UpWedge, false)));
    for s in ["C=CC", "CC(C)=CC", "CC(=O)C", "C1=CCCCC1", "c1ccccc1", "CS(=O)(=O)C"] {
        assert!(!has_stereochemistry(&read(s)), "{s}");
    }
}

#[test]
fn svg_escapes_labels() {
    let mut page = read("CO");
    page.atoms[1].custom_label = Some("R<1>&\u{1}".into());
    let svg = export_svg(&page, &StructureStyle::default(), false).unwrap();
    assert!(svg.contains(">R&lt;1&gt;&amp;</text>"));
}

#[test]
fn atomic_write_replaces_files_and_leaves_no_temporaries() {
    let dir = std::env::temp_dir().join(format!("chemol-test-{}-atomic", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.json");
    write_atomic(&path, b"one").unwrap();
    write_atomic(&path, b"two").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    #[cfg(unix)]
    {
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        write_atomic(&link, b"three").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read(&path).unwrap(), b"three");
        std::fs::remove_file(link).unwrap();
    }
    assert!(write_atomic(&dir.join("missing/doc.json"), b"x").is_err());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}
