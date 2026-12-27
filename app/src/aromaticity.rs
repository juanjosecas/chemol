//! Kekulé assignment for aromatic bonds, solved over the whole fused system at once.
//!
//! Each aromatic atom that can take a double bond is a vertex, and a Kekulé form is a matching.
//! The matching covers as many atoms as possible, serving carbons and atoms with a declared
//! hydrogen count first. A leftover nitrogen is then pyrrole-like and carries the hydrogen.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::chemistry::{charged_valences, implicit_hydrogens, is_ring_aromatic};
use crate::graph::find_rings;
use crate::model::{Atom, BondOrder, Page};

const NONE: usize = usize::MAX;

/// IDs of the aromatic bonds that are double in the chosen Kekulé form.
/// With `seed`, only the aromatic system that contains that atom is solved.
pub fn kekule_double_bonds(page: &Page, seed: Option<u64>) -> HashSet<u64> {
    let mut aromatic: HashMap<u64, Vec<(u64, u64)>> = HashMap::new();
    for b in page.bonds.iter().filter(|b| b.order == BondOrder::Aromatic) {
        aromatic.entry(b.a).or_default().push((b.b, b.id));
        aromatic.entry(b.b).or_default().push((b.a, b.id));
    }

    let scope: HashSet<u64> = match seed {
        None => aromatic.keys().copied().collect(),
        Some(s) if aromatic.contains_key(&s) => {
            let mut seen = HashSet::from([s]);
            let mut stack = vec![s];
            while let Some(u) = stack.pop() {
                for &(v, _) in &aromatic[&u] {
                    if seen.insert(v) {
                        stack.push(v);
                    }
                }
            }
            seen
        }
        Some(_) => return HashSet::new(),
    };

    // Bond-order sum with every aromatic bond counted as single
    let mut sigma: HashMap<u64, i32> = HashMap::new();
    for b in &page.bonds {
        let order = match b.order {
            BondOrder::Aromatic => 1,
            other => other.valence_contribution() as i32,
        };
        for id in [b.a, b.b] {
            if scope.contains(&id) {
                *sigma.entry(id).or_insert(0) += order;
            }
        }
    }

    let vertices: Vec<&Atom> = page
        .atoms
        .iter()
        .filter(|a| scope.contains(&a.id) && accepts_double_bond(a, sigma[&a.id]))
        .collect();
    let index: HashMap<u64, usize> = vertices.iter().enumerate().map(|(i, a)| (a.id, i)).collect();
    let adj: Vec<Vec<usize>> = vertices
        .iter()
        .map(|a| aromatic[&a.id].iter().filter_map(|(v, _)| index.get(v).copied()).collect())
        .collect();
    let required: Vec<bool> = vertices
        .iter()
        .map(|a| a.element == "C" || a.explicit_h.is_some())
        .collect();

    let mate = Matching::solve(&adj, &required);
    page.bonds
        .iter()
        .filter(|b| b.order == BondOrder::Aromatic)
        .filter(|b| match (index.get(&b.a), index.get(&b.b)) {
            (Some(&i), Some(&j)) => mate[i] == j,
            _ => false,
        })
        .map(|b| b.id)
        .collect()
}

/// Whether an atom with this sigma-bond sum has a free valence for one double bond.
fn accepts_double_bond(atom: &Atom, sigma: i32) -> bool {
    let used = sigma + atom.explicit_h.unwrap_or(0) as i32 + atom.radical.electron_count() as i32;
    if let Some(v) = atom.explicit_valence {
        return v as i32 > used;
    }
    charged_valences(atom)
        .into_iter()
        .find(|&v| v >= used)
        .is_some_and(|v| v > used)
}

/// Maximum matching in a general graph (Edmonds' blossom algorithm).
struct Matching<'a> {
    adj: &'a [Vec<usize>],
    required: &'a [bool],
    mate: Vec<usize>,
    parent: Vec<usize>,
    base: Vec<usize>,
}

impl<'a> Matching<'a> {
    fn solve(adj: &'a [Vec<usize>], required: &'a [bool]) -> Vec<usize> {
        let n = adj.len();
        let mut m = Self {
            adj,
            required,
            mate: vec![NONE; n],
            parent: vec![NONE; n],
            base: (0..n).collect(),
        };
        for pass in [true, false] {
            for (root, &is_required) in required.iter().enumerate() {
                if is_required == pass && m.mate[root] == NONE {
                    m.grow_from(root);
                }
            }
        }
        m.mate
    }

