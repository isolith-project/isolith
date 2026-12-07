//! FIRST-RUN SAMPLES - regenerate the bundled two-part assembly sample and its
//! mates.
//!
//! Usage: cargo run -p oep-assem --example gen_first_run_assembly [--out DIR]
//!
//! Writes, under `--out` (default `<repo>/examples`):
//! - `assembly/assembly.oepdoc` - the canonical `oep-geo` v2 Document of the
//!   first-run assembly sample: a base (60x50x10, ISO-BASE-001) and a cap
//!   (24x16x8, ISO-CAP-002), each one extruded part, placed together in the
//!   assembly `oep-assembly-fixture` with the cap deliberately mis-placed
//!   (tilted away, exactly the pose the accepted fixture uses so the solve
//!   below has real work to do).
//! - `assembly/assembly.constraints.json` - an `oep-assem-constraints` v1 set
//!   of four mates (on-plane, plane-distance x2, parallel) that pin the cap's
//!   origin onto the base top and align the two parts.
//!
//! Everything is OUR geometry (no third-party parts, profiles or licenses).
//! The generator is deterministic: it builds the model and the mate set from
//! fixed constants, so regenerating reproduces the committed samples
//! byte-for-byte. As a self-check it ALSO solves the mates through the
//! workbench (the same code path a user's Solve runs) and asserts every
//! residual is below 1e-6 - the "assembly mates solve" acceptance, written
//! into the regeneration script so it is never only a claim.

use oep_geo::{Body, BodyKind, BoundingBox, Document, Feature, Part, Transform};
use std::path::PathBuf;

/// Help text shown for `--help` / `-h`.
const HELP: &str = "Usage: gen_first_run_assembly [--out DIR]\n\nWrites the two-part assembly sample + mates under DIR\n(default: <repo>/examples).";

fn main() {
    let Some(out) = parse_out() else {
        std::process::exit(2);
    };
    if let Err(e) = run(&out) {
        eprintln!("gen_first_run_assembly: {e}");
        std::process::exit(1);
    }
    println!("wrote first-run assembly sample under {}", out.display());
}

fn run(out: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir_all(out.join("assembly")).map_err(|e| e.to_string())?;

    // ---- the two-part model, built from our own geometry constants ----
    let base_extrude = Feature::new("oep-feature-base-extrude", "extrude-base", "Extrude")
        .with_param("height", 10.0)
        .with_body("oep-body-base");
    let cap_extrude = Feature::new("oep-feature-cap-extrude", "extrude-cap", "Extrude")
        .with_param("height", 8.0)
        .with_body("oep-body-cap");

    let base_body = Body::new("oep-body-base", "base-solid", BodyKind::Solid)
        .with_bbox(BoundingBox::new([0.0, 0.0, 0.0], [60.0, 50.0, 10.0]))
        .with_feature("oep-feature-base-extrude");
    let cap_body = Body::new("oep-body-cap", "cap-solid", BodyKind::Solid)
        .with_bbox(BoundingBox::new([0.0, 0.0, 0.0], [24.0, 16.0, 8.0]))
        .with_feature("oep-feature-cap-extrude");

    let base_part = Part::new("oep-part-base", "base")
        .with_part_number("ISO-BASE-001")
        .with_body("oep-body-base")
        .with_feature("oep-feature-base-extrude");
    let cap_part = Part::new("oep-part-cap", "cap")
        .with_part_number("ISO-CAP-002")
        .with_body("oep-body-cap")
        .with_feature("oep-feature-cap-extrude");

    // The cap starts deliberately mis-placed (translated up and tilted) so the
    // mates have real work to do; the accepted solve seats it at 36,18,10.
    let cap_transform = Transform([
        1.0,
        0.0,
        0.0,
        0.0,
        0.0,
        0.9063077870366499,
        -0.42261826174069944,
        0.0,
        0.0,
        0.42261826174069944,
        0.9063077870366499,
        0.0,
        28.0,
        14.0,
        20.0,
        1.0,
    ]);

    let assembly = oep_geo::Assembly::new("oep-assembly-fixture", "fixture")
        .with_instance(
            oep_geo::Instance::new(
                "base",
                "base",
                oep_geo::InstanceSource::Part {
                    id: "oep-part-base".into(),
                },
            )
            .with_transform(Transform::identity()),
        )
        .with_instance(
            oep_geo::Instance::new(
                "cap",
                "cap",
                oep_geo::InstanceSource::Part {
                    id: "oep-part-cap".into(),
                },
            )
            .with_transform(cap_transform),
        );

    let mut doc = Document::new("mm");
    doc.push_feature(base_extrude);
    doc.push_feature(cap_extrude);
    doc.push_body(base_body);
    doc.push_body(cap_body);
    doc.push_part(base_part);
    doc.push_part(cap_part);
    doc.push_assembly(assembly);
    if !doc.validate().is_empty() {
        return Err(format!(
            "assembly document does not validate: {:?}",
            doc.validate()
        ));
    }

    // ---- the mate set (oep-assem-constraints v1) ----
    use oep_assem::mates::{AnchorRef, ConstraintSet, Mate};
    let anchor = |instance: &str, anchor: &str| AnchorRef {
        instance: instance.into(),
        anchor: anchor.into(),
    };
    let cset = ConstraintSet::new("mm", "oep-assembly-fixture")
        .with_mate(Mate::OnPlane {
            point: anchor("cap", "origin"),
            plane: anchor("base", "top"),
        })
        .with_mate(Mate::PlaneDistance {
            point: anchor("cap", "origin"),
            plane: anchor("base", "inX"),
            distance: 36.0,
        })
        .with_mate(Mate::PlaneDistance {
            point: anchor("cap", "origin"),
            plane: anchor("base", "outY"),
            distance: 32.0,
        })
        .with_mate(Mate::Parallel {
            a: anchor("cap", "top"),
            b: anchor("base", "top"),
        });
    if cset.mates.len() != 4 {
        return Err("expected exactly four mates".into());
    }

    // ---- solve as a self-check (the acceptance is "the assembly mates solve") ----
    let mut working = doc.clone();
    let req = oep_assem::workbench::SolveRequest::new(
        "oep-assembly-fixture".to_string(),
        cset.mates.clone(),
        vec!["cap".to_string()],
    );
    let report = oep_assem::workbench::solve(&mut working, &req).map_err(|e| e.to_string())?;
    if !report.status.is_success() {
        return Err(format!("solve did not succeed: {:?}", report.status));
    }
    if report.max_distance_error >= 1e-6 || report.max_angle_error >= 1e-6 {
        return Err(format!(
            "solve residuals out of tolerance: dist={:.3e} angle={:.3e}",
            report.max_distance_error, report.max_angle_error
        ));
    }
    println!(
        "  solve ok: status={:?} dof={} max_dist_err={:.3e} max_angle_err={:.3e}",
        report.status, report.dof, report.max_distance_error, report.max_angle_error
    );

    // ---- deterministic write-out (pre-solve pose is literally what we built) ----
    let doc_json = doc.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out.join("assembly/assembly.oepdoc"), doc_json).map_err(|e| e.to_string())?;
    let cset_json = cset.to_json_pretty().map_err(|e| e.to_string())?;
    std::fs::write(out.join("assembly/assembly.constraints.json"), cset_json)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Parse the optional `--out DIR` argument.
fn parse_out() -> Option<PathBuf> {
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
                return None;
            }
        }
    }
    Some(out.unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("examples")
    }))
}
