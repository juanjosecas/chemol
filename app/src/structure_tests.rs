//! Tests of rings, layout, stereochemistry and canonical SMILES.

use std::collections::HashSet;

use crate::formats::*;
use crate::aromaticity::set_aromaticity;
use crate::chemistry::{
    add_explicit_hydrogens, calculate_properties, flip_atoms, flip_on_bond, remove_explicit_hydrogens,
};
use crate::graph::{find_rings, Graph};
use crate::model::*;
use crate::stereo::{clean, descriptors, label_page, perceive};
use crate::validate::{check, Severity};

const REFERENCE: &str = include_str!("../tests/data/reference_structures.tsv");

fn read(smiles: &str) -> (Page, usize) {
    let mut page = Page::new("t");
    let import = import_smiles(&mut page, smiles, 0.0, 0.0, 46.0).unwrap_or_else(|e| panic!("{smiles}: {e}"));
    (page, import.lost_stereo)
}

fn canonical(page: &Page) -> String {
    export_smiles(page, &HashSet::new())
}

/// The same drawing with its atoms and bonds stored in another order.
fn shuffled(page: &Page, seed: u64) -> Page {
    let mut state = seed;
    let mut next = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as usize % n
    };
    let mut out = page.clone();
    for i in (1..out.atoms.len()).rev() {
        out.atoms.swap(i, next(i + 1));
    }
    for i in (1..out.bonds.len()).rev() {
        out.bonds.swap(i, next(i + 1));
    }
    for b in out.bonds.iter_mut().filter(|b| b.stereo == BondStereo::None) {
        if next(2) == 0 {
            std::mem::swap(&mut b.a, &mut b.b);
        }
    }
    out
}

fn crossings(page: &Page) -> usize {
    let p = |id: u64| page.find_atom(id).map(|a| [f64::from(a.x), f64::from(a.y)]).unwrap();
    let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut n = 0;
    for (i, x) in page.bonds.iter().enumerate() {
        for y in &page.bonds[i + 1..] {
            if [x.a, x.b].iter().any(|id| *id == y.a || *id == y.b) {
                continue;
            }
            let (a, b, c, d) = (p(x.a), p(x.b), p(y.a), p(y.b));
            n += usize::from(side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0);
        }
    }
    n
}

/// Shortest distance between two atoms, in bond lengths.
fn closest(page: &Page) -> f32 {
    let mut best = f32::MAX;
    for (i, a) in page.atoms.iter().enumerate() {
        for b in &page.atoms[i + 1..] {
            best = best.min((a.x - b.x).hypot(a.y - b.y) / 46.0);
        }
    }
    best
}

/// R/S and E/Z as "index:label", by atom and by the atoms of the bond.
fn labels(page: &Page) -> String {
    let graph = Graph::new(page);
    let rings = graph.rings();
    let (stereo, _) = perceive(page, &graph, &rings);
    let (found, summary) = descriptors(&graph, &rings, &stereo);
    let mut out: Vec<String> = found.centers.iter().map(|(a, l)| format!("{a}:{l}")).collect();
    out.extend(found.doubles.iter().map(|(b, l)| {
        let link = graph.links[*b];
        format!("{}-{}:{l}", link.a.min(link.b), link.a.max(link.b))
    }));
    out.sort();
    out.push(format!("?{}", summary.undetermined));
    out.join(",")
}

/// Write what CheMol makes of a list of SMILES, to compare it with other programs:
/// `CHEMOL_CHECK=<list> cargo test --release check_external -- --ignored`
#[test]
#[ignore]
fn check_external() {
    let path = std::env::var("CHEMOL_CHECK").unwrap();
    let mut out = String::new();
    std::fs::create_dir_all(format!("{path}.mol")).unwrap();
    for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
        let start = std::time::Instant::now();
        let (page, lost) = read(line);
        let drawn = start.elapsed().as_millis();
        let text = canonical(&page);
        let total = start.elapsed().as_millis();
        let same = (1..4).all(|s| canonical(&shuffled(&page, s)) == text);
        let again = canonical(&read(&text).0) == text;
        let mut tidy = page.clone();
        clean(&mut tidy, 46.0, &HashSet::new());
        let cleaned = canonical(&tidy) == text;
        let mol = export_mol_v2000(&page).unwrap();
        let mut back = Page::new("m");
        import_mol_v2000(&mut back, &mol, 0.0, 0.0, 46.0).unwrap();
        let through_mol = canonical(&back) == text;
        std::fs::write(format!("{path}.mol/{n}.mol"), mol).unwrap();
        if std::env::var_os("CHEMOL_PICTURES").is_some() {
            let mut labelled = page.clone();
            label_page(&mut labelled);
            let style = StructureStyle { show_stereo_descriptors: true, ..StructureStyle::default() };
            let svg = crate::export::export_svg(&labelled, &style, false).unwrap();
            std::fs::write(format!("{path}.mol/{n:04}.svg"), svg).unwrap();
        }
        out += &format!(
            "{text}\t{lost}\t{same}\t{again}\t{cleaned}\t{through_mol}\t{}\t{:.2}\t{}\t{drawn}\t{total}\n",
            crossings(&page),
            closest(&page),
            labels(&page)
        );
    }
    std::fs::write(format!("{path}.out"), out).unwrap();
}

