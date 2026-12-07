//! FIRST-RUN SAMPLES - regenerate the bundled bracket sample document and its
//! exported drawing.
//!
//! Usage: cargo run -p oep-drafting --example gen_first_run_samples [--out DIR]
//!
//! Writes, under `--out` (default `<repo>/examples`):
//! - `bracket/bracket.oepdoc` - the canonical `oep-geo` v2 Document of the
//!   first-run bracket sample: part `bracket` (ISO-BKT-001), one solid body
//!   (80x40x6) and the `Sketch` / `VariableSet` / `Extrude` features DRIVEN
//!   from one variable set, PLUS `Fillet` and `Hole` feature records, PLUS the
//!   Drawing record (A4 sheet, three standard views, three variable-driven
//!   dimensions, and a title block). No third-party geometry: the profile and
//!   every coordinate are built by this generator.
//! - `bracket/bracket-drawing.svg` / `bracket-drawing.pdf` - the drawing sheet
//!   exported by the engine's own writers (Helvetica base-14 by name in the
//!   PDF and a generic sans-serif family in the SVG; NO font file is embedded,
//!   so no third-party font is shipped or licensed).
//!
//! Everything is computed from the model (the feature graph is replayed into a
//! solid mesh and projected; dimension labels resolve from the variable set).
//! The output is deterministic: regenerating reproduces the committed samples
//! byte-for-byte (guarded by `examples/regen.sh`).

use oep_drafting::builder::drive_bracket_drawing;
use oep_drafting::{render_document, write_drawing_pdf, write_drawing_svg};
use oep_geo::{BodyKind, Document, Feature};
use oep_sketch::sketch::{DimExpr, Sketch};
use oep_sketch::varset::VariableSet;
use std::path::PathBuf;

/// Help text shown for `--help` / `-h`.
const HELP: &str = "Usage: gen_first_run_samples [--out DIR]\n\nWrites the bracket sample document and its drawing exports under DIR\n(default: <repo>/examples).";

/// The acceptance rectangle: bottom-left pinned at (0,0), width/height driven
/// by variable-set entries `width` and `height` (the same profile the drafting
/// acceptance driver uses).
fn rect_sketch() -> Sketch {
    let mut s = Sketch::new("bracket-profile");
    let p0 = s.add_point("p0", 0.0, 0.0);
    let p1 = s.add_point("p1", 3.0, 1.0);
    let p2 = s.add_point("p2", 4.0, 4.0);
    let p3 = s.add_point("p3", 1.0, 5.0);
    s.add_line("l0", &p0, &p1);
    s.add_line("l1", &p1, &p2);
    s.add_line("l2", &p2, &p3);
    s.add_line("l3", &p3, &p0);
    s.constrain_fixed(&p0, 0.0, 0.0);
    s.constrain_horizontal("l0");
    s.constrain_horizontal("l2");
    s.constrain_vertical("l1");
    s.constrain_vertical("l3");
    s.constrain_length("l0", DimExpr::Variable("width".into()));
    s.constrain_length("l1", DimExpr::Variable("height".into()));
    s
}

fn main() {
    let out = parse_out();
    std::fs::create_dir_all(out.join("bracket")).expect("create examples/bracket");

    let sketch = rect_sketch();
    let mut vars = VariableSet::new();
    vars.set("width", 80.0);
    vars.set("height", 40.0);
    vars.set("depth", 6.0);

    let driven = drive_bracket_drawing(
        "oep-part-bracket",
        "bracket",
        &sketch,
        &vars,
        "width",
        "height",
        "depth",
        "Bracket",
        Some("ISO-BKT-001"),
        Some("6061-T6"),
        Some("A"),
        Some("oep-drafting"),
        Some("2026-10-22"),
        Some("Isolith"),
    )
    .expect("sketch+extrude drives a model and a drawing");

    // Make the bracket sample carry a full design history: append Fillet +
    // Hole feature records (open PascalCase vocabulary) and register them on
    // the part and the body, so the model tree lists sketch, variable set,
    // extrude, fillet and holes exactly as the card asks the sample to contain.
    let document: Document = driven.document;
    let mut document = document;
    let body_id = "oep-body-oep-part-bracket".to_string();
    let fillet = Feature::new("oep-feature-bracket-fillet", "fillet-edges", "Fillet")
        .with_param("radius", 2.0)
        .with_body(&body_id);
    let hole = Feature::new("oep-feature-bracket-hole", "mount-hole", "Hole")
        .with_param("diameter", 6.0)
        .with_param("depth", 6.0)
        .with_body(&body_id);
    document.push_feature(fillet.clone());
    document.push_feature(hole.clone());
    if let Some(part) = document
        .parts
        .iter_mut()
        .find(|p| p.id == "oep-part-bracket")
    {
        part.feature_ids.push(fillet.id.clone());
        part.feature_ids.push(hole.id.clone());
    }
    if let Some(body) = document
        .bodies
        .iter_mut()
        .find(|b| b.id == body_id && b.kind == BodyKind::Solid)
    {
        body.feature_ids.push(fillet.id.clone());
        body.feature_ids.push(hole.id.clone());
    }
    let errors = document.validate();
    assert!(
        errors.is_empty(),
        "sample bracket document must validate: {errors:?}"
    );

    let doc_json = document.to_json_pretty().expect("serialize canonical JSON");
    std::fs::write(out.join("bracket/bracket.oepdoc"), doc_json).expect("write bracket.oepdoc");

    // The drawing export path is the engine's own (graph -> solid mesh ->
    // render_sheet -> SVG/PDF writers), so exporting the sample sheet is the
    // same code a user's export uses.
    let render = render_document(&document, &driven.graph).expect("renderable");
    let mut svg = Vec::new();
    write_drawing_svg(&render, &mut svg).expect("svg");
    std::fs::write(out.join("bracket/bracket-drawing.svg"), svg).expect("write svg sample");
    let mut pdf = Vec::new();
    write_drawing_pdf(&render, &mut pdf).expect("pdf");
    std::fs::write(out.join("bracket/bracket-drawing.pdf"), pdf).expect("write pdf sample");

    println!("wrote first-run bracket samples under {}", out.display());
    println!(
        "  part={} features={} drawings={}",
        document.parts.len(),
        document.features.len(),
        document.drawings.len()
    );
    assert_eq!(
        document.features.len(),
        5,
        "sketch, varset, extrude, fillet, hole"
    );
    assert_eq!(
        document.drawings.len(),
        1,
        "one drawing with a sheet + title block"
    );
}

/// Parse the optional `--out DIR` argument.
fn parse_out() -> PathBuf {
    let mut args = std::env::args().skip(1);
    let mut out: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0);
            }
            "--out" => {
                out = Some(PathBuf::from(args.next().expect("--out needs a path")));
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    out.unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("examples")
    })
}
