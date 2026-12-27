//! Operations on any set of page content: atoms, bonds and annotation objects.
//!
//! Arrows, plus signs, brackets and drawn shapes are "objects". Their ids are unique in a page.

use std::collections::{HashMap, HashSet};

use egui::{Pos2, Rect, Vec2};

use crate::chemistry::connected_fragments;
use crate::export::metrics::{glyph_width, Face};
use crate::model::{point_to_segment_dist, DrawKind, DrawObject, Page};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub atoms: HashSet<u64>,
    pub bonds: HashSet<u64>,
    pub objects: HashSet<u64>,
}

impl Selection {
    pub fn all(page: &Page) -> Self {
        Self {
            atoms: page.atoms.iter().map(|a| a.id).collect(),
            bonds: page.bonds.iter().map(|b| b.id).collect(),
            objects: objects(page).into_iter().map(|(id, _)| id).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.atoms.is_empty() && self.bonds.is_empty() && self.objects.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

impl Align {
    pub const ALL: [(Align, &'static str); 6] = [
        (Align::Left, "Align Left"),
        (Align::Center, "Align Centers"),
        (Align::Right, "Align Right"),
        (Align::Top, "Align Top"),
        (Align::Middle, "Align Middles"),
        (Align::Bottom, "Align Bottom"),
    ];
}

fn corners(x1: f32, y1: f32, x2: f32, y2: f32) -> Rect {
    Rect::from_two_pos(Pos2::new(x1, y1), Pos2::new(x2, y2))
}

fn shape_bounds(o: &DrawObject) -> Rect {
    if o.kind != DrawKind::Text {
        return corners(o.x1, o.y1, o.x2, o.y2);
    }
    let width = |l: &str| l.chars().map(|c| glyph_width(Face::Sans, c)).sum::<f32>() * o.font_size;
    let widest = o.text.lines().map(width).fold(0.0, f32::max);
    let height = o.font_size * 1.2 * o.text.lines().count().max(1) as f32;
    Rect::from_min_size(Pos2::new(o.x1, o.y1), Vec2::new(widest, height))
}

/// Id and area of every object, from back to front.
pub fn objects(page: &Page) -> Vec<(u64, Rect)> {
    let shapes = page.draw_objects.iter().map(|o| (o.id, shape_bounds(o)));
    let brackets = page.brackets.iter().map(|b| (b.id, corners(b.x1, b.y1, b.x2, b.y2)));
    let pluses = page
        .pluses
        .iter()
        .map(|p| (p.id, Rect::from_center_size(Pos2::new(p.x, p.y), Vec2::splat(18.0))));
    let arrows = page.arrows.iter().map(|a| (a.id, corners(a.x1, a.y1, a.x2, a.y2).expand(4.0)));
    shapes.chain(brackets).chain(pluses).chain(arrows).collect()
}

/// Topmost object at a point. Unfilled shapes respond only near their outline, so the
/// structures they surround stay reachable.
pub fn hit_object(page: &Page, at: Pos2, tolerance: f32) -> Option<u64> {
    let near_line = |x1, y1, x2, y2| point_to_segment_dist(at.x, at.y, x1, y1, x2, y2) <= tolerance;
    let near_outline =
        |r: Rect| r.expand(tolerance).contains(at) && !r.shrink(tolerance).contains(at);
    if let Some(a) = page.arrows.iter().rev().find(|a| near_line(a.x1, a.y1, a.x2, a.y2)) {
        return Some(a.id);
    }
    if let Some(p) = page
        .pluses
        .iter()
        .rev()
        .find(|p| Pos2::new(p.x, p.y).distance(at) <= 9.0 + tolerance * 0.5)
    {
        return Some(p.id);
    }
    if let Some(b) = page.brackets.iter().rev().find(|b| near_outline(corners(b.x1, b.y1, b.x2, b.y2))) {
        return Some(b.id);
    }
    page.draw_objects
        .iter()
        .rev()
        .find(|o| {
            let r = shape_bounds(o);
            match o.kind {
                DrawKind::Line | DrawKind::Arrow => near_line(o.x1, o.y1, o.x2, o.y2),
                DrawKind::Text => r.expand(tolerance * 0.5).contains(at),
                _ if o.fill.is_some() => r.expand(tolerance).contains(at),
                DrawKind::Ellipse => {
                    let radius = (r.size() * 0.5).max(Vec2::splat(1.0));
                    let d = at - r.center();
                    let from_edge = (Vec2::new(d.x / radius.x, d.y / radius.y).length() - 1.0).abs();
                    from_edge * radius.min_elem() <= tolerance
                }
                _ => near_outline(r),
            }
        })
        .map(|o| o.id)
}

pub fn translate(page: &mut Page, atoms: &HashSet<u64>, objects: &HashSet<u64>, by: Vec2) {
    for a in page.atoms.iter_mut().filter(|a| atoms.contains(&a.id)) {
        a.x += by.x;
        a.y += by.y;
    }
    for p in page.pluses.iter_mut().filter(|p| objects.contains(&p.id)) {
        p.x += by.x;
        p.y += by.y;
    }
    macro_rules! two_points {
        ($list:expr) => {
            for o in $list.iter_mut().filter(|o| objects.contains(&o.id)) {
                o.x1 += by.x;
                o.y1 += by.y;
                o.x2 += by.x;
                o.y2 += by.y;
            }
        };
    }
    two_points!(page.arrows);
    two_points!(page.brackets);
    two_points!(page.draw_objects);
}

pub fn remove(page: &mut Page, selection: &Selection) {
    let list = |ids: &HashSet<u64>| ids.iter().copied().collect::<Vec<u64>>();
    page.remove_atoms(&list(&selection.atoms));
    page.remove_bonds(&list(&selection.bonds));
    let keep = |id: u64| !selection.objects.contains(&id);
    page.arrows.retain(|o| keep(o.id));
    page.pluses.retain(|o| keep(o.id));
    page.brackets.retain(|o| keep(o.id));
    page.draw_objects.retain(|o| keep(o.id));
}

/// Copy the selected content into a page of its own. A selected bond brings its atoms.
pub fn extract(page: &Page, selection: &Selection) -> Page {
    let mut out = page.clone();
    let mut atoms = selection.atoms.clone();
    for b in page.bonds.iter().filter(|b| selection.bonds.contains(&b.id)) {
        atoms.extend([b.a, b.b]);
    }
    let every = Selection::all(page);
    remove(
        &mut out,
        &Selection {
            atoms: every.atoms.difference(&atoms).copied().collect(),
            bonds: HashSet::new(),
            objects: every.objects.difference(&selection.objects).copied().collect(),
        },
    );
    out
}

/// Add a copy of `fragment` to the page and return what was added.
pub fn insert(page: &mut Page, fragment: &Page, offset: Vec2) -> Selection {
    let mut part = fragment.clone();
    let all = Selection::all(&part);
    translate(&mut part, &all.atoms, &all.objects, offset);

    let mut added = Selection::default();
    let mut ids = HashMap::new();
    for mut a in part.atoms {
        let id = page.alloc_id();
        ids.insert(a.id, id);
        a.id = id;
        added.atoms.insert(id);
        page.atoms.push(a);
    }
    for mut b in part.bonds {
        let (Some(&first), Some(&second)) = (ids.get(&b.a), ids.get(&b.b)) else {
            continue;
        };
        (b.id, b.a, b.b) = (page.alloc_id(), first, second);
        added.bonds.insert(b.id);
        page.bonds.push(b);
    }
    macro_rules! objects {
        ($field:ident) => {
            for mut o in part.$field {
                o.id = page.alloc_id();
                added.objects.insert(o.id);
                page.$field.push(o);
            }
        };
    }
    objects!(arrows);
    objects!(pluses);
    objects!(brackets);
    objects!(draw_objects);
    added
}

/// Something that moves as a unit: a whole molecule or one object.
struct Item {
    atoms: HashSet<u64>,
    objects: HashSet<u64>,
    area: Rect,
}

fn items(page: &Page, selection: &Selection) -> Vec<Item> {
    let molecules = connected_fragments(page)
        .into_iter()
        .filter(|f| f.iter().any(|id| selection.atoms.contains(id)))
        .map(|f| {
            let atoms: HashSet<u64> = f.into_iter().collect();
            let area = page
                .atoms
                .iter()
                .filter(|a| atoms.contains(&a.id))
                .fold(Rect::NOTHING, |r, a| r.union(Rect::from_pos(Pos2::new(a.x, a.y))));
            Item { atoms, objects: HashSet::new(), area }
        });
    let objects = objects(page)
        .into_iter()
        .filter(|(id, _)| selection.objects.contains(id))
        .map(|(id, area)| Item { atoms: HashSet::new(), objects: HashSet::from([id]), area });
    molecules.chain(objects).collect()
}

/// Number of molecules and objects that aligning would treat as units.
pub fn item_count(page: &Page, selection: &Selection) -> usize {
    items(page, selection).len()
}

pub fn align(page: &mut Page, selection: &Selection, to: Align) {
    let items = items(page, selection);
    let all = items.iter().fold(Rect::NOTHING, |r, i| r.union(i.area));
    for item in &items {
        let r = item.area;
        let by = match to {
            Align::Left => Vec2::new(all.left() - r.left(), 0.0),
            Align::Center => Vec2::new(all.center().x - r.center().x, 0.0),
            Align::Right => Vec2::new(all.right() - r.right(), 0.0),
            Align::Top => Vec2::new(0.0, all.top() - r.top()),
            Align::Middle => Vec2::new(0.0, all.center().y - r.center().y),
            Align::Bottom => Vec2::new(0.0, all.bottom() - r.bottom()),
        };
        translate(page, &item.atoms, &item.objects, by);
    }
}

/// Leave equal gaps between neighbors. The first and last items stay in place.
pub fn distribute(page: &mut Page, selection: &Selection, horizontal: bool) {
    let mut items = items(page, selection);
    if items.len() < 3 {
        return;
    }
    let range = |r: Rect| if horizontal { (r.left(), r.right()) } else { (r.top(), r.bottom()) };
    items.sort_by(|a, b| {
        let mid = |i: &Item| range(i.area).0 + range(i.area).1;
        mid(a).total_cmp(&mid(b))
    });
    let length = |i: &Item| range(i.area).1 - range(i.area).0;
    let start = range(items[0].area).0;
    let end = range(items[items.len() - 1].area).1;
    let used: f32 = items.iter().map(length).sum();
    let gap = (end - start - used) / (items.len() - 1) as f32;
    let mut next = start;
    for item in &items {
        let shift = next - range(item.area).0;
        let by = if horizontal { Vec2::new(shift, 0.0) } else { Vec2::new(0.0, shift) };
        translate(page, &item.atoms, &item.objects, by);
        next += length(item) + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArrowKind, PolymerBracket, ReactionArrow, ReactionPlus};

    fn page() -> Page {
        let mut p = Page::new("p");
        crate::formats::import_smiles(&mut p, "CCO", 100.0, 100.0, 46.0).unwrap();
        crate::formats::import_smiles(&mut p, "c1ccccc1", 400.0, 160.0, 46.0).unwrap();
        let id = p.alloc_id();
        p.arrows.push(ReactionArrow {
            id,
            x1: 200.0,
            y1: 120.0,
            x2: 300.0,
            y2: 120.0,
            kind: ArrowKind::Forward,
            above_text: String::new(),
            below_text: String::new(),
        });
        let id = p.alloc_id();
        p.pluses.push(ReactionPlus { id, x: 500.0, y: 300.0 });
        let id = p.alloc_id();
        p.brackets.push(PolymerBracket {
            id,
            x1: 50.0,
            y1: 50.0,
            x2: 160.0,
            y2: 150.0,
            subscript: "n".into(),
        });
        p
    }

    #[test]
    fn insert_copies_everything_with_new_ids() {
        let source = page();
        let mut target = source.clone();
        let part = extract(&source, &Selection::all(&source));
        let added = insert(&mut target, &part, Vec2::new(10.0, 0.0));
        assert_eq!(added.atoms.len(), source.atoms.len());
        assert_eq!(added.objects.len(), 3);
        let all = Selection::all(&target);
        assert_eq!(all.atoms.len(), 2 * source.atoms.len());
        assert_eq!(all.bonds.len(), 2 * source.bonds.len());
        assert_eq!(all.objects.len(), 6);
        remove(&mut target, &added);
        assert_eq!(Selection::all(&target), Selection::all(&source));
    }

    #[test]
    fn extracting_a_bond_brings_its_atoms() {
        let p = page();
        let bonds = HashSet::from([p.bonds[0].id]);
        let part = extract(&p, &Selection { bonds, ..Default::default() });
        assert_eq!((part.atoms.len(), part.bonds.len()), (2, 1));
        assert!(part.arrows.is_empty() && part.brackets.is_empty());
    }

    #[test]
    fn objects_are_hit_on_their_outline() {
        let p = page();
        assert_eq!(hit_object(&p, Pos2::new(250.0, 123.0), 6.0), Some(p.arrows[0].id));
        assert_eq!(hit_object(&p, Pos2::new(500.0, 300.0), 6.0), Some(p.pluses[0].id));
        assert_eq!(hit_object(&p, Pos2::new(50.0, 100.0), 6.0), Some(p.brackets[0].id));
        assert_eq!(hit_object(&p, Pos2::new(105.0, 100.0), 6.0), None);
    }

    #[test]
    fn align_and_distribute_move_whole_molecules() {
        let mut p = page();
        // One atom is enough to select its molecule
        let atoms = HashSet::from([p.atoms[0].id, p.atoms[5].id]);
        let selection = Selection { atoms, objects: HashSet::from([p.arrows[0].id]), ..Default::default() };
        let shape = |p: &Page| (p.atoms[1].x - p.atoms[0].x, p.atoms[1].y - p.atoms[0].y);
        let before = shape(&p);
        align(&mut p, &selection, Align::Middle);
        let middles: Vec<f32> = items(&p, &selection).iter().map(|i| i.area.center().y).collect();
        assert!(middles.iter().all(|y| (y - middles[0]).abs() < 0.01), "{middles:?}");
        distribute(&mut p, &selection, true);
        let mut areas: Vec<Rect> = items(&p, &selection).iter().map(|i| i.area).collect();
        areas.sort_by(|a, b| a.left().total_cmp(&b.left()));
        let gaps = [areas[1].left() - areas[0].right(), areas[2].left() - areas[1].right()];
        assert!((gaps[0] - gaps[1]).abs() < 0.01, "{gaps:?}");
        let after = shape(&p);
        assert!((before.0 - after.0).abs() < 0.01 && (before.1 - after.1).abs() < 0.01);
    }
}
