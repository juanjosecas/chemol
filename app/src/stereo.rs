//! Tetrahedral and double-bond stereochemistry: reading it from the drawing, writing it back as
//! wedges, and CIP descriptors.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::canon::symmetry_classes;
use crate::chemistry::{clean_structure, connected_fragments};
use crate::graph::Graph;
use crate::isotopes::isotope_mass;
use crate::layout::{coordinates, same_side, Point};
use crate::model::{BondOrder, BondStereo, Page};

/// Stands for an implicit hydrogen or a lone pair among the neighbours of a centre.
pub const IMPLICIT: usize = usize::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Center {
    pub neighbours: [usize; 4],
    /// Seen from the first neighbour, the other three run clockwise.
    pub clockwise: bool,
}

impl Center {
    /// The same arrangement described with the neighbours in another order.
    pub fn clockwise_in(&self, order: &[usize; 4]) -> bool {
        self.clockwise == is_even(&self.neighbours, order)
    }
}

/// Whether going from one order to the other takes an even number of swaps.
fn is_even(from: &[usize; 4], to: &[usize; 4]) -> bool {
    let p = to.map(|x| from.iter().position(|y| *y == x));
    let inversions = (0..4).flat_map(|i| (i + 1..4).map(move |j| (i, j))).filter(|&(i, j)| p[i] > p[j]).count();
    inversions % 2 == 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoubleBond {
    /// One substituent of each end, in the order of the bond's atoms.
    pub refs: [usize; 2],
    pub together: bool,
}

/// Stereochemistry of a graph, by atom and by bond.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stereo {
    pub centers: BTreeMap<usize, Center>,
    pub doubles: BTreeMap<usize, DoubleBond>,
}

/// Neighbours of an atom that can hold a tetrahedral configuration.
pub fn center_neighbours(graph: &Graph, atom: usize) -> Option<[usize; 4]> {
    let node = &graph.nodes[atom];
    if node.labelled {
        return None;
    }
    let adj = &graph.adj[atom];
    let multiple = adj.iter().any(|e| graph.links[e.bond].order > 1);
    let allowed = match (node.z, adj.len(), node.hydrogens) {
        (6 | 14 | 32, 4, 0) | (6 | 14 | 32, 3, 1) => !multiple,
        (5, 4, 0) | (5, 3, 1) => node.charge == -1,
        (7, 4, 0) | (7, 3, 1) => node.charge == 1 && !multiple,
        // Phosphates, sulfoximines; phosphines, sulfoxides and sulfonium with their lone pair
        (15 | 16 | 33 | 34, 4, 0) | (15 | 33, 3, 0 | 1) | (16 | 34, 3, 0) => true,
        // Nitrogen inverts, except where three ring bonds hold it
        (7, 3, 0) => !multiple && node.charge == 0 && held_by_rings(graph, atom),
        _ => false,
    };
    if !allowed {
        return None;
    }
    let mut out = [IMPLICIT; 4];
    for (slot, e) in out.iter_mut().zip(adj) {
        *slot = e.to;
    }
    Some(out)
}

fn held_by_rings(graph: &Graph, atom: usize) -> bool {
    let in_ring = graph.ring_bonds();
    let adj = &graph.adj[atom];
    if adj.iter().all(|e| in_ring[e.bond]) {
        return true;
    }
    // Aziridine
    adj.iter().any(|e| adj.iter().any(|f| e.to < f.to && graph.bond_between(e.to, f.to).is_some()))
}

