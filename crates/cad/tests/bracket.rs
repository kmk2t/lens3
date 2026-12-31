//! Opens the same assembly (scripts/make-cad.py) in every CAD format, and compares its size, its
//! volume and the area of every color with what they are in the script.

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::path::PathBuf;

use glam::Vec3;
use lens3_core::gltf::Loader;
use lens3_core::scene::Scene;
use lens3_glb_writer::{Code, Converted, Failure, Files, extension};

const NAMES: [&str; 8] = [
    "bracket.step",
    "bracket.igs",
    "bracket.3dm",
    "bracket.FCStd",
    "bracket.sldprt",
    "bracket.f3d",
    "bracket.prt",
    "bracket.par",
];

type Deps = fn(&str, &[u8]) -> Vec<String>;
type Convert = fn(&str, &Files) -> Result<Converted, Failure>;

fn read(name: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read(dir.join(name)).unwrap()
}

fn convert(name: &str, bytes: Vec<u8>) -> Result<Converted, Failure> {
    let files = Files::from([(name.to_owned(), bytes)]);
    let (deps, convert): (Deps, Convert) = match &extension(name)[..] {
        "step" => (lens3_import_step::deps, lens3_import_step::convert),
        "igs" => (lens3_import_iges::deps, lens3_import_iges::convert),
        "3dm" => (lens3_import_3dm::deps, lens3_import_3dm::convert),
        "fcstd" | "brep" => (lens3_import_freecad::deps, lens3_import_freecad::convert),
        "sldprt" => (
            lens3_import_solidworks::deps,
            lens3_import_solidworks::convert,
        ),
        "f3d" => (lens3_import_fusion::deps, lens3_import_fusion::convert),
        "prt" => (lens3_import_nx::deps, lens3_import_nx::convert),
        "par" => (
            lens3_import_solidedge::deps,
            lens3_import_solidedge::convert,
        ),
        "ipt" => (lens3_import_inventor::deps, lens3_import_inventor::convert),
        "catpart" => (lens3_import_catia::deps, lens3_import_catia::convert),
        "creo" => (lens3_import_creo::deps, lens3_import_creo::convert),
        other => panic!("{other}"),
    };
    let others: Vec<String> = deps(name, &files[name]);
    assert!(others.is_empty(), "{name}: {others:?}");
    convert(name, &files)
}

struct Measured {
    volume: f32,
    /// By color, linear and in percent
    areas: BTreeMap<[u8; 3], f32>,
}

fn measure(s: &Scene) -> Measured {
    let pose = s.pose(None);
    let (mut volume, mut areas) = (0.0, BTreeMap::new());
    for (i, node) in s.nodes.iter().enumerate() {
        let Some(mesh) = node.mesh else { continue };
        for p in &s.primitives[s.meshes[mesh].primitives.clone()] {
            let points: Vec<Vec3> = (p.geometry.positions.as_chunks::<3>().0.iter())
                .map(|at| pose.world[i].transform_point3(Vec3::from(*at)))
                .collect();
            let [r, g, b, _] = s.materials[p.material.unwrap()].color;
            let color = [r, g, b].map(|c| (c * 100.0).round() as u8);
            for t in p.geometry.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| points[i as usize]);
                volume += a.dot(b.cross(c)) / 6.0;
                *areas.entry(color).or_default() += (b - a).cross(c - a).length() / 2.0;
            }
        }
    }
    Measured { volume, areas }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= b.abs() * 0.01
}