    fn lowest_common_base(&self, mut a: usize, mut b: usize) -> usize {
        let mut seen = vec![false; self.adj.len()];
        loop {
            a = self.base[a];
            seen[a] = true;
            if self.mate[a] == NONE {
                break;
            }
            a = self.parent[self.mate[a]];
        }
        loop {
            b = self.base[b];
            if seen[b] {
                return b;
            }
            b = self.parent[self.mate[b]];
        }
    }

    fn mark_path(&mut self, mut v: usize, base: usize, mut child: usize, blossom: &mut [bool]) {
        while self.base[v] != base {
            blossom[self.base[v]] = true;
            blossom[self.base[self.mate[v]]] = true;
            self.parent[v] = child;
            child = self.mate[v];
            v = self.parent[self.mate[v]];
        }
    }

    /// Match `root`, extending the matching or, for a required root, displacing an optional atom.
    fn grow_from(&mut self, root: usize) {
        let n = self.adj.len();
        self.parent.fill(NONE);
        self.base = (0..n).collect();
        let mut outer = vec![false; n];
        outer[root] = true;
        let mut queue = VecDeque::from([root]);

        while let Some(v) = queue.pop_front() {
            for k in 0..self.adj[v].len() {
                let to = self.adj[v][k];
                if self.base[v] == self.base[to] || self.mate[v] == to {
                    continue;
                }
                if to == root || (self.mate[to] != NONE && self.parent[self.mate[to]] != NONE) {
                    let base = self.lowest_common_base(v, to);
                    let mut blossom = vec![false; n];
                    self.mark_path(v, base, to, &mut blossom);
                    self.mark_path(to, base, v, &mut blossom);
                    for i in 0..n {
                        if blossom[self.base[i]] {
                            self.base[i] = base;
                            if !outer[i] {
                                outer[i] = true;
                                queue.push_back(i);
                            }
                        }
                    }
                } else if self.parent[to] == NONE {
                    self.parent[to] = v;
                    if self.mate[to] == NONE {
                        self.flip_path(to);
                        return;
                    }
                    outer[self.mate[to]] = true;
                    queue.push_back(self.mate[to]);
                }
            }
        }

        if self.required[root] {
            let displaced = (0..n).find(|&i| i != root && outer[i] && !self.required[i]);
            if let Some(w) = displaced {
                let partner = self.mate[w];
                self.mate[w] = NONE;
                self.flip_path(partner);
            }
        }
    }

    fn flip_path(&mut self, mut v: usize) {
        while v != NONE {
            let pv = self.parent[v];
            let next = self.mate[pv];
            self.mate[v] = pv;
            self.mate[pv] = v;
            v = next;
        }
    }
}

/// Show aromatic rings with aromatic bonds, or restore an alternating Kekulé form.
/// Returns the number of bonds changed.
pub fn set_aromaticity(page: &mut Page, show_aromatic: bool) -> usize {
    if !show_aromatic {
        let doubles = kekule_double_bonds(page, None);
        let mut changed = 0;
        for b in page.bonds.iter_mut().filter(|b| b.order == BondOrder::Aromatic) {
            b.order = if doubles.contains(&b.id) { BondOrder::Double } else { BondOrder::Single };
            changed += 1;
        }
        return changed;
    }

    let rings = find_rings(page);
    let hydrogens: HashMap<u64, u8> =
        page.atoms.iter().map(|a| (a.id, implicit_hydrogens(page, a))).collect();
    let mut changed = 0;
    // Converting one ring can reveal that a ring fused to it is aromatic too
    loop {
        let before = changed;
        for ring in &rings {
            if !is_ring_aromatic(page, ring) {
                continue;
            }
            for (i, &a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                for bd in page.bonds.iter_mut() {
                    if ((bd.a == a && bd.b == b) || (bd.a == b && bd.b == a))
                        && bd.order != BondOrder::Aromatic
                    {
                        bd.order = BondOrder::Aromatic;
                        changed += 1;
                    }
                }
            }
            // Keep each hydrogen on its own heteroatom (N-H of imidazole, for example)
            for id in ring {
                if let Some(a) = page.find_atom_mut(*id) {
                    if a.element != "C" && a.custom_label.is_none() && a.explicit_valence.is_none() {
                        a.explicit_h = Some(hydrogens[id]);
                    }
                }
            }
        }
        if changed == before {
            return changed;
        }
    }
}