/// Substituents of both ends of a double bond that could be E or Z.
pub fn double_bond_ends(graph: &Graph, bond: usize, ring_size: Option<usize>) -> Option<[Vec<usize>; 2]> {
    let link = graph.links[bond];
    // Smaller rings only fit the Z form, so there is nothing to specify
    if link.order != 2 || link.a == usize::MAX || ring_size.is_some_and(|n| n < 8) {
        return None;
    }
    let end = |atom: usize| {
        let node = &graph.nodes[atom];
        let subs: Vec<usize> = graph.adj[atom].iter().filter(|e| e.bond != bond).map(|e| e.to).collect();
        let single = graph.adj[atom].iter().filter(|e| e.bond != bond).all(|e| graph.links[e.bond].order == 1);
        let fits = match node.z {
            6 | 14 => subs.len() + usize::from(node.hydrogens) == 2,
            7 => subs.len() + usize::from(node.hydrogens) <= 2,
            _ => false,
        };
        (single && fits && !subs.is_empty() && !node.labelled).then_some(subs)
    };
    Some([end(link.a)?, end(link.b)?])
}

pub fn smallest_ring_sizes(graph: &Graph, rings: &[Vec<usize>]) -> Vec<Option<usize>> {
    let mut sizes = vec![None; graph.links.len()];
    for ring in rings {
        for i in 0..ring.len() {
            if let Some(b) = graph.bond_between(ring[i], ring[(i + 1) % ring.len()]) {
                let best: &mut Option<usize> = &mut sizes[b];
                *best = Some(best.map_or(ring.len(), |n: usize| n.min(ring.len())));
            }
        }
    }
    sizes
}

pub fn points(page: &Page) -> Vec<Point> {
    page.atoms.iter().map(|a| [f64::from(a.x), f64::from(a.y)]).collect()
}

/// What a double bond or an atom leaves open although it could be specified.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Open {
    pub centers: Vec<usize>,
    pub doubles: Vec<usize>,
}

/// Read the configuration that a drawing shows. Equivalent substituents give no configuration.
pub fn perceive(page: &Page, graph: &Graph, rings: &[Vec<usize>]) -> (Stereo, Open) {
    let at = points(page);
    let sizes = smallest_ring_sizes(graph, rings);
    let mut stereo = Stereo::default();
    for atom in 0..graph.len() {
        if let Some(center) = drawn_center(page, graph, &at, atom) {
            stereo.centers.insert(atom, center);
        }
    }
    let mut open = Open::default();
    let mut possible = Vec::new();
    for (bond, b) in page.bonds.iter().enumerate().filter(|(_, b)| b.order == BondOrder::Double) {
        let Some([left, right]) = double_bond_ends(graph, bond, sizes[bond]) else { continue };
        possible.push((bond, [left.clone(), right.clone()]));
        let link = graph.links[bond];
        let wavy = [(link.a, &left), (link.b, &right)].iter().any(|(end, subs)| {
            subs.iter().any(|&s| {
                graph.bond_between(*end, s).is_some_and(|k| page.bonds[k].stereo == BondStereo::UndefinedWavy)
            })
        });
        if b.stereo == BondStereo::UndefinedWavy || wavy {
            continue;
        }
        let refs = [left[0], right[0]];
        if let Some(together) = same_side(&at, link.a, link.b, refs) {
            stereo.doubles.insert(bond, DoubleBond { refs, together });
        }
    }

    // Drop what symmetry makes meaningless, and list what could be specified but is not
    let classes = symmetry_classes(graph, rings, &stereo);
    let distinct = |list: &[usize]| {
        let mut c: Vec<usize> = list.iter().map(|&n| if n == IMPLICIT { IMPLICIT } else { classes[n] }).collect();
        c.sort_unstable();
        c.windows(2).all(|w| w[0] != w[1])
    };
    stereo.doubles.retain(|&bond, _| {
        possible.iter().any(|(b, ends)| *b == bond && ends.iter().all(|e| distinct(e)))
    });
    for (bond, ends) in &possible {
        if !stereo.doubles.contains_key(bond) && ends.iter().all(|e| distinct(e)) {
            open.doubles.push(*bond);
        }
    }
    let in_ring = graph.ring_bonds();
    stereo.centers.retain(|&a, c| {
        distinct(&c.neighbours)
            || c.neighbours.iter().filter(|&&n| n != IMPLICIT).any(|&n| {
                // Equivalent ring neighbours can still differ through another centre of the ring
                graph.bond_between(a, n).is_some_and(|b| in_ring[b])
            }) && equal_only_in_rings(graph, &in_ring, a, c, &classes)
    });
    for a in 0..graph.len() {
        if stereo.centers.contains_key(&a) {
            continue;
        }
        if let Some(n) = center_neighbours(graph, a) {
            if distinct(&n) {
                open.centers.push(a);
            }
        }
    }
    (stereo, open)
}