struct Reference {
    name: String,
    formula: &'static str,
    smiles: &'static str,
    other: &'static str,
    labels: Vec<&'static str>,
}

fn references() -> Vec<Reference> {
    let rows: Vec<Reference> = REFERENCE
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Reference {
                name: format!("{} {}", f[0], f[1]),
                formula: f[2].split(['+', '-']).next().unwrap(),
                smiles: f[3],
                other: f[4],
                labels: f[5].split_whitespace().collect(),
            }
        })
        .collect();
    assert!(rows.len() > 150);
    rows
}

fn report(errors: Vec<String>) {
    assert!(errors.is_empty(), "\n{}", errors.join("\n"));
}

#[test]
fn canonical_smiles_depends_only_on_the_molecule() {
    let mut errors = Vec::new();
    for r in references() {
        let (page, lost) = read(r.smiles);
        let text = canonical(&page);
        if lost > 0 {
            errors.push(format!("{}: {lost} stereo elements not drawn", r.name));
        }
        if calculate_properties(&page, &HashSet::new()).formula_plain != r.formula {
            errors.push(format!("{}: formula", r.name));
        }
        let mut kekule = page.clone();
        set_aromaticity(&mut kekule, false);
        let variants = [
            ("another SMILES of the molecule", read(r.other).0),
            ("its own SMILES", read(&text).0),
            ("another atom order", shuffled(&page, 7)),
            ("the Kekulé form", kekule),
        ];
        for (from, got) in variants {
            if canonical(&got) != text {
                errors.push(format!("{} from {from}: {} instead of {text}", r.name, canonical(&got)));
            }
        }
    }
    report(errors);
}

#[test]
fn files_and_editing_keep_connectivity_and_stereochemistry() {
    let mut errors = Vec::new();
    for r in references() {
        let page = read(r.smiles).0;
        let text = canonical(&page);
        let mut mol = Page::new("m");
        import_mol_v2000(&mut mol, &export_mol_v2000(&page).unwrap(), 0.0, 0.0, 46.0).unwrap();
        let json: Page = serde_json::from_str(&serde_json::to_string(&page).unwrap()).unwrap();
        let mut tidy = page.clone();
        clean(&mut tidy, 46.0, &HashSet::new());
        let mut flipped = page.clone();
        flip_atoms(&mut flipped, &HashSet::new(), true);
        let mut turned = page.clone();
        if let Some(b) = page.bonds.first() {
            flip_on_bond(&mut turned, b.id);
        }
        let mut with_h = page.clone();
        add_explicit_hydrogens(&mut with_h, 46.0, &HashSet::new());
        let mut without_h = with_h.clone();
        remove_explicit_hydrogens(&mut without_h, &HashSet::new());
        for (step, got) in [("explicit H", with_h), ("implicit H", without_h)] {
            if canonical(&got) != text {
                errors.push(format!("{} after {step}: {} instead of {text}", r.name, canonical(&got)));
            }
        }
        for (step, got) in [("MOL", mol), ("JSON", json), ("clean", tidy), ("flip", flipped), ("flip on bond", turned)] {
            if canonical(&got) != text {
                errors.push(format!("{} after {step}: {} instead of {text}", r.name, canonical(&got)));
            }
        }
    }
    report(errors);
}

#[test]
fn cip_labels_match_the_reference() {
    let mut errors = Vec::new();
    for r in references() {
        let page = read(r.smiles).0;
        let found = labels(&page);
        let found: Vec<&str> = found.split(',').filter(|l| !l.starts_with('?')).collect();
        let mut wanted = r.labels.clone();
        wanted.sort_unstable();
        if found != wanted {
            errors.push(format!("{}: {found:?} instead of {wanted:?}", r.name));
        }
    }
    report(errors);
}

