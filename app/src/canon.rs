//! Canonical atom order and SMILES.
//!
//! Atoms are split into classes by refining local invariants (including relative stereochemistry)
//! until nothing changes. Remaining ties are broken one by one, choosing the atom that leads to
//! the smallest description of the graph.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::graph::Graph;
use crate::stereo::{Center, DoubleBond, Stereo, IMPLICIT};

type Key = (usize, Vec<(u8, usize)>, Vec<u8>);

struct Refiner<'a> {
    graph: &'a Graph,
    stereo: &'a Stereo,
    /// 1, 2, 3 or 4 for aromatic.
    kind: Vec<u8>,
    /// Double bonds with configuration at each atom.
    doubles_at: HashMap<usize, Vec<usize>>,
}

impl<'a> Refiner<'a> {
    fn new(graph: &'a Graph, stereo: &'a Stereo, aromatic: &[bool]) -> Self {
        let kind = graph.links.iter().zip(aromatic).map(|(l, a)| if *a { 4 } else { l.order }).collect();
        let mut doubles_at: HashMap<usize, Vec<usize>> = HashMap::new();
        for &b in stereo.doubles.keys() {
            doubles_at.entry(graph.links[b].a).or_default().push(b);
            doubles_at.entry(graph.links[b].b).or_default().push(b);
        }
        Self { graph, stereo, kind, doubles_at }
    }

    fn start(&self, part: &[usize], map_numbers: &[Option<u32>], ring_bonds: &[bool]) -> Vec<usize> {
        let keys: Vec<_> = part
            .iter()
            .map(|&a| {
                let n = &self.graph.nodes[a];
                let adj = &self.graph.adj[a];
                let rings = adj.iter().filter(|e| ring_bonds[e.bond]).count();
                (adj.len(), rings, n.z, n.isotope, n.charge, n.hydrogens, n.labelled, map_numbers[a])
            })
            .collect();
        let mut color = vec![0; self.graph.len()];
        rank_into(part, &keys, &mut color);
        color
    }

    /// Handedness of a centre relative to the classes of its neighbours, once they all differ.
    fn center_code(&self, c: &Center, color: &[usize]) -> u8 {
        let class = |n: usize| if n == IMPLICIT { 0 } else { color[n] + 1 };
        let mut order = c.neighbours;
        order.sort_by_key(|&n| class(n));
        if order.windows(2).any(|w| class(w[0]) == class(w[1])) {
            return 0;
        }
        1 + u8::from(c.clockwise_in(&order))
    }

    fn double_code(&self, bond: usize, d: &DoubleBond, color: &[usize]) -> u8 {
        let link = self.graph.links[bond];
        let mut together = d.together;
        for (end, r) in [(link.a, d.refs[0]), (link.b, d.refs[1])] {
            let other = self.graph.adj[end].iter().find(|e| e.bond != bond && e.to != r);
            if let Some(e) = other {
                if color[e.to] == color[r] {
                    return 0;
                }
                together ^= color[e.to] < color[r];
            }
        }
        1 + u8::from(together)
    }

    fn key(&self, a: usize, color: &[usize]) -> Key {
        let mut around: Vec<(u8, usize)> =
            self.graph.adj[a].iter().map(|e| (self.kind[e.bond], color[e.to])).collect();
        around.sort_unstable();
        let mut codes = Vec::new();
        if let Some(c) = self.stereo.centers.get(&a) {
            codes.push(self.center_code(c, color));
        }
        if let Some(list) = self.doubles_at.get(&a) {
            let mut d: Vec<u8> =
                list.iter().map(|b| self.double_code(*b, &self.stereo.doubles[b], color)).collect();
            d.sort_unstable();
            codes.extend(d);
        }
        (color[a], around, codes)
    }

    /// Split classes until they are stable. Returns a description of the resulting partition.
    fn refine(&self, part: &[usize], color: &mut [usize]) -> Vec<Key> {
        let mut classes = count_classes(part, color);
        loop {
            let keys: Vec<Key> = part.iter().map(|&a| self.key(a, color)).collect();
            rank_into(part, &keys, color);
            let now = count_classes(part, color);
            if now == classes {
                let mut description = keys;
                description.sort_unstable();
                return description;
            }
            classes = now;
        }
    }

