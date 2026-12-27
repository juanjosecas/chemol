use super::*;
use crate::model::*;

fn draw_object(kind: DrawKind, x: f32, y: f32, fill: Option<[u8; 4]>) -> DrawObject {
    DrawObject {
        id: 0,
        kind,
        x1: x,
        y1: y,
        x2: x + 90.0,
        y2: y + 50.0,
        stroke: [20, 20, 20, 255],
        fill,
        stroke_width: 2.0,
        text: String::new(),
        font_size: 30.0,
    }
}

/// A document with every kind of object the editor can draw. Every text is unique.
fn reference_document() -> Document {
    let mut doc = Document::new();
    doc.style.show_atom_numbers = true;
    doc.style.show_stereo_descriptors = true;
    let page = doc.page_mut();

    // A ring with a carboxylate, labels, charges, isotopes and radicals
    crate::formats::import_smiles(page, "c1ccccc1C(=O)[O-]", 130.0, 130.0, 46.0).unwrap();
    let orders = [
        (BondOrder::Single, BondStereo::None),
        (BondOrder::Double, BondStereo::None),
        (BondOrder::Triple, BondStereo::None),
        (BondOrder::Coordinating, BondStereo::None),
        (BondOrder::Single, BondStereo::UpWedge),
        (BondOrder::Single, BondStereo::DownHash),
        (BondOrder::Single, BondStereo::UndefinedWavy),
    ];
    for (i, (order, stereo)) in orders.into_iter().enumerate() {
        let x = 330.0 + 90.0 * (i % 4) as f32;
        let y = 60.0 + 80.0 * (i / 4) as f32;
        let a = page.add_atom("C", x, y);
        let b = page.add_atom("N", x + 40.0, y + 23.0);
        let bond = page.add_bond(a, b, order).unwrap();
        page.bonds.iter_mut().find(|b| b.id == bond).unwrap().stereo = stereo;
    }
    let x = page.add_atom("Se", 60.0, 300.0);
    let atom = page.find_atom_mut(x).unwrap();
    atom.isotope = Some(75);
    atom.radical = RadicalKind::RadicalCation;
    atom.map_number = Some(987);
    atom.atom_number = Some(654);
    atom.stereo_descriptor = Some("(R)".into());
    let x = page.add_atom("C", 200.0, 300.0);
    page.find_atom_mut(x).unwrap().custom_label = Some("OTBDMS".into());

    for (i, kind) in [
        ArrowKind::Forward,
        ArrowKind::Equilibrium,
        ArrowKind::Resonance,
        ArrowKind::Retrosynthesis,
    ]
    .into_iter()
    .enumerate()
    {
        let x = 60.0 + 190.0 * i as f32;
        page.arrows.push(ReactionArrow {
            id: 9000 + i as u64,
            x1: x,
            y1: 400.0,
            x2: x + 130.0,
            y2: 400.0,
            kind,
            above_text: format!("above{i}"),
            below_text: format!("Δ, H₂O, 2{i} °C"),
        });
    }
    page.pluses.push(ReactionPlus { id: 9010, x: 290.0, y: 300.0 });
    page.brackets.push(PolymerBracket {
        id: 9011,
        x1: 330.0,
        y1: 260.0,
        x2: 420.0,
        y2: 330.0,
        subscript: "n=50".into(),
    });
    let kinds = [
        DrawKind::Line,
        DrawKind::Arrow,
        DrawKind::Rectangle,
        DrawKind::RoundedRect,
        DrawKind::Ellipse,
        DrawKind::BracketBox,
        DrawKind::Text,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        // Translucent fills; the text goes outside the sheet on purpose
        let mut o = draw_object(kind, 20.0 + 120.0 * i as f32, 480.0, Some([200, 30, 30, 90]));
        o.id = 9020 + i as u64;
        if kind == DrawKind::Text {
            o.text = "Scheme 1. <α-anomer>\nsecond line".into();
        }
        page.draw_objects.push(o);
    }
    doc
}

