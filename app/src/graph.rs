//! Molecular graph, separate from the drawing: indexed atoms, adjacency, integer bond orders,
//! hydrogens and rings. Built once per operation from a `Page`.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::aromaticity::kekule_double_bonds;
use crate::chemistry::hydrogens_for;
use crate::elements::lookup_element;
use crate::model::{BondOrder, Page};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub to: usize,
    pub bond: usize,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: u64,
    /// Atomic number, or 0 for an unknown symbol.
    pub z: u8,
    pub isotope: Option<u16>,
    pub charge: i8,
    pub hydrogens: u8,
    /// Free text replaces the element, so the atom is not chemically defined.
    pub labelled: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    /// 1, 2 or 3, with aromatic bonds in a Kekulé form.
    pub order: u8,
}

/// Atoms and bonds have the same positions as in the page they come from.
#[derive(Clone, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub adj: Vec<Vec<Edge>>,
}

impl Graph {
    pub fn new(page: &Page) -> Self {
        let index: HashMap<u64, usize> = page.atoms.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
        let doubles = kekule_double_bonds(page, None);
        let mut adj = vec![Vec::new(); page.atoms.len()];
        let mut sums = vec![0i32; page.atoms.len()];
        let mut links = Vec::with_capacity(page.bonds.len());
        for (bond, b) in page.bonds.iter().enumerate() {
            let order = match b.order {
                BondOrder::Aromatic if doubles.contains(&b.id) => 2,
                BondOrder::Double => 2,
                BondOrder::Triple => 3,
                _ => 1,
            };
            // A bond to a missing atom keeps its place in the list but joins nothing
            let (Some(&i), Some(&j)) = (index.get(&b.a), index.get(&b.b)) else {
                links.push(Link { a: usize::MAX, b: usize::MAX, order });
                continue;
            };
            links.push(Link { a: i, b: j, order });
            adj[i].push(Edge { to: j, bond });
            adj[j].push(Edge { to: i, bond });
            let used = match b.order {
                BondOrder::Aromatic => i32::from(order),
                other => other.valence_contribution() as i32,
            };
            sums[i] += used;
            sums[j] += used;
        }
        let nodes = page
            .atoms
            .iter()
            .zip(&sums)
            .map(|(a, &sum)| Node {
                id: a.id,
                z: lookup_element(&a.element).map_or(0, |e| e.z),
                isotope: a.isotope,
                charge: a.charge,
                hydrogens: hydrogens_for(a, sum),
                labelled: a.custom_label.is_some(),
            })
            .collect();
        Self { nodes, links, adj }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn bond_between(&self, a: usize, b: usize) -> Option<usize> {
        self.adj[a].iter().find(|e| e.to == b).map(|e| e.bond)
    }

    /// Connected components, each in breadth-first order.
    pub fn components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.len()];
        let mut out = Vec::new();
        for start in 0..self.len() {
            if seen[start] {
                continue;
            }
            seen[start] = true;
            let mut part = vec![start];
            let mut next = 0;
            while next < part.len() {
                for e in &self.adj[part[next]] {
                    if !seen[e.to] {
                        seen[e.to] = true;
                        part.push(e.to);
                    }
                }
                next += 1;
            }
            out.push(part);
        }
        out
    }

    /// Whether each bond belongs to some ring (is not a bridge).
    pub fn ring_bonds(&self) -> Vec<bool> {
        let n = self.len();
        let mut in_ring = vec![false; self.links.len()];
        let mut order = vec![usize::MAX; n];
        let mut low = vec![usize::MAX; n];
        let mut time = 0;
        for root in 0..n {
            if order[root] != usize::MAX {
                continue;
            }
            // Iterative depth-first search: (atom, bond it was reached by, next neighbour)
            let mut stack = vec![(root, usize::MAX, 0)];
            order[root] = time;
            low[root] = time;
            time += 1;
            while let Some((u, via, k)) = stack.last_mut() {
                let (u, via) = (*u, *via);
                if let Some(e) = self.adj[u].get(*k) {
                    *k += 1;
                    if e.bond == via {
                        continue;
                    }
                    if order[e.to] == usize::MAX {
                        order[e.to] = time;
                        low[e.to] = time;
                        time += 1;
                        stack.push((e.to, e.bond, 0));
                    } else {
                        in_ring[e.bond] = true;
                        low[u] = low[u].min(order[e.to]);
                    }
                } else {
                    stack.pop();
                    if let Some(&(p, _, _)) = stack.last() {
                        low[p] = low[p].min(low[u]);
                        in_ring[via] = low[u] <= order[p];
                    }
                }
            }
        }
        in_ring
    }

    /// Smallest set of smallest rings: a minimum cycle basis chosen among Horton's candidates.
    /// Each ring lists its atoms in order.
    pub fn rings(&self) -> Vec<Vec<usize>> {
        let in_ring = self.ring_bonds();
        let mut seen = vec![false; self.len()];
        let mut out = Vec::new();
        for start in 0..self.len() {
            if seen[start] || !self.adj[start].iter().any(|e| in_ring[e.bond]) {
                continue;
            }
            // Atoms joined through ring bonds form an independent system
            seen[start] = true;
            let mut system = vec![start];
            let mut next = 0;
            while next < system.len() {
                for e in self.adj[system[next]].iter().filter(|e| in_ring[e.bond]) {
                    if !seen[e.to] {
                        seen[e.to] = true;
                        system.push(e.to);
                    }
                }
                next += 1;
            }
            self.system_rings(&system, &in_ring, &mut out);
        }
        out
    }

    fn system_rings(&self, system: &[usize], in_ring: &[bool], out: &mut Vec<Vec<usize>>) {
        let mut bonds: Vec<usize> =
            system.iter().flat_map(|&u| self.adj[u].iter().map(|e| e.bond)).filter(|&b| in_ring[b]).collect();
        bonds.sort_unstable();
        bonds.dedup();
        let wanted = bonds.len() + 1 - system.len();
        let column: HashMap<usize, usize> = bonds.iter().enumerate().map(|(i, &b)| (b, i)).collect();

        let mut candidates: Vec<Vec<usize>> = Vec::new();
        let mut known: HashSet<Vec<usize>> = HashSet::new();
        for &root in system {
            let mut parent: HashMap<usize, usize> = HashMap::from([(root, usize::MAX)]);
            let mut queue = VecDeque::from([root]);
            while let Some(u) = queue.pop_front() {
                for e in self.adj[u].iter().filter(|e| in_ring[e.bond]) {
                    parent.entry(e.to).or_insert_with(|| {
                        queue.push_back(e.to);
                        u
                    });
                }
            }
            let path = |mut v: usize| {
                let mut p = vec![v];
                while parent[&v] != usize::MAX {
                    v = parent[&v];
                    p.push(v);
                }
                p
            };
            for &b in &bonds {
                let Link { a: x, b: y, .. } = self.links[b];
                if parent[&x] == y || parent[&y] == x {
                    continue;
                }
                let (mut left, right) = (path(x), path(y));
                // The two paths may only share the root
                if left.iter().filter(|v| right.contains(v)).count() != 1 {
                    continue;
                }
                left.reverse();
                left.extend(&right[..right.len() - 1]);
                let mut key = left.clone();
                key.sort_unstable();
                if known.insert(key) {
                    candidates.push(left);
                }
            }
        }
        candidates.sort_by_key(Vec::len);

        // Keep the shortest candidates that are independent, by elimination modulo 2
        let words = bonds.len().div_ceil(64);
        let mut basis: Vec<(usize, Vec<u64>)> = Vec::new();
        for ring in candidates {
            if basis.len() == wanted {
                break;
            }
            let mut row = vec![0u64; words];
            for (i, &u) in ring.iter().enumerate() {
                let bond = self.bond_between(u, ring[(i + 1) % ring.len()]).expect("ring atoms are bonded");
                let c = column[&bond];
                row[c / 64] |= 1 << (c % 64);
            }
            for (pivot, other) in &basis {
                if row[pivot / 64] >> (pivot % 64) & 1 == 1 {
                    row.iter_mut().zip(other).for_each(|(r, o)| *r ^= o);
                }
            }
            if let Some(w) = row.iter().position(|w| *w != 0) {
                basis.push((w * 64 + row[w].trailing_zeros() as usize, row));
                out.push(ring);
            }
        }
    }

    /// Bonds that are aromatic by electron count, whatever way the structure is drawn.
    ///
    /// A ring, or a set of up to six fused rings, is aromatic when all its atoms are sp2-like and
    /// their pi electrons add up to 4n + 2. Bonds inside a fused set do not count for that set.
    /// This is the usual SMILES model; the rules are in DESIGN.md.
    pub fn aromatic_bonds(&self, rings: &[Vec<usize>]) -> Vec<bool> {
        let in_ring = self.ring_bonds();
        let electrons: Vec<Option<u32>> = (0..self.len()).map(|i| self.pi_electrons(i, &in_ring)).collect();
        let candidates: Vec<Vec<usize>> = rings
            .iter()
            .filter(|r| r.iter().all(|&a| electrons[a].is_some()))
            .map(|r| {
                (0..r.len())
                    .filter_map(|i| self.bond_between(r[i], r[(i + 1) % r.len()]))
                    .collect()
            })
            .collect();
        let shares = |a: &[usize], b: &[usize]| a.iter().any(|x| b.contains(x));
        let neighbours: Vec<Vec<usize>> = (0..candidates.len())
            .map(|i| {
                (0..candidates.len()).filter(|&j| j != i && shares(&candidates[i], &candidates[j])).collect()
            })
            .collect();

        let mut aromatic = vec![false; self.links.len()];
        let mut done = vec![false; candidates.len()];
        // Sets of fused rings, by size, each grown from its lowest ring
        let mut sets: Vec<Vec<usize>> = (0..candidates.len()).map(|i| vec![i]).collect();
        for _ in 0..MAX_FUSED {
            let mut found = Vec::new();
            for set in &sets {
                let mut count: HashMap<usize, u32> = HashMap::new();
                for &r in set {
                    for &b in &candidates[r] {
                        *count.entry(b).or_insert(0) += 1;
                    }
                }
                let outline: Vec<usize> = count.iter().filter(|(_, n)| **n == 1).map(|(b, _)| *b).collect();
                let atoms: HashSet<usize> =
                    outline.iter().flat_map(|&b| [self.links[b].a, self.links[b].b]).collect();
                let total: u32 = atoms.iter().filter_map(|&a| electrons[a]).sum();
                if total >= 2 && (total - 2).is_multiple_of(4) {
                    found.extend(outline);
                    set.iter().for_each(|&r| done[r] = true);
                }
            }
            for b in found {
                aromatic[b] = true;
            }
            let mut larger: HashSet<Vec<usize>> = HashSet::new();
            for set in &sets {
                for &r in set {
                    for &n in neighbours[r].iter().filter(|n| !set.contains(n)) {
                        let mut bigger = set.clone();
                        bigger.push(n);
                        bigger.sort_unstable();
                        // Nothing to gain once every ring of the set is aromatic
                        if bigger.iter().any(|&r| !done[r]) {
                            larger.insert(bigger);
                        }
                    }
                }
                if larger.len() > MAX_SETS {
                    return aromatic;
                }
            }
            sets = larger.into_iter().collect();
            sets.sort_unstable();
        }
        aromatic
    }

    /// Electrons an atom gives to a ring pi system, or `None` when it cannot take part.
    fn pi_electrons(&self, atom: usize, in_ring: &[bool]) -> Option<u32> {
        let node = &self.nodes[atom];
        if node.labelled || !self.adj[atom].iter().any(|e| in_ring[e.bond]) {
            return None;
        }
        let multiple: Vec<&Edge> = self.adj[atom].iter().filter(|e| self.links[e.bond].order > 1).collect();
        let degree = self.adj[atom].len() + usize::from(node.hydrogens);
        match multiple.as_slice() {
            [] => match (node.z, node.charge) {
                (7 | 15, 0) if degree == 3 => Some(2),
                (7 | 15, -1) if degree == 2 => Some(2),
                (8 | 16 | 34 | 52, 0) if degree == 2 => Some(2),
                (6, -1) if degree == 3 => Some(2),
                (6, 1) if degree == 3 => Some(0),
                (5, 0) if degree == 3 => Some(0),
                _ => None,
            },
            [e] if self.links[e.bond].order == 2 && degree <= 3 => {
                if in_ring[e.bond] {
                    matches!(node.z, 6 | 7 | 8 | 15 | 16 | 34 | 52).then_some(1)
                } else {
                    // C=O and similar bonds draw the pi electron out of the ring
                    let other = self.nodes[e.to].z;
                    (node.z == 6 && matches!(other, 7 | 8 | 16)).then_some(0)
                }
            }
            _ => None,
        }
    }
}

const MAX_FUSED: usize = 6;
const MAX_SETS: usize = 3000;

/// Rings of a page as lists of atom IDs.
pub fn find_rings(page: &Page) -> Vec<Vec<u64>> {
    if page.bonds.is_empty() {
        return Vec::new();
    }
    let graph = Graph::new(page);
    graph.rings().into_iter().map(|r| r.into_iter().map(|i| graph.nodes[i].id).collect()).collect()
}