fn faults(name: &str) -> Vec<String> {
    let done = if name.ends_with(".glb") {
        Ok(Converted {
            glb: read(name),
            unit: true,
            ..Converted::default()
        })
    } else {
        convert(name, read(name))
    };
    let done = match done {
        Ok(done) => done,
        Err(e) => return vec![e.to_string()],
    };
    let mut out = vec![];
    let mut check = |ok: bool, what: String| {
        if !ok {
            out.push(what);
        }
    };
    // The colors of Solid Edge are not read, and the page is told so.
    let gray = name.ends_with(".par");
    let skipped: &[&str] = if gray { &["face-colors"] } else { &[] };
    check(
        done.skipped == skipped,
        format!("skipped {:?}", done.skipped),
    );
    check(
        done.unread_faces == 0,
        format!("{} unread", done.unread_faces),
    );
    check(done.unit, "no unit".into());
    let s = Loader::new(done.glb).unwrap().finish().unwrap();

    let (low, high) = s.bounds(&s.pose(None));
    let off = (low - Vec3::new(-0.04, 0.0, -0.02)).abs();
    let off = off.max((high - Vec3::new(0.07, 0.03, 0.02)).abs());
    check(
        off.max_element() < 2e-4,
        format!("from {low:?} to {high:?}"),
    );

    let (disc, side) = (PI * 100.0, PI * 20.0);
    let got = measure(&s);
    let volume = (80.0 * 40.0 - disc) * 10.0 + 2.0 * disc * 30.0;
    let found = got.volume * 1e9;
    check(
        near(found, volume),
        format!("volume {found} instead of {volume}"),
    );
    let blue = 2.0 * (80.0 * 40.0 - disc) + 2.0 * (80.0 + 40.0) * 10.0 + side * 10.0;
    let expected = [
        ([0, 3, 100], blue),
        ([0, 100, 0], 2.0 * disc),
        ([100, 0, 0], 2.0 * (disc + side * 30.0)),
    ];
    let same = |(color, area): &([u8; 3], f32)| {
        got.areas
            .get(color)
            .is_some_and(|found| near(found * 1e6, *area))
    };
    let all = if gray {
        let sum = expected.iter().map(|(_, area)| area).sum();
        got.areas.len() == 1 && near(got.areas.values().sum::<f32>() * 1e6, sum)
    } else {
        got.areas.len() == 3 && expected.iter().all(same)
    };
    check(
        all,
        format!("areas {:?} instead of {expected:?}", got.areas),
    );
    out
}

#[test]
fn every_format_gives_the_same_bracket() {
    let all = NAMES.iter().chain(&["bracket.glb"]);
    let wrong: Vec<String> = (all.map(|name| (name, faults(name))))
        .filter(|(_, faults)| !faults.is_empty())
        .map(|(name, faults)| format!("{name}: {}", faults.join("; ")))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_part_that_is_there_twice_is_one_mesh() {
    let name = "bracket.step";
    let glb = convert(name, read(name)).unwrap().glb;
    let s = Loader::new(glb).unwrap().finish().unwrap();
    assert_eq!(s.mesh_count(), 3);
}

#[test]
fn a_brep_without_a_document_opens() {
    let done = convert("plate.brep", read("plate.brep")).unwrap();
    assert_eq!((&done.format[..], done.unread_faces), ("BREP", 0));
    let s = Loader::new(done.glb).unwrap().finish().unwrap();
    let volume = (80.0 * 40.0 - PI * 100.0) * 10.0;
    assert!(near(measure(&s).volume * 1e9, volume));
}

#[test]
fn surfaces_that_cannot_be_read_are_counted() {
    let text = String::from_utf8(read("bracket.step")).unwrap();
    let text = text.replacen("CYLINDRICAL_SURFACE", "UNKNOWN_SURFACE", 1);
    let done = convert("bracket.step", text.into_bytes()).unwrap();
    assert_eq!(done.unread_faces, 1);
    let s = Loader::new(done.glb).unwrap().finish().unwrap();
    assert!(s.mesh_count() > 0);
}

/// Numbers that look random and are the same every time
fn random(state: &mut u32) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as usize
}

#[test]
fn a_damaged_file_gets_a_reason_or_what_is_left_of_it() {
    let mut state = 1;
    // There are no whole files of the last three, only the start of one before other data.
    let start = |magic: &[u8]| [magic, &read("bracket.prt")].concat();
    let more = [
        ("bracket.ipt", read("bracket.par")),
        ("bracket.CATPart", start(b"V5_CFV2\0")),
        ("bracket.creo", start(b"#UGC:2 PART 1\n")),
    ];
    let own = NAMES.into_iter().chain(["plate.brep"]);
    for (name, whole) in own.map(|name| (name, read(name))).chain(more) {
        let mut damaged: Vec<Vec<u8>> = (0..12)
            .map(|i| whole[..whole.len() * i / 12].into())
            .collect();
        for _ in 0..40 {
            let mut bytes = whole.clone();
            for _ in 0..1 + random(&mut state) % 8 {
                let at = random(&mut state) % bytes.len();
                bytes[at] = random(&mut state) as u8;
            }
            damaged.push(bytes);
        }
        for bytes in damaged {
            if let Err(reason) = convert(name, bytes) {
                let known = [Code::Truncated, Code::Broken, Code::Empty, Code::TooLarge];
                assert!(known.contains(&reason.code), "{name}: {reason}");
            }
        }
    }
}