    fn break_ties(&self, part: &[usize], color: &mut Vec<usize>) {
        loop {
            let mut members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
            for &a in part {
                members.entry(color[a]).or_default().push(a);
            }
            let Some(tied) = members.into_values().find(|m| m.len() > 1) else {
                return;
            };
            let mut best: Option<(Vec<Key>, Vec<usize>)> = None;
            for &a in &tied {
                let mut trial = color.clone();
                for &b in tied.iter().filter(|&&b| b != a) {
                    trial[b] += 1;
                }
                let description = self.refine(part, &mut trial);
                if best.as_ref().is_none_or(|(d, _)| description < *d) {
                    best = Some((description, trial));
                }
            }
            if let Some((_, chosen)) = best {
                *color = chosen;
            }
        }
    }
}

/// Give each atom the number of atoms with a smaller key.
fn rank_into<K: Ord>(part: &[usize], keys: &[K], color: &mut [usize]) {
    let mut order: Vec<usize> = (0..part.len()).collect();
    order.sort_by(|&i, &j| keys[i].cmp(&keys[j]));
    let mut rank = 0;
    for (place, &i) in order.iter().enumerate() {
        if place > 0 && keys[i] != keys[order[place - 1]] {
            rank = place;
        }
        color[part[i]] = rank;
    }
}

fn count_classes(part: &[usize], color: &[usize]) -> usize {
    part.iter().map(|&a| color[a]).collect::<HashSet<_>>().len()
}

/// Class of every atom. Atoms share a class when nothing in the structure tells them apart.
pub fn symmetry_classes(graph: &Graph, rings: &[Vec<usize>], stereo: &Stereo) -> Vec<usize> {
    let aromatic = graph.aromatic_bonds(rings);
    let refiner = Refiner::new(graph, stereo, &aromatic);
    let all: Vec<usize> = (0..graph.len()).collect();
    let mut color = refiner.start(&all, &vec![None; graph.len()], &graph.ring_bonds());
    refiner.refine(&all, &mut color);
    color
}

/// Canonical SMILES of the given atoms. The result does not depend on the order in which the
/// structure was drawn.
pub fn smiles(graph: &Graph, scope: &[bool], map_numbers: &[Option<u32>], stereo: &Stereo) -> String {
    let (mut graph, mut scope, mut stereo) = (cut(graph, scope), scope.to_vec(), stereo.clone());
    fold_hydrogens(&mut graph, &mut scope, map_numbers, &mut stereo);
    let graph = &graph;
    let rings = graph.rings();
    let aromatic = graph.aromatic_bonds(&rings);
    let ring_bonds = graph.ring_bonds();
    stereo.centers.retain(|&a, c| {
        scope[a] && c.neighbours.iter().all(|&n| n == IMPLICIT || scope[n])
    });
    stereo.doubles.retain(|&b, d| {
        scope[graph.links[b].a] && scope[graph.links[b].b] && d.refs.iter().all(|&r| scope[r])
    });

    let mut parts: Vec<String> = graph
        .components()
        .into_iter()
        .filter(|p| scope[p[0]])
        .map(|part| {
            let write = |stereo: &Stereo| {
                let refiner = Refiner::new(graph, stereo, &aromatic);
                let mut color = refiner.start(&part, map_numbers, &ring_bonds);
                refiner.refine(&part, &mut color);
                let first = color.clone();
                refiner.break_ties(&part, &mut color);
                (Writer { graph, aromatic: &aromatic, map_numbers, stereo, color: &color }.write(&part), first)
            };
            let mut kept = stereo.clone();
            let (mut text, classes) = write(&kept);
            // A centre with equivalent neighbours only counts if inverting it gives another molecule
            let doubtful: Vec<usize> = part
                .iter()
                .copied()
                .filter(|a| {
                    kept.centers.get(a).is_some_and(|c| {
                        let mut k = c.neighbours.map(|n| if n == IMPLICIT { IMPLICIT } else { classes[n] });
                        k.sort_unstable();
                        k.windows(2).any(|w| w[0] == w[1])
                    })
                })
                .collect();
            for a in doubtful {
                let mut inverted = kept.clone();
                if let Some(c) = inverted.centers.get_mut(&a) {
                    c.clockwise = !c.clockwise;
                }
                if write(&inverted).0 == text {
                    kept.centers.remove(&a);
                    text = write(&kept).0;
                }
            }
            text
        })
        .collect();
    parts.sort_unstable();
    parts.join(".")
}