fn texts(primitives: &[Primitive]) -> String {
    let runs: Vec<&str> = primitives
        .iter()
        .filter_map(|p| match p {
            Primitive::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    runs.join("|")
}

/// Removing any single object must change the recorded drawing, so nothing is skipped.
#[test]
fn every_object_reaches_the_exports() {
    let doc = reference_document();
    let page = doc.page();
    let count = |p: &Page| record(p, &doc.style, false).unwrap().0.len();
    let all = count(page);
    // Removing a bond can reveal atom labels, so only shapes are counted for bonds
    let shapes = |p: &Page| {
        let (primitives, _) = record(p, &doc.style, false).unwrap();
        primitives.iter().filter(|p| !matches!(p, Primitive::Text { .. })).count()
    };
    for i in 0..page.bonds.len() {
        let mut less = page.clone();
        less.bonds.remove(i);
        assert!(shapes(&less) < shapes(page), "bond {i} is not drawn");
    }
    macro_rules! each {
        ($field:ident) => {
            for i in 0..page.$field.len() {
                let mut less = page.clone();
                less.$field.remove(i);
                assert!(count(&less) < all, "{} {i} is not drawn", stringify!($field));
            }
        };
    }
    each!(arrows);
    each!(pluses);
    each!(brackets);
    each!(draw_objects);

    let (primitives, frame) = record(page, &doc.style, false).unwrap();
    let drawn = texts(&primitives);
    for expected in [
        "75", "Se", "OTBDMS", ":987", "654", "(R)", "above0", "above3", "n=50", "second line",
        "Scheme 1. <α-anomer>",
    ] {
        assert!(drawn.contains(expected), "{expected} missing in {drawn}");
    }
    let last = page.draw_objects.last().unwrap();
    assert!(frame.contains(Pos2::new(last.x1, last.y1)));
}

#[test]
fn svg_and_pdf_contain_every_primitive() {
    let doc = reference_document();
    let (primitives, frame) = record(doc.page(), &doc.style, false).unwrap();
    let svg = export_svg(doc.page(), &doc.style, false).unwrap();
    // One line per primitive, plus the declaration and the two svg tags
    assert_eq!(svg.lines().count(), primitives.len() + 3);
    assert!(svg.contains(&format!("width=\"{:.2}pt\"", frame.width() / PT_TO_PX)));

    let pdf = export_pdf(&doc, false).unwrap();
    let raw = String::from_utf8_lossy(&pdf);
    let characters: usize = primitives
        .iter()
        .map(|p| if let Primitive::Text { text, .. } = p { text.chars().count() } else { 0 })
        .sum();
    assert_eq!(raw.matches(" Tj ET").count(), characters);

    // Every cross-reference offset points at its object
    let start: usize = raw.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
    let table = std::str::from_utf8(&pdf[start..]).unwrap();
    for (i, line) in table.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() {
        let offset: usize = line[..10].parse().unwrap();
        assert!(pdf[offset..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
    }
}

#[test]
fn pdf_has_one_page_per_page_with_content() {
    let mut doc = reference_document();
    doc.pages.push(Page::new("Empty"));
    let copy = doc.pages[0].clone();
    doc.pages.push(copy);
    let pdf = export_pdf(&doc, false).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains("/Count 2"));

    doc.pages[0].draw_objects.last_mut().unwrap().text = "水".into();
    let error = export_pdf(&doc, false).unwrap_err();
    assert!(error.contains('水'), "{error}");
}

#[test]
fn empty_pages_are_reported() {
    let doc = Document::new();
    assert!(export_svg(doc.page(), &doc.style, false).is_err());
    assert!(export_pdf(&doc, false).is_err());
    assert!(export_png(doc.page(), &doc.style, false, PngOptions::default()).is_err());
}

#[test]
fn png_has_physical_size_and_background() {
    let doc = reference_document();
    let options = PngOptions { dpi: 150, transparent: false };
    let bytes = export_png(doc.page(), &doc.style, false, options).unwrap();
    // 150 dpi is 5906 pixels per meter
    let at = bytes.windows(4).position(|w| w == b"pHYs").unwrap();
    assert_eq!(bytes[at + 4..at + 8], 5906_u32.to_be_bytes());
    let opaque = image::load_from_memory(&bytes).unwrap().to_rgba8();
    assert!(opaque.pixels().all(|p| p[3] == 255));
    assert_eq!(opaque.get_pixel(0, 0).0, [255, 255, 255, 255]);
    assert!(opaque.pixels().any(|p| p[0] < 40));

    let options = PngOptions { dpi: 150, transparent: true };
    let clear = render_image(doc.page(), &doc.style, false, options).unwrap();
    assert_eq!(clear.pixels[0].a(), 0);
    assert!(clear.pixels.iter().any(|p| p.a() == 255));

    let double = PngOptions { dpi: 300, transparent: false };
    let large = render_image(doc.page(), &doc.style, false, double).unwrap();
    assert!((large.size[0] as f32 / clear.size[0] as f32 - 2.0).abs() < 0.01);
}

/// Bonds stop at the labels instead of being painted over, so transparent images stay clean.
#[test]
fn bonds_do_not_cross_labels() {
    let mut page = Page::new("p");
    crate::formats::import_smiles(&mut page, "OCCN", 0.0, 0.0, 46.0).unwrap();
    let style = StructureStyle::default();
    let (primitives, _) = record(&page, &style, false).unwrap();
    for atom in page.atoms.iter().filter(|a| a.element != "C") {
        for p in &primitives {
            if let Primitive::Line { points, .. } = p {
                assert!(points.iter().all(|q| q.distance(Pos2::new(atom.x, atom.y)) > 8.0));
            }
        }
    }
}

/// Writes the reference document in every format for visual inspection.
#[test]
#[ignore = "writes files to CHEMOL_EXPORT_DIR"]
fn write_reference_exports() {
    let dir = std::path::PathBuf::from(std::env::var("CHEMOL_EXPORT_DIR").unwrap());
    let doc = reference_document();
    let (page, style) = (doc.page(), &doc.style);
    std::fs::write(dir.join("ref.json"), serde_json::to_string(&doc).unwrap()).unwrap();
    std::fs::write(dir.join("ref.svg"), export_svg(page, style, false).unwrap()).unwrap();
    std::fs::write(dir.join("ref.pdf"), export_pdf(&doc, false).unwrap()).unwrap();
    for (name, dpi, transparent) in [("ref", 300, false), ("clear", 300, true), ("ref1200", 1200, false)] {
        let png = export_png(page, style, false, PngOptions { dpi, transparent }).unwrap();
        std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
    }
}