fn equal_only_in_rings(graph: &Graph, in_ring: &[bool], a: usize, c: &Center, classes: &[usize]) -> bool {
    let real: Vec<usize> = c.neighbours.iter().copied().filter(|&n| n != IMPLICIT).collect();
    if real.len() + 1 < c.neighbours.len() {
        return false;
    }
    real.iter().all(|&n| {
        real.iter().filter(|&&m| m != n && classes[m] == classes[n]).all(|&m| {
            [n, m].iter().all(|&x| graph.bond_between(a, x).is_some_and(|b| in_ring[b]))
        })
    })
}

fn drawn_center(page: &Page, graph: &Graph, at: &[Point], atom: usize) -> Option<Center> {
    let id = page.atoms[atom].id;
    let marked = graph.adj[atom].iter().any(|e| {
        let b = &page.bonds[e.bond];
        // A wedge describes the atom at its narrow end only
        b.a == id && matches!(b.stereo, BondStereo::UpWedge | BondStereo::DownHash)
    });
    if !marked {
        return None;
    }
    let neighbours = center_neighbours(graph, atom)?;
    let mut place = [[0.0f64; 3]; 4];
    for (slot, e) in place.iter_mut().zip(&graph.adj[atom]) {
        let b = &page.bonds[e.bond];
        let height = match b.stereo {
            BondStereo::UndefinedWavy => return None,
            BondStereo::UpWedge if b.a == id => 0.8,
            BondStereo::DownHash if b.a == id => -0.8,
            _ => 0.0,
        };
        let d = [at[e.to][0] - at[atom][0], at[atom][1] - at[e.to][1]]; // Y up
        let length = d[0].hypot(d[1]).max(1e-6);
        *slot = [d[0] / length, d[1] / length, height];
    }
    if neighbours[3] == IMPLICIT {
        for k in 0..3 {
            place[3][k] = -(place[0][k] + place[1][k] + place[2][k]);
        }
    }
    let from_first = |i: usize| std::array::from_fn::<f64, 3, _>(|k| place[i][k] - place[0][k]);
    let (a, b, c) = (from_first(1), from_first(2), from_first(3));
    let volume = a[0] * (b[1] * c[2] - b[2] * c[1])
        + a[1] * (b[2] * c[0] - b[0] * c[2])
        + a[2] * (b[0] * c[1] - b[1] * c[0]);
    (volume.abs() > 0.1).then_some(Center { neighbours, clockwise: volume > 0.0 })
}