/// Count drawn hydrogen atoms as hydrogens of their neighbour, so that a structure has the same
/// SMILES with and without them. Those that define an E/Z bond on their own stay.
fn fold_hydrogens(graph: &mut Graph, scope: &mut [bool], map_numbers: &[Option<u32>], stereo: &mut Stereo) {
    for h in 0..graph.len() {
        let node = &graph.nodes[h];
        let plain = node.z == 1 && node.isotope.is_none() && node.charge == 0 && !node.labelled;
        let &[edge] = graph.adj[h].as_slice() else { continue };
        let heavy = edge.to;
        if !scope[h] || !plain || node.hydrogens > 0 || map_numbers[h].is_some() || graph.links[edge.bond].order != 1 {
            continue;
        }
        if graph.nodes[heavy].z <= 1 || graph.nodes[heavy].labelled {
            continue;
        }
        // Describe the double bonds of the neighbour by its other substituent
        let doubles: Vec<usize> =
            graph.adj[heavy].iter().map(|e| e.bond).filter(|b| stereo.doubles.contains_key(b)).collect();
        let other = graph.adj[heavy].iter().find(|e| e.to != h && !doubles.contains(&e.bond)).map(|e| e.to);
        if !doubles.is_empty() && other.is_none() {
            continue;
        }
        for (_, d) in stereo.doubles.iter_mut().filter(|(b, _)| doubles.contains(b)) {
            if let (Some(r), Some(other)) = (d.refs.iter_mut().find(|r| **r == h), other) {
                *r = other;
                d.together = !d.together;
            }
        }
        if let Some(c) = stereo.centers.get_mut(&heavy) {
            if c.neighbours.contains(&IMPLICIT) {
                stereo.centers.remove(&heavy);
            } else {
                c.neighbours = c.neighbours.map(|n| if n == h { IMPLICIT } else { n });
            }
        }
        graph.nodes[heavy].hydrogens += 1;
        graph.adj[heavy].retain(|e| e.to != h);
        graph.adj[h].clear();
        scope[h] = false;
    }
}

/// The same graph without the bonds that leave the scope.
fn cut(graph: &Graph, scope: &[bool]) -> Graph {
    let mut out = graph.clone();
    for (a, list) in out.adj.iter_mut().enumerate() {
        list.retain(|e| scope[a] && scope[e.to]);
    }
    out
}

struct Writer<'a> {
    graph: &'a Graph,
    aromatic: &'a [bool],
    map_numbers: &'a [Option<u32>],
    stereo: &'a Stereo,
    color: &'a [usize],
}

/// One entry of the output, in writing order.
struct Step {
    atom: usize,
    from: Option<(usize, usize)>,
    /// Bonds that close a ring here, then those that open one: (bond, other atom, opens).
    closures: Vec<(usize, usize, bool)>,
    children: Vec<(usize, usize)>,
}