#[test]
fn layouts_are_readable() {
    let mut errors = Vec::new();
    let mut crossed = 0;
    for r in references() {
        let page = read(r.smiles).0;
        crossed += usize::from(crossings(&page) > 0);
        if crossings(&page) > 2 {
            errors.push(format!("{}: {} crossings", r.name, crossings(&page)));
        }
        if closest(&page) < 0.15 {
            errors.push(format!("{}: atoms at {}", r.name, closest(&page)));
        }
    }
    // Some bridged and macrocyclic systems have no flat drawing without crossings
    assert!(crossed <= 12, "{crossed} drawings with crossings");
    report(errors);
}

#[test]
fn rings_are_the_smallest_set() {
    let sizes = |smiles: &str| {
        let mut s: Vec<usize> = find_rings(&read(smiles).0).iter().map(Vec::len).collect();
        s.sort_unstable();
        s
    };
    assert_eq!(sizes("C12C3C4C1C5C2C3C45"), [4; 5]); // cubane
    assert_eq!(sizes("C1CCCCCCCCCCC1"), [12]);
    assert_eq!(sizes("c1ccc2ccccc2c1"), [6, 6]);
    assert_eq!(sizes("C1CC2CCC1C2"), [5, 5]); // norbornane
    assert_eq!(sizes("C1CCC2(CC1)CCCC2"), [5, 6]);
    assert!(sizes("CCCC").is_empty());
}

#[test]
fn smiles_marks_are_equivalent_when_they_describe_the_same_molecule() {
    let same = |a: &str, b: &str| assert_eq!(canonical(&read(a).0), canonical(&read(b).0), "{a} and {b}");
    let differ = |a: &str, b: &str| assert_ne!(canonical(&read(a).0), canonical(&read(b).0), "{a} and {b}");
    // From the OpenSMILES specification
    same("N[C@](Br)(O)C", "Br[C@](O)(N)C");
    same("N[C@H](O)C", "[H][C@](N)(C)O");
    same("N[C@@H](C)O", "N[C@@]([H])(C)O");
    same("FC1C[C@](Br)(Cl)CCC1", "[C@]1(Br)(Cl)CCCC(F)C1");
    same("F/C=C/F", "F\\C=C\\F");
    same("F/C=C/F", "C(\\F)=C/F");
    same("C/C=C/1CC1C", "C/C=C1\\CC1C");
    differ("C/C=C/1CC1C", "C/C=C1/CC1C");
    differ("F/C=C/F", "F/C=C\\F");
    differ("F/C=C/F", "FC=CF");
    differ("N[C@H](O)C", "N[C@@H](O)C");
    differ("N[C@H](O)C", "NC(O)C");
    // Marks without meaning disappear
    same("C[C@H](C)O", "CC(C)O");
    same("C/C(C)=C/C", "CC(C)=CC");
    // Ring stereochemistry between equivalent branches
    differ("C[C@H]1CC[C@@H](C)CC1", "C[C@H]1CC[C@H](C)CC1");
    same("C[C@H]1CC[C@@H](C)CC1", "C[C@@H]1CC[C@H](C)CC1");
    differ("[H]/N=C(/C)F", "[H]/N=C(\\C)F");
    assert_eq!(read("F[Pt@SP1](Cl)(Br)I").1, 1);
}

#[test]
fn removing_a_wedged_hydrogen_keeps_the_centre() {
    let mut page = read("[H][C@](N)(C)O").0;
    // Draw the centre with the wedge on the hydrogen only
    let center = page.atoms[1].id;
    let h = page.atoms[0].id;
    let want = canonical(&read("N[C@H](O)C").0);
    for mark in [BondStereo::UpWedge, BondStereo::DownHash] {
        for b in &mut page.bonds {
            b.stereo = BondStereo::None;
            if b.a == h || b.b == h {
                (b.a, b.b, b.stereo) = (center, h, mark);
            }
        }
        let before = canonical(&page);
        assert!(before == want || before == canonical(&read("N[C@@H](O)C").0));
        let mut bare = page.clone();
        remove_explicit_hydrogens(&mut bare, &HashSet::new());
        // The wedge needs its hydrogen
        assert_eq!(bare.atoms.len(), 5);
        assert_eq!(canonical(&bare), before);
    }
}

#[test]
fn undefined_double_bonds_stay_undefined() {
    let (page, _) = read("FC=CF");
    assert!(page.bonds.iter().any(|b| b.stereo == BondStereo::UndefinedWavy));
    let mut mol = Page::new("m");
    import_mol_v2000(&mut mol, &export_mol_v2000(&page).unwrap(), 0.0, 0.0, 46.0).unwrap();
    assert_eq!(canonical(&mol), canonical(&page));
    assert!(!canonical(&page).contains(['/', '\\']));
}