/// Draw the given configuration on the current coordinates with wedges, and mark as undefined the
/// double bonds that have none. Returns how many elements could not be drawn.
pub fn draw(page: &mut Page, graph: &Graph, rings: &[Vec<usize>], stereo: &Stereo) -> usize {
    let at = points(page);
    for b in &mut page.bonds {
        if b.order != BondOrder::Double && b.stereo != BondStereo::UndefinedWavy {
            b.stereo = BondStereo::None;
        }
    }
    let mut missing = 0;
    let mut used = vec![false; page.bonds.len()];
    let mut in_ring = vec![0usize; graph.links.len()];
    for ring in rings {
        for i in 0..ring.len() {
            if let Some(b) = graph.bond_between(ring[i], ring[(i + 1) % ring.len()]) {
                in_ring[b] += 1;
            }
        }
    }
    for (&atom, center) in &stereo.centers {
        let mut options: Vec<usize> = (0..graph.adj[atom].len())
            .filter(|&k| {
                let bond = graph.adj[atom][k].bond;
                !used[bond] && page.bonds[bond].order == BondOrder::Single
            })
            .collect();
        // Prefer chain bonds to small groups that are not centres themselves
        options.sort_by_key(|&k| {
            let e = graph.adj[atom][k];
            (in_ring[e.bond], stereo.centers.contains_key(&e.to), graph.adj[e.to].len(), e.to)
        });
        let id = page.atoms[atom].id;
        let drawn = options.into_iter().any(|k| {
            let bond = graph.adj[atom][k].bond;
            let before = page.bonds[bond].clone();
            let b = &mut page.bonds[bond];
            if b.a != id {
                std::mem::swap(&mut b.a, &mut b.b);
            }
            for mark in [BondStereo::UpWedge, BondStereo::DownHash] {
                page.bonds[bond].stereo = mark;
                let shown = drawn_center(page, graph, &at, atom);
                if shown.is_some_and(|c| c.clockwise == center.clockwise_in(&c.neighbours)) {
                    used[bond] = true;
                    return true;
                }
            }
            page.bonds[bond] = before;
            false
        });
        missing += usize::from(!drawn);
    }
    let sizes = smallest_ring_sizes(graph, rings);
    for bond in 0..page.bonds.len() {
        if page.bonds[bond].order != BondOrder::Double {
            continue;
        }
        page.bonds[bond].stereo = BondStereo::None;
        let link = graph.links[bond];
        match stereo.doubles.get(&bond) {
            Some(d) if same_side(&at, link.a, link.b, d.refs) == Some(d.together) => {}
            Some(_) => {
                missing += 1;
                page.bonds[bond].stereo = BondStereo::UndefinedWavy;
            }
            None if double_bond_ends(graph, bond, sizes[bond]).is_some() => {
                page.bonds[bond].stereo = BondStereo::UndefinedWavy;
            }
            None => {}
        }
    }
    // A crossed bond is only needed where the two forms would differ
    let open = perceive(page, graph, rings).1;
    for (bond, b) in page.bonds.iter_mut().enumerate() {
        if b.order == BondOrder::Double && b.stereo == BondStereo::UndefinedWavy && !open.doubles.contains(&bond) {
            b.stereo = BondStereo::None;
        }
    }
    missing
}

// --- CIP priorities -------------------------------------------------------------------------

/// Outcome of a descriptor pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StereoSummary {
    pub assigned: usize,
    /// Drawn stereocentres and double bonds that rules 1 and 2 do not rank.
    pub undetermined: usize,
}

const MAX_TREE: usize = 60_000;
/// Atomic numbers are scaled so that averages over Kekulé forms stay whole.
const SCALE: u32 = 6;

#[derive(Clone, Debug)]
struct Branch {
    atom: usize,
    parent: usize,
    /// Scaled atomic number; 0 for lone pairs and phantom atoms.
    number: u32,
    /// Mass used by rule 2, 0 for duplicates.
    mass: f64,
    /// For a duplicate that closes a ring, the distance of the original atom from the root.
    closes_at: Option<usize>,
    depth: usize,
    leaf: bool,
    /// Children once expanded, highest first for the rule in use.
    children: Option<Vec<usize>>,
    sorted_for: u8,
}

/// Hierarchical digraph seen from one atom (P-92.1.4 of the IUPAC 2013 recommendations).
struct Digraph<'a> {
    graph: &'a Graph,
    /// Mean scaled atomic number of the possible double-bond partners of aromatic atoms.
    delocalized: &'a [Option<u32>],
    tree: Vec<Branch>,
    overflow: bool,
}

impl<'a> Digraph<'a> {
    fn new(graph: &'a Graph, delocalized: &'a [Option<u32>], root: usize) -> Self {
        let mut d = Self { graph, delocalized, tree: Vec::new(), overflow: false };
        d.tree.push(Branch {
            atom: root,
            parent: IMPLICIT,
            number: 0,
            mass: 0.0,
            closes_at: None,
            depth: 0,
            leaf: false,
            children: None,
            sorted_for: 0,
        });
        d
    }

    fn number(&self, atom: usize) -> u32 {
        u32::from(self.graph.nodes[atom].z) * SCALE
    }

