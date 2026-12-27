//! 2D coordinates for a molecular graph.
//!
//! Ring systems are built from regular polygons and placed as rigid pieces. Chains grow from them
//! at ideal angles, honouring E/Z. Overlaps are then removed by turning parts around single bonds.
//! Lengths are in bond lengths and Y points down, as on the canvas.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_6, PI, TAU};

use crate::graph::Graph;
use crate::stereo::DoubleBond;

pub type Point = [f64; 2];

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}

fn polar(angle: f64, length: f64) -> Point {
    [angle.cos() * length, angle.sin() * length]
}

fn angle(v: Point) -> f64 {
    v[1].atan2(v[0])
}

fn dist(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn rotate(v: Point, by: f64) -> Point {
    let (s, c) = by.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

/// Mirror `p` on the line through `a` and `b`.
fn reflect(p: Point, a: Point, b: Point) -> Point {
    let d = sub(b, a);
    let v = sub(p, a);
    let t = (v[0] * d[0] + v[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-12);
    let foot = add(a, [d[0] * t, d[1] * t]);
    [2.0 * foot[0] - p[0], 2.0 * foot[1] - p[1]]
}

fn mean(points: impl Iterator<Item = Point>) -> Point {
    let (mut sum, mut n) = ([0.0, 0.0], 0.0);
    for p in points {
        sum = add(sum, p);
        n += 1.0;
    }
    [sum[0] / f64::max(n, 1.0), sum[1] / f64::max(n, 1.0)]
}

/// Middle and width of the largest free angle around a point.
fn largest_gap(mut taken: Vec<f64>) -> (f64, f64) {
    taken.iter_mut().for_each(|a| *a = a.rem_euclid(TAU));
    taken.sort_by(f64::total_cmp);
    let mut best = (0.0, 0.0);
    for (i, &from) in taken.iter().enumerate() {
        let to = taken.get(i + 1).copied().unwrap_or(taken[0] + TAU);
        if to - from > best.1 + 1e-6 {
            best = ((from + to) * 0.5, to - from);
        }
    }
    best
}

/// Whether the drawn double bond has its reference substituents on the required sides.
/// `None` when a substituent lies along the bond.
pub fn same_side(at: &[Point], a: usize, b: usize, refs: [usize; 2]) -> Option<bool> {
    let axis = sub(at[b], at[a]);
    let length = axis[0].hypot(axis[1]);
    let side = |r: usize, from: usize| {
        let v = sub(at[r], at[from]);
        let s = cross(axis, v) / (length * v[0].hypot(v[1])).max(1e-9);
        (s.abs() > 0.08).then_some(s > 0.0)
    };
    Some(side(refs[0], a)? == side(refs[1], b)?)
}

/// Ring atoms next to a double bond, the bond, and whether those atoms go on the same side.
type RingDouble = ([usize; 2], usize, bool);
/// Two atoms, the distance wanted between them, and how stiff it is.
type Pair = (usize, usize, f64, f64);

struct Layout<'a> {
    graph: &'a Graph,
    doubles: &'a BTreeMap<usize, DoubleBond>,
    at: Vec<Point>,
    placed: Vec<bool>,
    /// Ring system of each atom.
    system: Vec<Option<usize>>,
    /// Coordinates of each ring system in its own frame.
    pieces: Vec<HashMap<usize, Point>>,
    ring_bond: Vec<bool>,
}

/// Coordinates for every atom. Separate molecules are set side by side, centered on the origin.
pub fn coordinates(graph: &Graph, rings: &[Vec<usize>], doubles: &BTreeMap<usize, DoubleBond>) -> Vec<Point> {
    let mut l = Layout {
        graph,
        doubles,
        at: vec![[0.0, 0.0]; graph.len()],
        placed: vec![false; graph.len()],
        system: vec![None; graph.len()],
        pieces: Vec::new(),
        ring_bond: graph.ring_bonds(),
    };
    l.build_ring_systems(rings);

    let mut x = 0.0;
    for part in graph.components() {
        l.place_component(&part);
        // Before looking for overlaps, because labels are wider than tall
        l.orient(&part);
        l.resolve_overlaps(&part);
        let bound = |axis: usize, f: fn(f64, f64) -> f64, start: f64| {
            part.iter().map(|&i| l.at[i][axis]).fold(start, f)
        };
        let (left, right) = (bound(0, f64::min, f64::MAX), bound(0, f64::max, f64::MIN));
        let middle = (bound(1, f64::min, f64::MAX) + bound(1, f64::max, f64::MIN)) * 0.5;
        for &i in &part {
            l.at[i] = [l.at[i][0] - left + x, l.at[i][1] - middle];
        }
        x += right - left + 2.0;
    }
    let shift = (x - 2.0) * 0.5;
    l.at.iter_mut().for_each(|p| p[0] -= shift);
    l.at
}

impl Layout<'_> {
    fn build_ring_systems(&mut self, rings: &[Vec<usize>]) {
        let mut left: Vec<&Vec<usize>> = rings.iter().collect();
        while let Some(first) = left.pop() {
            let mut group = vec![first];
            let mut atoms: HashSet<usize> = first.iter().copied().collect();
            while let Some(i) = left.iter().position(|r| r.iter().any(|a| atoms.contains(a))) {
                let ring = left.remove(i);
                atoms.extend(ring);
                group.push(ring);
            }
            let piece = self.ring_system(&group);
            for &a in piece.keys() {
                self.system[a] = Some(self.pieces.len());
            }
            self.pieces.push(piece);
        }
    }

    /// Draw fused, spiro and bridged rings together.
    fn ring_system(&self, group: &[&Vec<usize>]) -> HashMap<usize, Point> {
        let shared = |a: &[usize], b: &[usize]| a.iter().filter(|x| b.contains(x)).count();
        let fused = |r: &[usize]| group.iter().filter(|o| ***o != *r && shared(r, o) >= 2).count();
        let first = (0..group.len())
            .max_by_key(|&i| (fused(group[i]), group[i].len().min(8), std::cmp::Reverse(i)))
            .unwrap_or(0);

        let ring = group[first];
        let n = ring.len();
        let radius = 0.5 / (PI / n as f64).sin();
        // A corner on top, except for shapes that stand better on an edge
        let start = if n.is_multiple_of(4) { -FRAC_PI_2 + PI / n as f64 } else { -FRAC_PI_2 };
        let mut at: HashMap<usize, Point> = ring
            .iter()
            .enumerate()
            .map(|(i, &a)| (a, polar(start + TAU * i as f64 / n as f64, radius)))
            .collect();

        let mut strained = false;
        let mut left: Vec<usize> = (0..group.len()).filter(|&i| i != first).collect();
        while !left.is_empty() {
            // Rings that share just one edge keep their regular shape, so they go first
            let rank = |i: usize| match group[i].iter().filter(|a| at.contains_key(a)).count() {
                0 => 9,
                2 => 0,
                1 => 2,
                _ => 1,
            };
            let k = (0..left.len()).min_by_key(|&k| rank(left[k])).expect("some ring is left");
            let ring = group[left.remove(k)];
            strained |= add_ring(ring, &mut at);
        }

        let turns = self.ring_double_bonds(group);
        if strained || turns.iter().any(|t| !t.2) {
            at = self.settle(group, &turns, at);
        }
        at
    }

    /// Double bonds with configuration in rings of eight or more atoms: the ring atoms next to
    /// them, the bond, and whether those atoms go on the same side.
    fn ring_double_bonds(&self, group: &[&Vec<usize>]) -> Vec<RingDouble> {
        let mut out = Vec::new();
        for (&bond, wanted) in self.doubles.iter().filter(|(b, _)| self.ring_bond[**b]) {
            let link = self.graph.links[bond];
            let holds = |r: &&&Vec<usize>| r.contains(&link.a) && r.contains(&link.b);
            let Some(ring) = group.iter().filter(holds).min_by_key(|r| r.len()) else { continue };
            let n = ring.len();
            let beside = |a: usize, not: usize| {
                let j = ring.iter().position(|&x| x == a).unwrap_or(0);
                let (p, q) = (ring[(j + n - 1) % n], ring[(j + 1) % n]);
                if p == not { q } else { p }
            };
            let next = [beside(link.a, link.b), beside(link.b, link.a)];
            let swapped = (wanted.refs[0] != next[0]) != (wanted.refs[1] != next[1]);
            out.push((next, bond, wanted.together != swapped));
        }
        out
    }

    /// Shape a system that regular polygons cannot represent. Tries the given drawing first and
    /// then others grown from scattered atoms, and keeps the one with the least strain.
    fn settle(&self, group: &[&Vec<usize>], turns: &[RingDouble], at: HashMap<usize, Point>) -> HashMap<usize, Point> {
        let mut atoms: Vec<usize> = at.keys().copied().collect();
        atoms.sort_unstable();
        let n = atoms.len();
        let index: HashMap<usize, usize> = atoms.iter().enumerate().map(|(i, a)| (*a, i)).collect();

        // Wanted distances: (distance, stiffness)
        let mut wanted: BTreeMap<(usize, usize), (f64, f64)> = BTreeMap::new();
        let mut bonds = Vec::new();
        for (i, &a) in atoms.iter().enumerate() {
            for e in self.graph.adj[a].iter().filter(|e| self.ring_bond[e.bond]) {
                if let Some(&j) = index.get(&e.to).filter(|j| **j > i) {
                    wanted.insert((i, j), (1.0, 0.25));
                    bonds.push((i, j));
                }
            }
        }
        let key = |a: usize, b: usize| {
            let (i, j) = (index[&a], index[&b]);
            (i.min(j), i.max(j))
        };
        // Across each ring angle, taken from the smallest ring that has it
        let mut by_size: Vec<&&Vec<usize>> = group.iter().collect();
        by_size.sort_by_key(|r| r.len());
        for ring in by_size {
            let m = ring.len();
            for i in 0..m {
                let angle = (PI - TAU / m as f64).min(TAU / 3.0);
                wanted
                    .entry(key(ring[i], ring[(i + 2) % m]))
                    .or_insert((2.0 * (angle * 0.5).sin(), if m > 8 { 0.05 } else { 0.08 }));
            }
        }
        for (ends, _, together) in turns {
            wanted.insert(key(ends[0], ends[1]), (if *together { 2.0 } else { 2.65 }, 0.1));
        }
        let wanted: Vec<Pair> = wanted.into_iter().map(|(k, w)| (k.0, k.1, w.0, w.1)).collect();
        let steps = self.steps_between(&atoms, &index);

        let strain = |p: &[[f64; 3]]| {
            let flat = |i: usize| [p[i][0], p[i][1]];
            let mut total = 0.0;
            for &(i, j, want, stiffness) in &wanted {
                total += stiffness * 20.0 * (dist(flat(i), flat(j)) - want).powi(2);
            }
            for i in 0..n {
                for j in i + 1..n {
                    let d = dist(flat(i), flat(j));
                    if d < 0.75 {
                        total += 2.0 + 4.0 * (0.75 - d);
                    }
                }
            }
            for (k, &(a, b)) in bonds.iter().enumerate() {
                for &(c, d) in &bonds[k + 1..] {
                    if a != c && a != d && b != c && b != d && crossing(flat(a), flat(b), flat(c), flat(d)) {
                        total += 3.0;
                    }
                }
            }
            // Nothing belongs inside a large ring
            for ring in group.iter().filter(|r| r.len() > 8) {
                let outline: Vec<Point> = ring.iter().map(|a| flat(index[a])).collect();
                let inside = atoms.iter().filter(|a| !ring.contains(a) && contains(&outline, flat(index[a])));
                total += 1.5 * inside.count() as f64;
                // An atom turned inwards leaves its substituents inside
                let m = ring.len();
                let turn = |i: usize| {
                    let (a, b, c) = (outline[(i + m - 1) % m], outline[i], outline[(i + 1) % m]);
                    cross(sub(b, a), sub(c, b))
                };
                let area: f64 = (0..m).map(|i| cross(outline[i], outline[(i + 1) % m])).sum();
                let crowded =
                    (0..m).filter(|&i| self.graph.adj[ring[i]].len() > 2 && turn(i) * area.signum() < -0.1);
                total += crowded.count() as f64;
            }
            for (ends, bond, together) in turns {
                let link = self.graph.links[*bond];
                let four = [link.a, link.b, ends[0], ends[1]].map(|a| flat(index[&a]));
                if same_side(&four, 0, 1, [2, 3]) != Some(*together) {
                    total += 20.0;
                }
            }
            total
        };

        let mut best: Option<(f64, Vec<[f64; 3]>)> = None;
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut random = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as f64 / (1u64 << 31) as f64 - 0.5
        };
        let tries = if n > 80 { 4 } else { 24 };
        for attempt in 0..tries {
            let given = attempt < 4;
            let mut p: Vec<[f64; 3]> = if given {
                atoms.iter().map(|a| [at[a][0], at[a][1], 0.0]).collect()
            } else {
                let size = 2.0 * (n as f64).sqrt();
                (0..n).map(|_| [random() * size, random() * size, random() * size]).collect()
            };
            if !given {
                // Spread out by the number of bonds between atoms, flattening little by little
                for step in 0..250 {
                    spread(&mut p, step as f64 / 250.0, &steps);
                }
            }
            // An E bond in a ring needs one of its atoms turned inwards
            for (ends, bond, together) in turns {
                let link = self.graph.links[*bond];
                let four = [link.a, link.b, ends[0], ends[1]].map(|a| index[&a]);
                let flat = four.map(|i| [p[i][0], p[i][1]]);
                if same_side(&flat, 0, 1, [2, 3]) != Some(*together) {
                    let k = usize::from(random() > 0.0);
                    let turned = reflect(flat[k], flat[1 - k], flat[2 + k]);
                    p[four[k]] = [turned[0], turned[1], 0.0];
                }
            }
            for step in 0..500 {
                tighten(&mut p, &wanted, if step < 350 { 0.1 } else { 0.03 });
            }
            let total = strain(&p);
            if best.as_ref().is_none_or(|b| total < b.0 - 0.05) {
                best = Some((total, p));
            }
            if best.as_ref().is_some_and(|b| b.0 < 0.5) {
                break;
            }
        }
        match best {
            Some((_, p)) => atoms.iter().zip(p).map(|(a, q)| (*a, [q[0], q[1]])).collect(),
            None => at,
        }
    }

    /// Number of bonds between every two atoms of a ring system, row by row.
    fn steps_between(&self, atoms: &[usize], index: &HashMap<usize, usize>) -> Vec<f64> {
        let n = atoms.len();
        let mut steps = vec![1.0; n * n];
        for (i, &a) in atoms.iter().enumerate() {
            let mut seen = HashSet::from([a]);
            let mut queue = VecDeque::from([(a, 0u32)]);
            while let Some((x, d)) = queue.pop_front() {
                steps[i * n + index[&x]] = f64::from(d.max(1));
                for e in &self.graph.adj[x] {
                    if index.contains_key(&e.to) && seen.insert(e.to) {
                        queue.push_back((e.to, d + 1));
                    }
                }
            }
        }
        steps
    }

    /// Set a ring system down with `atom` at `position` and its free side towards `towards`.
    fn drop_piece(&mut self, atom: usize, position: Point, towards: f64, queue: &mut VecDeque<usize>) {
        let Some(system) = self.system[atom] else {
            self.at[atom] = position;
            self.placed[atom] = true;
            queue.push_back(atom);
            return;
        };
        let piece = &self.pieces[system];
        let origin = piece[&atom];
        let inner: Vec<f64> = self.graph.adj[atom]
            .iter()
            .filter(|e| piece.contains_key(&e.to) && self.ring_bond[e.bond])
            .map(|e| angle(sub(piece[&e.to], origin)))
            .collect();
        let others = self.graph.adj[atom].len() - inner.len();
        let (middle, width) = largest_gap(inner);
        // With several substituents, the first one takes the first place in the gap
        let free = middle + width * (1.0 / (others.max(1) + 1) as f64 - 0.5);
        let turn = towards - free;
        let mut atoms: Vec<usize> = piece.keys().copied().collect();
        atoms.sort_unstable();
        for a in atoms {
            self.at[a] = add(position, rotate(sub(self.pieces[system][&a], origin), turn));
            self.placed[a] = true;
            queue.push_back(a);
        }
    }

    /// Atoms reached from `from` without going back through `via`.
    fn branch(&self, from: usize, via: usize) -> Vec<usize> {
        let mut seen = HashSet::from([from, via]);
        let mut list = vec![from];
        let mut next = 0;
        while next < list.len() {
            for e in &self.graph.adj[list[next]] {
                if seen.insert(e.to) {
                    list.push(e.to);
                }
            }
            next += 1;
        }
        list
    }

    fn farthest(&self, from: usize) -> usize {
        let mut seen = HashSet::from([from]);
        let mut list = vec![from];
        let mut next = 0;
        while next < list.len() {
            list.extend(self.graph.adj[list[next]].iter().map(|e| e.to).filter(|&t| seen.insert(t)));
            next += 1;
        }
        list[list.len() - 1]
    }

    fn place_component(&mut self, part: &[usize]) {
        let largest = part.iter().filter_map(|&a| self.system[a].map(|s| (self.pieces[s].len(), a)));
        let root = match largest.max_by_key(|&(size, a)| (size, std::cmp::Reverse(a))) {
            Some((_, a)) => a,
            None => self.farthest(self.farthest(part[0])),
        };
        let mut queue = VecDeque::new();
        if let Some(s) = self.system[root] {
            let mut atoms: Vec<(usize, Point)> = self.pieces[s].iter().map(|(a, p)| (*a, *p)).collect();
            atoms.sort_unstable_by_key(|a| a.0);
            for (a, p) in atoms {
                self.at[a] = p;
                self.placed[a] = true;
                queue.push_back(a);
            }
        } else {
            self.placed[root] = true;
            queue.push_back(root);
        }
        while let Some(a) = queue.pop_front() {
            self.place_neighbours(a, &mut queue);
        }
    }

    fn is_linear(&self, a: usize) -> bool {
        let orders = self.graph.adj[a].iter().map(|e| self.graph.links[e.bond].order);
        let (triple, double) = orders.fold((0, 0), |(t, d), o| (t + usize::from(o == 3), d + usize::from(o == 2)));
        self.graph.adj[a].len() == 2 && (triple == 1 || double == 2)
    }

    fn place_neighbours(&mut self, a: usize, queue: &mut VecDeque<usize>) {
        let (done, mut todo): (Vec<usize>, Vec<usize>) =
            self.graph.adj[a].iter().map(|e| e.to).partition(|&n| self.placed[n]);
        if todo.is_empty() {
            return;
        }
        let sizes: HashMap<usize, usize> = todo.iter().map(|&n| (n, self.branch(n, a).len())).collect();
        todo.sort_by_key(|n| (std::cmp::Reverse(sizes[n]), *n));
        let here = self.at[a];
        let k = todo.len();
        let slots: Vec<f64> = match done.as_slice() {
            [] => match k {
                1 => vec![-FRAC_PI_6],
                2 if self.is_linear(a) => vec![0.0, PI],
                2 => vec![FRAC_PI_6, PI - FRAC_PI_6],
                3 => vec![FRAC_PI_6, PI - FRAC_PI_6, -FRAC_PI_2],
                _ => (0..k).map(|i| TAU * i as f64 / k as f64).collect(),
            },
            [parent] => {
                let back = angle(sub(self.at[*parent], here));
                match k {
                    1 if self.is_linear(a) => vec![back + PI],
                    1 | 2 => {
                        let turn = self.zigzag_turn(*parent, a, todo[0]);
                        let both = [back + turn, back - turn];
                        both[..k].to_vec()
                    }
                    3 => vec![back + PI, back + FRAC_PI_2, back - FRAC_PI_2],
                    _ => (1..=k).map(|i| back + TAU * i as f64 / (k + 1) as f64).collect(),
                }
            }
            _ => {
                let taken = done.iter().map(|&n| angle(sub(self.at[n], here))).collect();
                let (middle, width) = largest_gap(taken);
                (1..=k).map(|i| middle + width * (i as f64 / (k + 1) as f64 - 0.5)).collect()
            }
        };
        for (n, slot) in todo.into_iter().zip(slots) {
            self.drop_piece(n, add(here, polar(slot, 1.0)), slot + PI, queue);
        }
    }

    /// Signed angle from the parent to the first child of `a`: 120° to the side that keeps the
    /// chain extended, or to the side that E/Z requires.
    fn zigzag_turn(&self, parent: usize, a: usize, child: usize) -> f64 {
        let third = TAU / 3.0;
        let axis = sub(self.at[a], self.at[parent]);
        let side = |n: usize| cross(axis, sub(self.at[n], self.at[parent]));
        // Turning by +120° from the way back puts the child on the negative side of the axis
        let towards = |positive: bool| if positive { -third } else { third };
        let bond = self.graph.bond_between(parent, a);
        if let Some((link, wanted)) = bond.and_then(|b| Some((self.graph.links[b], self.doubles.get(&b)?))) {
            let [near, far] = if link.a == parent { wanted.refs } else { [wanted.refs[1], wanted.refs[0]] };
            if self.placed[near] {
                let same = wanted.together == (child == far);
                return towards((side(near) > 0.0) == same);
            }
        }
        let main = self.graph.adj[parent].iter().map(|e| e.to).filter(|&n| n != a && self.placed[n]);
        match main.max_by_key(|&n| (self.branch(n, parent).len(), std::cmp::Reverse(n))) {
            Some(n) => towards(side(n) <= 0.0),
            None => third,
        }
    }

    fn has_label(&self, a: usize) -> bool {
        self.graph.nodes[a].z != 6 || self.graph.adj[a].len() == 1
    }

    /// How bad the drawing is: atoms too close, bonds that cross or run over atoms, broken E/Z.
    fn cost(&self, part: &[usize], bonds: &[usize]) -> f64 {
        let mut total = 0.0;
        for (i, &a) in part.iter().enumerate() {
            for &b in &part[i + 1..] {
                let d = dist(self.at[a], self.at[b]);
                if d < 0.8 && self.graph.bond_between(a, b).is_none() {
                    total += 0.2 + 5.0 * (0.8 - d);
                } else if d < 1.6 && self.has_label(a) && self.has_label(b) {
                    // Labels such as H2N and Cl are wider than tall
                    let v = sub(self.at[a], self.at[b]);
                    if v[1].abs() < 0.4 && self.graph.bond_between(a, b).is_none() {
                        total += 0.6;
                    }
                }
            }
        }
        for (i, &p) in bonds.iter().enumerate() {
            let (a, b) = (self.graph.links[p].a, self.graph.links[p].b);
            for &q in &bonds[i + 1..] {
                let (c, d) = (self.graph.links[q].a, self.graph.links[q].b);
                if a == c || a == d || b == c || b == d {
                    continue;
                }
                let (pa, pb, pc, pd) = (self.at[a], self.at[b], self.at[c], self.at[d]);
                // Far apart bonds cannot cross
                if (pa[0] - pc[0]).abs() > 3.0 || (pa[1] - pc[1]).abs() > 3.0 {
                    continue;
                }
                if crossing(pa, pb, pc, pd) {
                    total += 2.0;
                }
            }
        }
        for (&bond, wanted) in self.doubles {
            let link = self.graph.links[bond];
            if part.contains(&link.a) && same_side(&self.at, link.a, link.b, wanted.refs) != Some(wanted.together) {
                total += 20.0;
            }
        }
        total
    }

    fn resolve_overlaps(&mut self, part: &[usize]) {
        let mut bonds: Vec<usize> = part.iter().flat_map(|&a| self.graph.adj[a].iter().map(|e| e.bond)).collect();
        bonds.sort_unstable();
        bonds.dedup();
        let mut best = self.cost(part, &bonds);
        if best < 0.01 {
            return;
        }
        // Each chain bond with the smaller side it can carry along
        let mut handles: Vec<(usize, usize, Vec<usize>)> = Vec::new();
        for &b in bonds.iter().filter(|&&b| !self.ring_bond[b]) {
            let link = self.graph.links[b];
            let side = self.branch(link.b, link.a);
            if side.len() * 2 <= part.len() {
                handles.push((link.a, link.b, side));
            } else {
                handles.push((link.b, link.a, self.branch(link.a, link.b)));
            }
        }
        handles.sort_by_key(|h| std::cmp::Reverse(h.2.len()));
        // Turns that change ideal angles or lengths cost something, so they are a last resort
        let bends = [0.5, -0.5, 1.0, -1.0].map(|k| k * PI / 6.0);
        let rounds = if part.len() > 150 { 3 } else { 12 };
        let mut distortion = 0.0;
        for round in 0..rounds {
            let mut improved = false;
            for (pivot, end, side) in &handles {
                let before: Vec<Point> = side.iter().map(|&i| self.at[i]).collect();
                let (p, e) = (self.at[*pivot], self.at[*end]);
                let mut chosen: Option<(f64, f64, Vec<Point>)> = None;
                let mut consider = |this: &mut Self, extra: f64, change: &dyn Fn(Point) -> Point| {
                    for (&i, &q) in side.iter().zip(&before) {
                        this.at[i] = change(q);
                    }
                    let cost = this.cost(part, &bonds) + distortion + extra;
                    if cost < best - 0.01 && chosen.as_ref().is_none_or(|c| cost < c.0) {
                        chosen = Some((cost, extra, side.iter().map(|&i| this.at[i]).collect()));
                    }
                };
                consider(self, 0.0, &|q| reflect(q, p, e));
                if round > 0 {
                    for bend in bends {
                        consider(self, 0.15 + bend.abs() * 0.2, &|q| add(p, rotate(sub(q, p), bend)));
                        consider(self, 0.15 + bend.abs() * 0.2, &|q| {
                            add(p, rotate(sub(reflect(q, p, e), p), bend))
                        });
                    }
                    if side.len() == 1 {
                        for scale in [0.7, 1.0, 1.4] {
                            for bend in [0.0, 0.25, -0.25, 0.5, -0.5, 0.75, -0.75, 1.0, -1.0] {
                                let (s, c) = f64::sin_cos(bend);
                                let extra = 0.3 + f64::abs(bend) * 0.5 + f64::abs(scale - 1.0) * 0.6;
                                consider(self, extra, &|q| {
                                    let d = sub(q, p);
                                    add(p, [(d[0] * c - d[1] * s) * scale, (d[0] * s + d[1] * c) * scale])
                                });
                            }
                        }
                    }
                    let d = sub(e, p);
                    consider(self, 0.4, &|q| add(q, [d[0] * 0.5, d[1] * 0.5]));
                }
                let result = match chosen {
                    Some((cost, extra, points)) => {
                        best = cost;
                        distortion += extra;
                        improved = true;
                        points
                    }
                    None => before,
                };
                for (&i, q) in side.iter().zip(result) {
                    self.at[i] = q;
                }
            }
            if best - distortion < 0.01 || (!improved && round > 0) {
                break;
            }
        }
    }

    /// Turn the molecule by a multiple of 30° so that it lies wide rather than tall.
    fn orient(&mut self, part: &[usize]) {
        let height = |turn: f64| {
            let ys = part.iter().map(|&i| rotate(self.at[i], turn)[1]);
            let (lo, hi) = ys.fold((f64::MAX, f64::MIN), |(l, h), y| (l.min(y), h.max(y)));
            hi - lo
        };
        let mut best = (height(0.0), 0.0);
        for k in 1..6 {
            let turn = k as f64 * FRAC_PI_6;
            // Small gains are not worth an unusual orientation
            if height(turn) < best.0 - 0.6 {
                best = (height(turn), turn);
            }
        }
        for &i in part {
            self.at[i] = rotate(self.at[i], best.1);
        }
    }
}