#[test]
fn labels_are_written_on_the_page() {
    let mut page = read("C/C=C/[C@H](N)C(=O)O").0;
    let found = label_page(&mut page);
    assert_eq!((found.assigned, found.undetermined), (2, 0));
    assert_eq!(page.bonds.iter().filter_map(|b| b.stereo_descriptor.as_deref()).collect::<Vec<_>>(), ["(E)"]);
    assert_eq!(page.atoms.iter().filter(|a| a.stereo_descriptor.is_some()).count(), 1);
}

#[test]
fn problems_are_listed_with_their_atoms() {
    let messages = |page: &Page| check(page).into_iter().map(|i| i.message).collect::<Vec<_>>();
    assert!(check(&read("CC(=O)Oc1ccccc1C(=O)O").0).is_empty());
    assert!(check(&read("C[C@H](N)C(=O)O").0).is_empty());

    let page = read("CC(N)C(=O)O").0;
    let found = check(&page);
    assert_eq!((found.len(), found[0].atoms.clone()), (1, vec![page.atoms[1].id]), "{found:?}");

    let mut five = read("CC(C)(C)C").0;
    let extra = five.add_atom("C", 200.0, 200.0);
    let middle = five.atoms[1].id;
    five.add_bond(middle, extra, BondOrder::Single);
    assert_eq!(check(&five)[0].severity, Severity::Error);

    let mut close = read("CC.O").0;
    (close.atoms[2].x, close.atoms[2].y) = (close.atoms[0].x + 2.0, close.atoms[0].y);
    assert!(messages(&close).iter().any(|m| m.contains("overlap")));

    let mut charged = read("CO").0;
    charged.atoms[1].charge = 3;
    assert!(messages(&charged).iter().any(|m| m.contains("unusual")));

    let mut wedge = read("CCO").0;
    wedge.bonds[0].stereo = BondStereo::UpWedge;
    assert!(messages(&wedge).iter().any(|m| m.contains("narrow end")));
}

#[test]
fn isotope_patterns_and_adducts_match_external_values() {
    let props = |s: &str| calculate_properties(&read(s).0, &HashSet::new());
    // Multinomial expansion of the NIST abundances, worked out outside CheMol
    let expected: [(&str, &[(f64, f64)]); 3] = [
        ("Clc1ccc(Br)cc1", &[(189.91794, 77.249), (190.92132, 5.049), (191.91568, 100.0), (192.91905, 6.528), (193.91301, 24.222), (194.91634, 1.574)]),
        ("Cn1cnc2c1c(=O)n(C)c(=O)n2C", &[(194.07983, 100.0), (195.08232, 10.305), (196.08442, 0.892)]),
        ("CC1(C)S[C@@H]2[C@H](NC(=O)Cc3ccccc3)C(=O)N2[C@H]1C(=O)O", &[(334.09818, 100.0), (335.10117, 19.185), (336.09748, 7.038), (337.09925, 1.08), (338.10041, 0.14)]),
    ];
    for (smiles, peaks) in expected {
        let got = props(smiles).pattern.unwrap();
        assert_eq!(got.len(), peaks.len(), "{smiles}: {got:?}");
        for (g, (mz, height)) in got.iter().zip(peaks) {
            assert!((g.mass - mz).abs() < 2e-5 && (g.height - height).abs() < 2e-3, "{smiles}: {g:?} {mz} {height}");
        }
    }
    // Caffeine: C8H10N4O2 is 194.080376
    let ions = props("Cn1cnc2c1c(=O)n(C)c(=O)n2C").ions;
    for (name, mz) in [("[M+H]+", 195.08765), ("[M+Na]+", 217.06960), ("[M+K]+", 233.04353), ("[M+NH4]+", 212.11420)] {
        let got = ions.iter().find(|i| i.0 == name).unwrap().1;
        assert!((got - mz).abs() < 2e-5, "{name}: {got}");
    }
    // Choline has its own charge: C5H14NO+ is 104.10699
    let choline = props("C[N+](C)(C)CCO");
    assert_eq!(choline.ions.len(), 1);
    assert!((choline.ions[0].1 - 104.10699).abs() < 2e-5);
    // A label is not part of the natural mixture
    let labelled = props("[13CH4]").pattern.unwrap();
    assert!(labelled.len() == 1 && (labelled[0].mass - 17.034106).abs() < 1e-5);
    assert!(props("[Tc]").pattern.is_none());
}