    fn mass(&self, atom: usize) -> f64 {
        let node = &self.graph.nodes[atom];
        let Some(el) = crate::elements::lookup_by_z(node.z) else { return 0.0 };
        node.isotope.map_or(el.atomic_weight, |n| isotope_mass(el.symbol, n).unwrap_or(f64::from(n)))
    }

    fn expand(&mut self, at: usize) {
        if self.tree[at].children.is_some() {
            return;
        }
        let mut children = Vec::new();
        if !self.tree[at].leaf && !self.overflow {
            let (atom, parent, depth) = (self.tree[at].atom, self.tree[at].parent, self.tree[at].depth);
            let from = if parent == IMPLICIT { IMPLICIT } else { self.tree[parent].atom };
            let mut push = |tree: &mut Vec<Branch>, number, mass, atom, closes_at, leaf| {
                children.push(tree.len());
                tree.push(Branch {
                    atom,
                    parent: at,
                    number,
                    mass,
                    closes_at,
                    depth: depth + 1,
                    leaf,
                    children: None,
                    sorted_for: 0,
                });
            };
            let graph = self.graph;
            for e in &graph.adj[atom] {
                let order = graph.links[e.bond].order;
                let aromatic = self.delocalized[atom].is_some() && self.delocalized[e.to].is_some();
                if e.to != from {
                    // An atom already on the way to the root closes a ring
                    let mut up = at;
                    let mut closes = None;
                    while up != IMPLICIT {
                        if self.tree[up].atom == e.to {
                            closes = Some(self.tree[up].depth);
                            break;
                        }
                        up = self.tree[up].parent;
                    }
                    let (number, mass) = (self.number(e.to), self.mass(e.to));
                    match closes {
                        Some(d) => push(&mut self.tree, number, 0.0, e.to, Some(d), true),
                        None => push(&mut self.tree, number, mass, e.to, None, false),
                    }
                }
                // Bonds beyond the octet of P, S and similar atoms count as single ones
                if !aromatic && !quadriligant(graph, atom) && !quadriligant(graph, e.to) {
                    let number = self.number(e.to);
                    for _ in 1..order {
                        push(&mut self.tree, number, 0.0, e.to, None, true);
                    }
                }
            }
            if let Some(number) = self.delocalized[atom] {
                push(&mut self.tree, number, 0.0, IMPLICIT, None, true);
            }
            for _ in 0..graph.nodes[atom].hydrogens {
                push(&mut self.tree, SCALE, 1.008, IMPLICIT, None, true);
            }
            self.overflow |= self.tree.len() > MAX_TREE;
        }
        self.tree[at].children = Some(children);
    }

    /// Compare one property of two atoms of the tree under a single rule.
    fn compare_atoms(&self, a: usize, b: usize, rule: u8) -> Ordering {
        let (a, b) = (&self.tree[a], &self.tree[b]);
        match rule {
            1 => a.number.cmp(&b.number),
            2 => match (a.closes_at, b.closes_at) {
                // The duplicate of an atom nearer to the root ranks higher
                (Some(x), Some(y)) => y.cmp(&x),
                _ => Ordering::Equal,
            },
            _ => a.mass.total_cmp(&b.mass),
        }
    }

    /// Children in order of precedence under the rules up to `rule`.
    fn ranked(&mut self, at: usize, rule: u8) -> Vec<usize> {
        self.expand(at);
        let mut list = self.tree[at].children.clone().unwrap_or_default();
        if self.tree[at].sorted_for != rule && list.len() > 1 {
            // Insertion sort, because comparing expands the tree
            for i in 1..list.len() {
                let mut j = i;
                while j > 0 && self.compare(list[j], list[j - 1], rule) == Ordering::Greater {
                    list.swap(j, j - 1);
                    j -= 1;
                }
            }
            self.tree[at].children = Some(list.clone());
        }
        self.tree[at].sorted_for = rule;
        list
    }