/// Whether a point lies inside a closed outline.
fn contains(outline: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

pub fn crossing(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| cross(sub(q, p), sub(r, p));
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Add one ring to a partly drawn system. Returns true when it had to be deformed.
fn add_ring(ring: &[usize], at: &mut HashMap<usize, Point>) -> bool {
    let n = ring.len();
    let known: Vec<bool> = ring.iter().map(|a| at.contains_key(a)).collect();
    let count = known.iter().filter(|k| **k).count();
    if count == n {
        return (0..n).any(|i| (dist(at[&ring[i]], at[&ring[(i + 1) % n]]) - 1.0).abs() > 0.05);
    }
    let radius = 0.5 / (PI / n as f64).sin();
    let middle = mean(at.values().copied());

    if count <= 1 {
        // Spiro: continue away from what is already drawn
        let i = known.iter().position(|k| *k).unwrap_or(0);
        let corner = at.get(&ring[i]).copied().unwrap_or([0.0, 0.0]);
        let near: Vec<f64> = at
            .values()
            .filter(|p| (0.5..1.2).contains(&dist(**p, corner)))
            .map(|p| angle(sub(*p, corner)))
            .collect();
        let out = if near.is_empty() { angle(sub(corner, middle)) } else { largest_gap(near).0 };
        let center = add(corner, polar(out, radius));
        for (k, &a) in ring.iter().enumerate() {
            let turn = TAU * (k as f64 - i as f64) / n as f64;
            at.insert(a, add(center, polar(out + PI + turn, radius)));
        }
        return false;
    }

    // Fill every run of missing atoms between two known ones
    let mut deformed = false;
    for i in (0..n).filter(|&i| known[i] && !known[(i + 1) % n]) {
        let mut run = Vec::new();
        let mut j = (i + 1) % n;
        while !known[j] {
            run.push(ring[j]);
            j = (j + 1) % n;
        }
        let (p, q) = (at[&ring[i]], at[&ring[j]]);
        let chord = dist(p, q);
        let bonds = run.len() + 1;
        // Bulge away from the rest of this ring, or of the system when only an edge is shared
        let rest: Vec<Point> =
            ring.iter().zip(&known).filter(|(a, k)| **k && **a != ring[i] && **a != ring[j]).map(|(a, _)| at[a]).collect();
        let regular = count == 2 && (chord - 1.0).abs() < 0.05;
        deformed |= !regular;
        let crowd = |side: f64| {
            let mid = mean([p, q].into_iter());
            let d = sub(q, p);
            let c = add(mid, [-d[1] / chord * side, d[0] / chord * side]);
            at.values().map(|o| 1.0 / (0.2 + dist(*o, c))).sum::<f64>()
        };
        let side = if rest.is_empty() {
            if crowd(0.9) <= crowd(-0.9) { 1.0 } else { -1.0 }
        } else if cross(sub(q, p), sub(mean(rest.into_iter()), p)) > 0.0 {
            -1.0
        } else {
            1.0
        };
        // Circle on which `bonds` unit chords span from p to q
        let half = arc_half_angle(bonds, chord.min(bonds as f64 * 0.98));
        let r = 0.5 / (half / bonds as f64).sin();
        let d = [(q[0] - p[0]) / chord, (q[1] - p[1]) / chord];
        let normal = [-d[1] * side, d[0] * side];
        let center = add(mean([p, q].into_iter()), [normal[0] * -r * half.cos(), normal[1] * -r * half.cos()]);
        for (k, &a) in run.iter().enumerate() {
            let t = -half + 2.0 * half * (k + 1) as f64 / bonds as f64;
            let out = [normal[0] * t.cos() + d[0] * t.sin(), normal[1] * t.cos() + d[1] * t.sin()];
            at.insert(a, add(center, [out[0] * r, out[1] * r]));
        }
    }
    deformed
}

/// Half the angle covered by an arc of `bonds` unit chords whose ends are `chord` apart.
fn arc_half_angle(bonds: usize, chord: f64) -> f64 {
    let span = |half: f64| half.sin() / (half / bonds as f64).sin();
    let (mut lo, mut hi) = (1e-4, PI - 1e-4);
    for _ in 0..60 {
        let mid = (lo + hi) * 0.5;
        if span(mid) > chord {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

/// Move every point once towards distances proportional to the number of bonds in between.
fn spread(p: &mut [[f64; 3]], progress: f64, steps: &[f64]) {
    let n = p.len();
    let mut push = vec![[0.0; 3]; n];
    for i in 0..n {
        for j in i + 1..n {
            let d = steps[i * n + j];
            pull(p, &mut push, i, j, d * 0.85, 0.35 / (d * d));
        }
    }
    apply(p, &push, 0.3);
    p.iter_mut().for_each(|q| q[2] *= 1.0 - progress * progress * 0.5);
}

/// Move every point once in the plane towards the wanted distances, keeping other atoms apart.
fn tighten(p: &mut [[f64; 3]], wanted: &[Pair], limit: f64) {
    let mut push = vec![[0.0; 3]; p.len()];
    p.iter_mut().for_each(|q| q[2] = 0.0);
    for &(i, j, want, stiffness) in wanted {
        pull(p, &mut push, i, j, want, stiffness);
    }
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            if dist([p[i][0], p[i][1]], [p[j][0], p[j][1]]) < 0.95 {
                pull(p, &mut push, i, j, 1.0, 0.1);
            }
        }
    }
    apply(p, &push, limit);
}

fn pull(p: &[[f64; 3]], push: &mut [[f64; 3]], i: usize, j: usize, want: f64, stiffness: f64) {
    let d: [f64; 3] = std::array::from_fn(|k| p[j][k] - p[i][k]);
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let f = (length - want) * stiffness / length;
    for k in 0..3 {
        push[i][k] += d[k] * f;
        push[j][k] -= d[k] * f;
    }
}

fn apply(p: &mut [[f64; 3]], push: &[[f64; 3]], limit: f64) {
    for (q, f) in p.iter_mut().zip(push) {
        let size = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt().max(1e-9);
        let k = (limit / size).min(1.0);
        for i in 0..3 {
            q[i] += f[i] * k;
        }
    }
}