impl Writer<'_> {
    fn write(&self, part: &[usize]) -> String {
        let Some(&root) = part.iter().min_by_key(|&&a| self.color[a]) else {
            return String::new();
        };
        let steps = self.walk(root);
        let place: HashMap<usize, usize> = steps.iter().enumerate().map(|(i, s)| (s.atom, i)).collect();
        let slashes = self.slashes(&place);

        let mut out = String::new();
        let mut digits: Vec<Option<usize>> = Vec::new();
        // Work list: an atom to write, or text between branches
        enum Item {
            Atom(usize),
            Text(&'static str),
        }
        let mut stack = vec![Item::Atom(0)];
        while let Some(item) = stack.pop() {
            let i = match item {
                Item::Text(t) => {
                    out.push_str(t);
                    continue;
                }
                Item::Atom(i) => i,
            };
            let step = &steps[i];
            if let Some((_, bond)) = step.from {
                out.push_str(self.bond(bond, &slashes));
            }
            out.push_str(&self.atom(step));
            for &(bond, _, opens) in &step.closures {
                let slot = if opens {
                    out.push_str(self.bond(bond, &slashes));
                    let free = digits.iter().position(Option::is_none).unwrap_or_else(|| {
                        digits.push(None);
                        digits.len() - 1
                    });
                    digits[free] = Some(bond);
                    free
                } else {
                    let open = digits.iter().position(|d| *d == Some(bond)).unwrap_or(0);
                    digits[open] = None;
                    open
                };
                if slot + 1 >= 10 {
                    out.push('%');
                }
                out.push_str(&(slot + 1).to_string());
            }
            for (k, &(child, _)) in step.children.iter().enumerate().rev() {
                let last = k + 1 == step.children.len();
                if !last {
                    stack.push(Item::Text(")"));
                }
                stack.push(Item::Atom(place[&child]));
                if !last {
                    stack.push(Item::Text("("));
                }
            }
        }
        out
    }

    /// Depth-first walk in canonical order.
    fn walk(&self, root: usize) -> Vec<Step> {
        let sorted = |a: usize| {
            let mut list = self.graph.adj[a].clone();
            list.sort_by_key(|e| self.color[e.to]);
            list
        };
        let mut place: HashMap<usize, usize> = HashMap::from([(root, 0)]);
        let mut steps = vec![Step { atom: root, from: None, closures: Vec::new(), children: Vec::new() }];
        let mut stack = vec![(0usize, sorted(root), 0usize)];
        let mut opened: Vec<Vec<(usize, usize)>> = vec![Vec::new()];
        while let Some((step, list, k)) = stack.last_mut() {
            let step = *step;
            let Some(e) = list.get(*k).copied() else {
                stack.pop();
                continue;
            };
            *k += 1;
            if steps[step].from.is_some_and(|(_, b)| b == e.bond) {
                continue;
            }
            match place.get(&e.to) {
                None => {
                    place.insert(e.to, steps.len());
                    steps[step].children.push((e.to, e.bond));
                    steps.push(Step {
                        atom: e.to,
                        from: Some((steps[step].atom, e.bond)),
                        closures: Vec::new(),
                        children: Vec::new(),
                    });
                    opened.push(Vec::new());
                    stack.push((steps.len() - 1, sorted(e.to), 0));
                }
                // Seen from the later atom only
                Some(&p) if p < step => {
                    steps[step].closures.push((e.bond, e.to, false));
                    opened[p].push((e.bond, steps[step].atom));
                }
                Some(_) => {}
            }
        }
        for (step, mut opens) in steps.iter_mut().zip(opened) {
            opens.sort_by_key(|(_, other)| self.color[*other]);
            step.closures.extend(opens.into_iter().map(|(b, other)| (b, other, true)));
        }
        steps
    }

    /// For each single bond next to an E/Z double bond, whether it is written `/`.
    fn slashes(&self, place: &HashMap<usize, usize>) -> HashMap<usize, bool> {
        // Whether the bond is written starting from its atom `a`
        let from_a = |bond: usize| place[&self.graph.links[bond].a] < place[&self.graph.links[bond].b];
        // "above" is the side of the substituent as seen from the double bond
        let to_mark = |bond: usize, end: usize, above: bool| {
            let end_first = (self.graph.links[bond].a == end) == from_a(bond);
            above == end_first
        };
        let mut marks: HashMap<usize, bool> = HashMap::new();
        let mut order: Vec<usize> =
            self.stereo.doubles.keys().copied().filter(|b| place.contains_key(&self.graph.links[*b].a)).collect();
        let position = |b: &usize| {
            let l = self.graph.links[*b];
            let (p, q) = (place[&l.a], place[&l.b]);
            (p.min(q), p.max(q))
        };
        order.sort_by_key(position);
        let mut waiting = order;
        while !waiting.is_empty() {
            // Continue from a bond that already has a mark, so conjugated chains stay consistent
            let touches = |b: &usize| {
                let l = self.graph.links[*b];
                [l.a, l.b].iter().any(|&x| self.graph.adj[x].iter().any(|e| marks.contains_key(&e.bond)))
            };
            let next = waiting.iter().position(touches).unwrap_or(0);
            let double = waiting.remove(next);
            let link = self.graph.links[double];
            let wanted = &self.stereo.doubles[&double];
            // Side of the reference substituent of each end
            let mut above: [Option<bool>; 2] = [None, None];
            let ends = [(link.a, wanted.refs[0]), (link.b, wanted.refs[1])];
            for (k, &(end, reference)) in ends.iter().enumerate() {
                for e in self.graph.adj[end].iter().filter(|e| e.bond != double) {
                    if let Some(&mark) = marks.get(&e.bond) {
                        let side = to_mark(e.bond, end, mark);
                        above[k] = Some(side == (e.to == reference));
                    }
                }
            }
            if above == [None, None] {
                // Free choice: the first bond written becomes '/'
                let k = usize::from(place[&link.b] < place[&link.a]);
                let (end, reference) = ends[k];
                let e = self.first_written(end, double, place);
                above[k] = Some(to_mark(e.0, end, true) == (e.1 == reference));
            }
            let first = above[0].or(above[1].map(|b| b == wanted.together)).unwrap_or(true);
            let sides = [first, first == wanted.together];
            for (k, &(end, reference)) in ends.iter().enumerate() {
                let written = self.first_written(end, double, place).0;
                for e in self.graph.adj[end].iter().filter(|e| e.bond != double) {
                    let shared = [self.graph.links[e.bond].a, self.graph.links[e.bond].b].iter().any(|&x| {
                        self.graph.adj[x].iter().any(|f| f.bond != double && self.stereo.doubles.contains_key(&f.bond))
                    });
                    if shared || e.bond == written {
                        let side = sides[k] == (e.to == reference);
                        marks.entry(e.bond).or_insert_with(|| to_mark(e.bond, end, side));
                    }
                }
            }
        }
        marks
    }

    /// The single bond of a double-bond end that is written first, and its other atom.
    fn first_written(&self, end: usize, double: usize, place: &HashMap<usize, usize>) -> (usize, usize) {
        self.graph.adj[end]
            .iter()
            .filter(|e| e.bond != double)
            .map(|e| (e.bond, e.to))
            .min_by_key(|(_, to)| place[to])
            .unwrap_or((double, end))
    }

    fn bond(&self, bond: usize, slashes: &HashMap<usize, bool>) -> &'static str {
        if self.aromatic[bond] {
            // Only next to an exocyclic double bond with configuration
            return slashes.get(&bond).map_or("", |up| if *up { "/" } else { "\\" });
        }
        let link = self.graph.links[bond];
        match link.order {
            2 => "=",
            3 => "#",
            _ => match slashes.get(&bond) {
                Some(true) => "/",
                Some(false) => "\\",
                None if self.is_aromatic(link.a) && self.is_aromatic(link.b) => "-",
                None => "",
            },
        }
    }

    fn is_aromatic(&self, atom: usize) -> bool {
        self.graph.adj[atom].iter().any(|e| self.aromatic[e.bond])
    }

    fn atom(&self, step: &Step) -> String {
        let a = step.atom;
        let node = &self.graph.nodes[a];
        let aromatic = self.is_aromatic(a);
        let element = crate::elements::lookup_by_z(node.z).map_or("*", |e| e.symbol);
        let symbol = if aromatic { element.to_ascii_lowercase() } else { element.to_string() };

        let chirality = self.stereo.centers.get(&a).map(|c| {
            let mut order: Vec<usize> = step.from.iter().map(|f| f.0).collect();
            if c.neighbours.contains(&IMPLICIT) {
                order.push(IMPLICIT);
            }
            order.extend(step.closures.iter().map(|c| c.1));
            order.extend(step.children.iter().map(|c| c.0));
            let order: [usize; 4] = order.try_into().unwrap_or(c.neighbours);
            if c.clockwise_in(&order) { "@@" } else { "@" }
        });
        let plain = node.charge == 0 && node.isotope.is_none() && self.map_numbers[a].is_none() && chirality.is_none();
        if plain && self.assumed_hydrogens(a, aromatic) == Some(node.hydrogens) {
            return symbol;
        }
        let mut out = String::from("[");
        if let Some(n) = node.isotope {
            out.push_str(&n.to_string());
        }
        out.push_str(&symbol);
        out.push_str(chirality.unwrap_or(""));
        match node.hydrogens {
            0 => {}
            1 => out.push('H'),
            n => out.push_str(&format!("H{n}")),
        }
        match node.charge {
            0 => {}
            1 => out.push('+'),
            -1 => out.push('-'),
            c => out.push_str(&format!("{c:+}")),
        }
        if let Some(n) = self.map_numbers[a] {
            out.push_str(&format!(":{n}"));
        }
        out.push(']');
        out
    }

    /// Hydrogens a reader assumes for an atom written without brackets.
    /// `None` when the element always needs brackets.
    fn assumed_hydrogens(&self, a: usize, aromatic: bool) -> Option<u8> {
        let valences: &[u8] = match self.graph.nodes[a].z {
            5 => &[3],
            6 => &[4],
            7 | 15 => &[3, 5],
            8 => &[2],
            16 => &[2, 4, 6],
            9 | 17 | 35 | 53 => &[1],
            _ => return None,
        };
        let bonds = &self.graph.adj[a];
        if aromatic {
            if self.graph.nodes[a].z != 6 {
                return Some(0);
            }
            // One valence goes to the pi system
            let sigma: u8 =
                bonds.iter().map(|e| if self.aromatic[e.bond] { 1 } else { self.graph.links[e.bond].order }).sum();
            return Some(3u8.saturating_sub(sigma));
        }
        let used: u8 = bonds.iter().map(|e| self.graph.links[e.bond].order).sum();
        Some(valences.iter().find(|v| **v >= used).map_or(0, |v| v - used))
    }
}