    /// Compare two branches with rules 1a, 1b and 2 in turn, each one over the whole tree.
    fn compare(&mut self, a: usize, b: usize, up_to: u8) -> Ordering {
        for rule in 1..=up_to {
            let order = self.compare_by(a, b, rule);
            if order != Ordering::Equal {
                return order;
            }
        }
        Ordering::Equal
    }

    /// Sphere by sphere: the sets of atoms at the same distance, in order of their branches.
    fn compare_by(&mut self, a: usize, b: usize, rule: u8) -> Ordering {
        let first = self.compare_atoms(a, b, rule);
        if first != Ordering::Equal {
            return first;
        }
        let mut sphere = vec![(a, b)];
        while !sphere.is_empty() && !self.overflow {
            let mut next = Vec::new();
            for (a, b) in sphere {
                let (x, y) = (self.ranked(a, rule), self.ranked(b, rule));
                for (&p, &q) in x.iter().zip(&y) {
                    let order = self.compare_atoms(p, q, rule);
                    if order != Ordering::Equal {
                        return order;
                    }
                    next.push((p, q));
                }
                // Missing atoms are phantoms, which rank below everything
                if x.len() != y.len() {
                    return x.len().cmp(&y.len());
                }
            }
            sphere = next;
        }
        Ordering::Equal
    }

    /// The given neighbours of the root from highest to lowest, or `None` if any two tie.
    fn rank(&mut self, neighbours: &[usize]) -> Option<Vec<usize>> {
        self.expand(0);
        let children = self.tree[0].children.clone()?;
        let mut list: Vec<(usize, Option<usize>)> = neighbours
            .iter()
            .map(|&n| {
                let found = children.iter().copied().find(|&c| {
                    let t = &self.tree[c];
                    if n == IMPLICIT { t.atom == IMPLICIT && t.number == SCALE } else { t.atom == n && !t.leaf }
                });
                (n, found)
            })
            .collect();
        let mut tie = false;
        for i in 1..list.len() {
            let mut j = i;
            while j > 0 {
                let order = match (list[j].1, list[j - 1].1) {
                    (Some(a), Some(b)) => self.compare(a, b, 3),
                    // A lone pair ranks lowest
                    (a, b) => a.is_some().cmp(&b.is_some()),
                };
                tie |= order == Ordering::Equal;
                if order != Ordering::Greater {
                    break;
                }
                list.swap(j, j - 1);
                j -= 1;
            }
        }
        (!tie && !self.overflow).then(|| list.into_iter().map(|l| l.0).collect())
    }
}

/// Whether an atom of the third or a later period has four ligands, counting a lone pair.
fn quadriligant(graph: &Graph, atom: usize) -> bool {
    let ligands = graph.adj[atom].len() + usize::from(graph.nodes[atom].hydrogens);
    match graph.nodes[atom].z {
        15 | 33 => ligands == 4,
        16 | 34 => ligands == 4 || ligands == 3,
        _ => false,
    }
}

/// For atoms of aromatic rings, the mean atomic number of the atoms they can be doubly bonded to.
fn delocalized(graph: &Graph, rings: &[Vec<usize>]) -> Vec<Option<u32>> {
    let aromatic = graph.aromatic_bonds(rings);
    let double = |a: usize| graph.adj[a].iter().any(|e| graph.links[e.bond].order == 2 && aromatic[e.bond]);
    (0..graph.len())
        .map(|a| {
            if !double(a) {
                return None;
            }
            let partners: Vec<u32> = graph.adj[a]
                .iter()
                .filter(|e| aromatic[e.bond] && double(e.to))
                .map(|e| u32::from(graph.nodes[e.to].z) * SCALE)
                .collect();
            Some(partners.iter().sum::<u32>() / partners.len() as u32)
        })
        .collect()
}

/// R/S and E/Z by CIP rules 1a, 1b and 2. Elements that need the later rules stay undetermined.
pub fn descriptors(graph: &Graph, rings: &[Vec<usize>], stereo: &Stereo) -> (Descriptors, StereoSummary) {
    let mean = delocalized(graph, rings);
    let mut out = Descriptors::default();
    let mut summary = StereoSummary::default();
    for (&atom, center) in &stereo.centers {
        match Digraph::new(graph, &mean, atom).rank(&center.neighbours) {
            Some(r) => {
                // From the lowest one, the rest run the other way round
                let s = center.clockwise_in(&[r[3], r[0], r[1], r[2]]);
                out.centers.insert(atom, if s { 'S' } else { 'R' });
                summary.assigned += 1;
            }
            None => summary.undetermined += 1,
        }
    }
    for (&bond, double) in &stereo.doubles {
        let link = graph.links[bond];
        let mut higher_is_ref = [true; 2];
        let mut known = true;
        for (k, end) in [link.a, link.b].into_iter().enumerate() {
            let subs: Vec<usize> = graph.adj[end].iter().filter(|e| e.bond != bond).map(|e| e.to).collect();
            if subs.len() < 2 {
                continue; // the other side is a hydrogen or a lone pair
            }
            match Digraph::new(graph, &mean, end).rank(&subs) {
                Some(r) => higher_is_ref[k] = r[0] == double.refs[k],
                None => known = false,
            }
        }
        if known {
            let together = double.together == (higher_is_ref[0] == higher_is_ref[1]);
            out.doubles.insert(bond, if together { 'Z' } else { 'E' });
            summary.assigned += 1;
        } else {
            summary.undetermined += 1;
        }
    }
    (out, summary)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Descriptors {
    pub centers: BTreeMap<usize, char>,
    pub doubles: BTreeMap<usize, char>,
}

/// Write the descriptors of what is drawn on the page.
pub fn label_page(page: &mut Page) -> StereoSummary {
    let graph = Graph::new(page);
    let rings = graph.rings();
    let (stereo, _) = perceive(page, &graph, &rings);
    let (found, summary) = descriptors(&graph, &rings, &stereo);
    for (i, atom) in page.atoms.iter_mut().enumerate() {
        atom.stereo_descriptor = found.centers.get(&i).map(|c| format!("({c})"));
    }
    for (i, bond) in page.bonds.iter_mut().enumerate() {
        bond.stereo_descriptor = found.doubles.get(&i).map(|c| format!("({c})"));
    }
    summary
}

/// Give the molecules in `page` fresh coordinates around `center` and draw their configuration.
/// Returns how many stereo elements could not be drawn.
pub fn arrange(page: &mut Page, stereo: &Stereo, center: [f32; 2], bond_length: f32) -> usize {
    let graph = Graph::new(page);
    let rings = graph.rings();
    let at = coordinates(&graph, &rings, &stereo.doubles);
    for (a, p) in page.atoms.iter_mut().zip(at) {
        a.x = center[0] + p[0] as f32 * bond_length;
        a.y = center[1] + p[1] as f32 * bond_length;
        a.z = 0.0;
    }
    draw(page, &graph, &rings, stereo)
}

/// Redraw molecules with ideal geometry, one by one, keeping their configuration, their center
/// and, as far as possible, their orientation. Returns how many elements could not be drawn.
fn redraw(page: &mut Page, bond_length: f32) -> usize {
    let graph = Graph::new(page);
    let rings = graph.rings();
    let (stereo, _) = perceive(page, &graph, &rings);
    let old = points(page);
    let new = coordinates(&graph, &rings, &stereo.doubles);
    for part in graph.components() {
        let n = part.len() as f64;
        let mean = |at: &[Point], k: usize| part.iter().map(|&i| at[i][k]).sum::<f64>() / n;
        let (ox, oy) = (mean(&old, 0), mean(&old, 1));
        let (nx, ny) = (mean(&new, 0), mean(&new, 1));
        // Best rotation for the drawing as it is and for its mirror image
        let fit = |mirror: f64| {
            let (mut cos, mut sin) = (0.0, 0.0);
            for &i in &part {
                let (x, y) = ((new[i][0] - nx) * mirror, new[i][1] - ny);
                let (u, v) = (old[i][0] - ox, old[i][1] - oy);
                cos += x * u + y * v;
                sin += x * v - y * u;
            }
            (cos.hypot(sin), sin.atan2(cos), mirror)
        };
        let (plain, mirrored) = (fit(1.0), fit(-1.0));
        let (_, turn, mirror) = if mirrored.0 > plain.0 * 1.02 { mirrored } else { plain };
        // Keep bonds on multiples of 15 degrees
        let step = std::f64::consts::PI / 12.0;
        let (s, c) = ((turn / step).round() * step).sin_cos();
        for &i in &part {
            let (x, y) = ((new[i][0] - nx) * mirror, new[i][1] - ny);
            let atom = &mut page.atoms[i];
            atom.x = (ox + (x * c - y * s) * f64::from(bond_length)) as f32;
            atom.y = (oy + (x * s + y * c) * f64::from(bond_length)) as f32;
            atom.z = 0.0;
        }
    }
    draw(page, &graph, &rings, &stereo)
}

/// Configuration of the drawn centres by atom identifier, to restore it after an edit that adds
/// or removes hydrogens. `None` stands for an implicit hydrogen or a lone pair.
pub struct Snapshot(Vec<(u64, [Option<u64>; 4], bool)>);

pub fn snapshot(page: &Page) -> Snapshot {
    let graph = Graph::new(page);
    let at = points(page);
    let id = |i: usize| (i != IMPLICIT).then(|| graph.nodes[i].id);
    let centers = (0..graph.len()).filter_map(|a| {
        let c = drawn_center(page, &graph, &at, a)?;
        Some((graph.nodes[a].id, c.neighbours.map(id), c.clockwise))
    });
    Snapshot(centers.collect())
}

/// Swap the wedges and hashes of the centres that an edit has inverted. A wedge next to three
/// drawn bonds and the same wedge next to four can show opposite configurations.
pub fn restore(page: &mut Page, before: &Snapshot) {
    let graph = Graph::new(page);
    let at = points(page);
    let place: HashMap<u64, usize> = graph.nodes.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
    for (id, old, clockwise) in &before.0 {
        let Some(now) = place.get(id).and_then(|&a| drawn_center(page, &graph, &at, a)) else { continue };
        let known = old.map(|n| n.and_then(|n| place.get(&n).copied()));
        // The neighbour that appeared or disappeared takes the one free place
        let mut fresh = now.neighbours.iter().filter(|&&n| !known.contains(&Some(n)));
        let (first, second) = (fresh.next(), fresh.next());
        if second.is_some() || known.iter().filter(|k| k.is_none()).count() > 1 {
            continue;
        }
        let order = known.map(|k| k.or(first.copied()).unwrap_or(IMPLICIT));
        if now.clockwise_in(&order) != *clockwise {
            for b in page.bonds.iter_mut().filter(|b| b.a == *id) {
                b.stereo = b.stereo.turned_over();
            }
        }
    }
}

/// Clean the drawing. Whole molecules are redrawn; a selection of part of one is only relaxed.
/// Returns how many stereo elements could not be drawn.
pub fn clean(page: &mut Page, bond_length: f32, selected: &HashSet<u64>) -> usize {
    let whole = connected_fragments(page).iter().all(|f| {
        let inside = f.iter().filter(|id| selected.contains(id)).count();
        inside == 0 || inside == f.len()
    });
    if !whole {
        clean_structure(page, bond_length, selected);
        return 0;
    }
    let taken = |id: u64| selected.is_empty() || selected.contains(&id);
    let mut part = Page::new("");
    part.atoms = page.atoms.iter().filter(|a| taken(a.id)).cloned().collect();
    part.bonds = page.bonds.iter().filter(|b| taken(b.a) && taken(b.b)).cloned().collect();
    let missing = redraw(&mut part, bond_length);
    for atom in part.atoms {
        if let Some(a) = page.find_atom_mut(atom.id) {
            *a = atom;
        }
    }
    for bond in part.bonds {
        if let Some(b) = page.find_bond_mut(bond.id) {
            *b = bond;
        }
    }
    missing
}
