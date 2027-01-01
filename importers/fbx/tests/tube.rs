//! Opens the same tube (scripts/make-tube.py) in every format, and compares it with its GLB.

use glam::{Mat4, Vec3};
use miru3d_core::gltf::Loader;
use miru3d_core::scene::Scene;
use miru3d_glb_writer::{Code, Converted, Failure, Files, extension};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn read(name: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read(dir.join(name)).unwrap()
}

fn convert(name: &str, bytes: Vec<u8>) -> Result<Converted, Failure> {
    let mut files = Files::from([(name.to_owned(), bytes)]);
    if extension(name) == "obj" {
        files.insert("tube.mtl".into(), read("tube.mtl"));
    }
    let convert = match &extension(name)[..] {
        "fbx" => miru3d_import_fbx::convert,
        "usda" | "usdc" | "usdz" => miru3d_import_usd::convert,
        "dae" => miru3d_import_dae::convert,
        "3mf" => miru3d_import_3mf::convert,
        "bvh" => miru3d_import_bvh::convert,
        "vox" => miru3d_import_vox::convert,
        "3ds" => miru3d_import_3ds::convert,
        "pmx" | "pmd" => miru3d_import_mmd::convert,
        "pcd" | "xyz" => miru3d_import_points::convert,
        "off" => miru3d_import_off::convert,
        "amf" => miru3d_import_amf::convert,
        "abc" => miru3d_import_abc::convert,
        "x3d" | "x3dv" | "wrl" => miru3d_import_x3d::convert,
        _ => miru3d_import_mesh::convert,
    };
    convert(name, &files)
}

fn open(glb: Vec<u8>) -> Scene {
    Loader::new(glb).unwrap().finish().unwrap()
}

/// Places of the corners, with their places on the image, in tenths of a millimeter
fn corners(s: &Scene, uvs: bool) -> BTreeSet<[i32; 5]> {
    let pose = s.pose(None);
    let mut out = BTreeSet::new();
    for (i, node) in s.nodes.iter().enumerate() {
        let Some(mesh) = node.mesh else { continue };
        for p in &s.primitives[s.meshes[mesh].primitives.clone()] {
            for (k, at) in p.geometry.positions.as_chunks::<3>().0.iter().enumerate() {
                let at = pose.world[i].transform_point3(Vec3::from(*at));
                let uv = |n: usize| if uvs { p.geometry.uvs[k * 2 + n] } else { 0.0 };
                out.insert([at.x, at.y, at.z, uv(0), uv(1)].map(|v| (v * 1e4).round() as i32));
            }
        }
    }
    out
}

/// Equal but for the last digit, which the text formats round
#[track_caller]
fn same(a: &BTreeSet<[i32; 5]>, b: &BTreeSet<[i32; 5]>, name: &str) {
    let close = |x: &[i32; 5], y: &[i32; 5]| x.iter().zip(y).all(|(x, y)| (x - y).abs() <= 1);
    for (these, others) in [(a, b), (b, a)] {
        for c in these {
            assert!(others.iter().any(|o| close(c, o)), "{name}: {c:?}");
        }
    }
}

#[track_caller]
fn same_box(a: &Scene, b: &Scene, time: Option<(usize, f32)>, name: &str) {
    let (a, b) = (a.bounds(&a.pose(time)), b.bounds(&b.pose(time)));
    let off = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max_element();
    assert!(off < 1e-3, "{name} at {time:?}: {a:?} {b:?}");
}

#[test]
fn every_format_gives_the_same_tube() {
    let glb = open(read("tube.glb"));
    assert_eq!(glb.counts(), [0, 0, 4 * 12 * 2 + 2 * 10]);
    for name in [
        "tube.fbx",
        "tube-packed.fbx",
        "tube.obj",
        "tube.stl",
        "tube.ply",
        "tube.usda",
        "tube.usdc",
        "tube.usdz",
        "tube.dae",
        "tube.3mf",
        "tube.3ds",
        "tube.pmx",
        "tube.pmd",
        "tube.off",
        "tube.amf",
        "tube.wrl",
        "tube.x3d",
    ] {
        let done = convert(name, read(name)).unwrap();
        assert!(done.skipped.is_empty(), "{name}: {:?}", done.skipped);
        let bare =
            ["obj", "stl", "ply", "3ds", "pmx", "pmd", "off"].contains(&&extension(name)[..]);
        assert_eq!(done.unit, !bare, "{name}");
        let s = open(done.glb);
        assert_eq!(s.counts(), glb.counts(), "{name}");
        assert_eq!(s.mesh_count(), 1, "{name}");
        same_box(&s, &glb, None, name);
        // These have no images.
        let uvs = !["stl", "off", "amf"].contains(&&extension(name)[..]);
        same(&corners(&s, uvs), &corners(&glb, uvs), name);
    }
}

#[test]
fn bones_morph_targets_and_animations_are_those_of_the_glb() {
    let glb = open(read("tube.glb"));
    for (name, format) in [
        ("tube.fbx", "FBX 7.4"),
        ("tube-packed.fbx", "FBX 7.4"),
        ("tube.usda", "USDA"),
        ("tube.usdc", "USDC"),
        ("tube.usdz", "USDZ"),
        ("tube.dae", "COLLADA 1.4"),
    ] {
        let done = convert(name, read(name)).unwrap();
        assert_eq!(done.format, format);
        let s = open(done.glb);
        assert_eq!((s.bone_count(), glb.bone_count()), (2, 2));
        assert_eq!(s.animations.len(), 1);
        let (a, b) = (s.animations[0].duration, glb.animations[0].duration);
        // Blender counts the first frame of a GLB from 0, or from 1.
        assert!((a - 1.0).abs() < 1e-3, "{name}: {a} {b}");
        let late = b - a;
        for time in [0.0, 0.25, 0.5, 1.0] {
            let (a, b) = (s.pose(Some((0, time))), glb.pose(Some((0, time + late))));
            let (a, b) = (s.bounds(&a), glb.bounds(&b));
            let off = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max_element();
            assert!(off < 2e-2, "{name} at {time}: {a:?} {b:?}");
        }
        assert_eq!(s.materials.len(), 1);
        assert!(s.materials[0].maps[0].is_some());
        assert_eq!(s.materials[0].color, [1.0; 4], "{name}");
        let roughness = s.materials[0].roughness;
        // A Lambert material does not have one.
        assert!(name == "tube.dae" || (roughness - 0.6).abs() < 0.01);
        assert_eq!(s.images.len(), 1);
        if ["tube-packed.fbx", "tube.usdz"].contains(&name) {
            assert_eq!(s.images[0].bytes, read("tube.png"));
        } else {
            assert_eq!(s.images[0].file, "tube.png");
        }
    }
}

#[test]
fn a_usd_is_put_together_from_its_layers() {
    let main = br##"#usda 1.0
( metersPerUnit = 1
  upAxis = "Z" )
def Xform "A" ( references = @parts/a tube.usda@</root> ) {}
def Xform "B" ( references = @parts/a tube.usda@</root> )
{
    double3 xformOp:translate = (3, 0, 0)
    uniform token[] xformOpOrder = ["xformOp:translate"]
}
"##;
    let deps = miru3d_import_usd::deps("main.usda", main);
    assert_eq!(deps, ["parts/a tube.usda"]);
    assert!(miru3d_import_usd::deps(&deps[0], &read("tube.usda")).is_empty());
    let mut files = Files::from([("main.usda".into(), main.to_vec())]);
    // Without the other layer there is nothing, or a reason.
    let _ = miru3d_import_usd::convert("main.usda", &files);
    files.insert(deps[0].clone(), read("tube.usda"));
    let s = open(miru3d_import_usd::convert("main.usda", &files).unwrap().glb);
    assert_eq!(s.counts(), [0, 0, 2 * 116]);
    assert_eq!(s.images[0].file, "parts/tube.png");
}

#[test]
fn a_dae_may_have_weights_without_a_name() {
    let text = String::from_utf8(read("tube.dae")).unwrap();
    let (start, output) = text.split_once(r#"<source id="widen-output">"#).unwrap();
    let param = output.find("<param ").unwrap();
    let end = param + output[param..].find("/>").unwrap() + 2;
    let (before, after) = (&output[..param], &output[end..]);
    let nameless =
        format!(r#"{start}<source id="widen-output">{before}<param type="float"/>{after}"#);
    assert_ne!(text, nameless);
    let made = |text: String| {
        let image = ("tube.png".into(), read("tube.png"));
        let files = Files::from([("tube.dae".into(), text.into_bytes()), image]);
        let done = miru3d_import_dae::convert("tube.dae", &files).unwrap();
        assert!(done.skipped.is_empty(), "{:?}", done.skipped);
        done.glb
    };
    assert!(made(nameless) == made(text));
}

#[test]
fn a_rounded_usd_is_smooth_and_a_flat_one_is_not() {
    let normals = |scheme: &str| {
        let text = format!(
            r#"#usda 1.0
def Mesh "Box"
{{
    int[] faceVertexCounts = [4, 4, 4, 4, 4, 4]
    int[] faceVertexIndices = [0, 2, 3, 1, 4, 5, 7, 6, 0, 1, 5, 4, 2, 6, 7, 3, 0, 4, 6, 2, 1, 3, 7, 5]
    point3f[] points = [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)]
    uniform token subdivisionScheme = "{scheme}"
}}
"#
        );
        let files = Files::from([("a.usda".into(), text.into_bytes())]);
        let done = miru3d_import_usd::convert("a.usda", &files).unwrap();
        assert_eq!(done.skipped.contains(&"subdivision"), scheme != "none");
        let s = open(done.glb);
        assert_eq!(s.counts(), [0, 0, 12]);
        // One normal for a corner of the box, or one for every face at it
        s.primitives[0].geometry.positions.len() / 3
    };
    assert_eq!(normals("catmullClark"), 8);
    assert_eq!(normals("none"), 24);
}

#[test]
fn a_3mf_is_put_together_with_its_colors() {
    let done = convert("tube-colors.3mf", read("tube-colors.3mf")).unwrap();
    assert!(done.skipped.is_empty(), "{:?}", done.skipped);
    let s = open(done.glb);
    // Three boxes, of 10 mm
    assert_eq!(s.counts(), [0, 0, 36]);
    let (min, max) = s.bounds(&s.pose(None));
    assert!((max - min).min_element() > 0.0099, "{min} {max}");
    let clear: Vec<_> = s.materials.iter().filter(|m| m.color[3] < 1.0).collect();
    assert_eq!(clear.len(), 1);
    let red = |m: &miru3d_core::scene::Material| m.color[0] > 0.9 && m.color[1] < 0.1;
    assert!(s.materials.iter().any(red));
    assert!(s.primitives.iter().any(|p| !p.geometry.colors.is_empty()));
}

#[test]
fn a_bvh_moves_its_bones_like_the_glb() {
    let done = convert("tube.bvh", read("tube.bvh")).unwrap();
    assert!(!done.unit);
    let (s, glb) = (open(done.glb), open(read("tube.glb")));
    // One line for each of the two bones
    assert_eq!(s.counts(), [0, 2, 0]);
    assert_eq!(s.bone_count(), 2);
    let (a, b) = (s.animations[0].duration, glb.animations[0].duration);
    assert!((a - 1.0).abs() < 1e-3, "{a}");
    let joints = |s: &Scene, time| {
        let pose = s.pose(Some((0, time)));
        let of = |j: &usize| pose.world[*j];
        s.skins[0].joints.iter().map(of).collect::<Vec<_>>()
    };
    let turned = |m: &glam::Mat4| m.to_scale_rotation_translation().1;
    for time in [0.0, 0.25, 0.5, 1.0] {
        let (x, y) = (joints(&s, time), joints(&glb, time + b - a));
        // How far the upper bone has turned from the lower one
        let angle = |j: &[glam::Mat4]| turned(&j[0]).angle_between(turned(&j[1]));
        assert!((angle(&x) - angle(&y)).abs() < 2e-2, "at {time}");
    }
}

#[test]
fn a_vox_is_put_together_from_its_models() {
    let done = convert("house.vox", read("house.vox")).unwrap();
    assert_eq!((&done.format[..], done.unit), ("VOX 200", false));
    assert_eq!(done.skipped, ["hidden"]);
    let s = open(done.glb);
    let placed = s.nodes.iter().filter_map(|n| n.mesh);
    assert_eq!(placed.collect::<Vec<_>>(), [0, 1, 1]);
    // What scripts/make-vox.py says: the box, and how much is seen of every color
    let (min, max) = s.bounds(&s.pose(None));
    assert!(
        (min - Vec3::new(-10.0, 0.0, -4.0)).abs().max_element() < 1e-4,
        "{min}"
    );
    assert!(
        (max - Vec3::new(12.0, 9.0, 4.0)).abs().max_element() < 1e-4,
        "{max}"
    );
    let mut areas = std::collections::BTreeMap::new();
    for node in &s.nodes {
        let Some(mesh) = node.mesh else { continue };
        for p in &s.primitives[s.meshes[mesh].primitives.clone()] {
            let name = s.materials[p.material.unwrap()].name.clone();
            let at = |i: u32| Vec3::from_slice(&p.geometry.positions[i as usize * 3..]);
            for t in p.geometry.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(at);
                *areas.entry(name.clone()).or_insert(0.0) += (b - a).cross(c - a).length() / 2.0;
            }
        }
    }
    let expected = [
        ("Glass", 12.0),
        ("Light 4", 5.0),
        ("Metal", 210.0),
        ("Voxels", 225.0 + 6.0 + 26.0 + 166.0 + 16.0),
    ];
    let areas: Vec<_> = areas.iter().map(|(n, a)| (&n[..], *a)).collect();
    assert_eq!(areas, expected);
    // Sides next to each other are one.
    assert!(s.counts()[2] < 330, "{:?}", s.counts());
}

#[test]
fn points_are_where_the_glb_has_its_faces() {
    let glb = open(read("tube.glb"));
    for (name, format) in [("tube.pcd", "PCD"), ("tube.xyz", "XYZ")] {
        let done = convert(name, read(name)).unwrap();
        assert!(done.skipped.is_empty(), "{:?}", done.skipped);
        assert_eq!((&done.format[..], done.unit), (format, false));
        let s = open(done.glb);
        let points = s.primitives[0].geometry.positions.len() / 3;
        assert_eq!(s.counts(), [points, 0, 0]);
        assert!(points > 3000, "{points}");
        same_box(&s, &glb, None, name);
        // The image has red on the lower left, and blue above it.
        let g = &s.primitives[0].geometry;
        let colors: BTreeSet<_> = g
            .colors
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| c.map(|v| v as u8))
            .collect();
        let four = [[1, 0, 0, 1], [0, 1, 0, 1], [0, 0, 1, 1], [1, 1, 0, 1]];
        assert_eq!(colors, BTreeSet::from(four));
    }
}

/// Every file gets a scene or a reason, and the scene can be drawn.
fn attempt(name: &str, bytes: Vec<u8>) -> Result<(), Failure> {
    let done = convert(name, bytes)?;
    if let Ok(s) = Loader::new(done.glb).and_then(Loader::finish) {
        s.bounds(&s.pose((!s.animations.is_empty()).then_some((0, 0.5))));
    }
    Ok(())
}

fn never_panics(name: &str, codes: &[Code], times: usize) {
    never_panic_as(name, read(name), codes, times);
}

fn never_panic_as(name: &str, file: Vec<u8>, codes: &[Code], times: usize) {
    for end in (0..file.len()).step_by(1 + file.len() / 1000) {
        if let Err(e) = attempt(name, file[..end].to_vec()) {
            assert!(codes.contains(&e.code), "{name} up to {end}: {e}");
        }
    }
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 8) as usize
    };
    for _ in 0..times {
        let mut bad = file.clone();
        for _ in 0..1 + random() % 4 {
            let (at, digit) = (random() % bad.len(), random());
            bad[at] = if bad[at].is_ascii_digit() {
                b'0' + (digit % 10) as u8
            } else {
                digit as u8
            };
        }
        let _ = attempt(name, bad);
    }
}

#[test]
fn a_broken_fbx_never_panics() {
    never_panics(
        "tube.fbx",
        &[Code::Truncated, Code::Broken, Code::Empty, Code::Format],
        1500,
    );
}

const REASONS: [Code; 6] = [
    Code::Truncated,
    Code::Broken,
    Code::Empty,
    Code::Format,
    Code::Missing,
    Code::TooLarge,
];

#[test]
fn a_broken_usd_never_panics() {
    never_panics("tube.usda", &REASONS, 1500);
    never_panics("tube.usdc", &REASONS, 1500);
    never_panics("tube.usdz", &REASONS, 1500);
}

#[test]
fn a_broken_dae_never_panics() {
    never_panics("tube.dae", &REASONS, 1500);
}

#[test]
fn a_broken_3mf_never_panics() {
    never_panics("tube.3mf", &REASONS, 1500);
    never_panics("tube-colors.3mf", &REASONS, 1500);
}

#[test]
fn a_broken_bvh_never_panics() {
    never_panics("tube.bvh", &REASONS, 1500);
}

#[test]
fn a_broken_vox_never_panics() {
    never_panics("house.vox", &REASONS, 1500);
}

#[test]
fn the_bones_of_mmd_hold_what_those_of_the_glb_do() {
    let glb = open(read("tube.glb"));
    for (name, format) in [("tube.pmx", "PMX 2.0"), ("tube.pmd", "PMD")] {
        let done = convert(name, read(name)).unwrap();
        assert_eq!(done.format, format);
        let s = open(done.glb);
        assert_eq!(s.bone_count(), 2);
        assert_eq!(s.images[0].file, "tube.png");
        assert_eq!(s.materials[0].color, [1.0; 4]);
        // Neither has an animation, so the upper bone is bent here.
        let bent = |s: &Scene| {
            let mut pose = s.pose(None);
            let bend = Mat4::from_translation(Vec3::Y)
                * Mat4::from_rotation_x(0.9)
                * Mat4::from_translation(Vec3::NEG_Y);
            let upper = &mut pose.world[s.skins[0].joints[1]];
            *upper = bend * *upper;
            s.bounds(&pose)
        };
        let (a, b) = (bent(&s), bent(&glb));
        let off = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max_element();
        assert!(off < 1e-3, "{name}: {a:?} {b:?}");
    }
}

#[test]
fn a_broken_pmx_never_panics() {
    never_panics("tube.pmx", &REASONS, 1500);
}

#[test]
fn a_broken_pmd_never_panics() {
    never_panics("tube.pmd", &REASONS, 1500);
}

#[test]
fn a_broken_off_never_panics() {
    never_panics("tube.off", &REASONS, 1500);
}

#[test]
fn an_amf_has_the_colors_that_are_nearest_to_a_face() {
    let text = r#"<amf unit="inch">
        <material id="5"><color><r>1</r><g>0</g><b>0</b></color></material>
        <object id="1"><mesh><vertices>
            <vertex><coordinates><x>0</x><y>0</y><z>0</z></coordinates></vertex>
            <vertex><coordinates><x>1</x><y>0</y><z>0</z></coordinates></vertex>
            <vertex><coordinates><x>0</x><y>0</y><z>1</z></coordinates></vertex>
        </vertices>
        <volume materialid="5"><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume>
        <volume materialid="5">
            <color><r>0</r><g>1</g><b>0</b><a>0.2</a></color>
            <triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle>
            <triangle><color><r>0</r><g>0</g><b>1</b></color><v1>0</v1><v2>1</v2><v3>2</v3></triangle>
        </volume></mesh></object>
        <object id="2"/>
    </amf>"#;
    let done = convert("a.amf", text.into()).unwrap();
    assert!(done.unit && done.skipped.is_empty());
    let s = open(done.glb);
    let (min, max) = s.bounds(&s.pose(None));
    let inch = Vec3::new(0.0254, 0.0254, 0.0);
    assert!((max - min - inch).abs().max_element() < 1e-6, "{min} {max}");
    let colors = |i: usize| s.primitives[i].geometry.colors.as_chunks::<4>().0;
    assert_eq!(s.primitives.len(), 2);
    assert_eq!(colors(0)[0], [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(colors(0)[3], [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(colors(1), [[0.0, 1.0, 0.0, 0.2]; 3]);
}

#[test]
fn a_broken_amf_never_panics() {
    never_panics("tube.amf", &REASONS, 1500);
}

#[test]
fn an_x3d_bends_like_the_glb() {
    let done = convert("tube.x3d", read("tube.x3d")).unwrap();
    assert_eq!(done.format, "X3D 3.3");
    let (s, glb) = (open(done.glb), open(read("tube.glb")));
    assert_eq!((s.bone_count(), s.animations.len()), (2, 1));
    let (a, b) = (s.animations[0].duration, glb.animations[0].duration);
    assert_eq!(a, 1.0);
    // In between, the GLB starts slowly and ends slowly.
    for time in [0.0, 0.5, 1.0] {
        let mut wide = glb.pose(Some((0, time + b - a)));
        // It has no morph target.
        wide.weights.iter_mut().flatten().for_each(|w| *w = 0.0);
        let (x, y) = (s.bounds(&s.pose(Some((0, time)))), glb.bounds(&wide));
        let off = (x.0 - y.0).abs().max((x.1 - y.1).abs()).max_element();
        assert!(off < 2e-2, "at {time}: {x:?} {y:?}");
    }
    assert_eq!(s.images[0].file, "tube.png");
    assert_eq!(s.materials[0].color, [1.0; 4]);
}

#[test]
fn a_vrml_turns_around_its_centers() {
    let done = convert("tube.wrl", read("tube.wrl")).unwrap();
    assert_eq!(done.format, "VRML 2.0");
    let s = open(done.glb);
    assert_eq!((s.bone_count(), s.animations.len()), (0, 1));
    assert_eq!(s.animations[0].duration, 1.0);
    let (min, max) = s.bounds(&s.pose(Some((0, 1.0))));
    let lies = [Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 2.0)];
    let off = (min - lies[0]).abs().max((max - lies[1]).abs());
    assert!(off.max_element() < 1e-3, "{min} {max}");
    assert_eq!(s.images.len(), 1);
    assert_eq!(s.images[0].file, "tube.png");
}

/// How large it is, and how many points, lines and triangles it has
#[track_caller]
fn measure(text: &str) -> (Vec3, Vec3, [usize; 3]) {
    let done = convert("a.wrl", format!("#VRML V2.0 utf8\n{text}").into()).unwrap();
    let s = open(done.glb);
    let (min, max) = s.bounds(&s.pose(None));
    (min, max, s.counts())
}

#[test]
fn the_shapes_of_x3d_have_their_size_and_look_out() {
    for (geometry, half, triangles) in [
        ("Box { size 2 4 6 }", [1.0, 2.0, 3.0], 12),
        ("Sphere { radius 2 }", [2.0; 3], 2 * 32 * 16),
        (
            "Cylinder { radius 1 height 6 }",
            [1.0, 3.0, 1.0],
            2 * 32 + 2 * 30,
        ),
        (
            "Cylinder { top FALSE bottom FALSE }",
            [1.0, 1.0, 1.0],
            2 * 32,
        ),
        (
            "Cone { bottomRadius 2 height 2 }",
            [2.0, 1.0, 2.0],
            2 * 32 + 30,
        ),
        (
            "Extrusion { spine [ 0 -1 0, 0 1 0 ] }",
            [1.0, 1.0, 1.0],
            8 + 4,
        ),
        (
            "Extrusion { spine [ -2 0 0, 2 0 0 ] scale .5 .5 }",
            [2.0, 0.5, 0.5],
            8 + 4,
        ),
        (
            "Extrusion { spine [ -1 0 0, 1 0 0 ] orientation 0 1 0 1.5707963 }",
            [1.0; 3],
            12,
        ),
        (
            // An L, whose corner has the outline halfway between both directions
            "Extrusion { beginCap FALSE endCap FALSE spine [ 0 -2 0, 0 2 0, 4 2 0 ] scale .1 .1 }",
            [4.0, 2.0, 0.1],
            2 * 8,
        ),
    ] {
        let text = format!("Shape {{ geometry {geometry} }}");
        let (min, max, counts) = measure(&text);
        assert_eq!(counts, [0, 0, triangles], "{geometry}");
        if triangles != 2 * 8 {
            let off = (max - Vec3::from(half))
                .abs()
                .max((min + Vec3::from(half)).abs());
            assert!(off.max_element() < 1e-4, "{geometry}: {min} {max}");
        } else {
            assert!(
                (max.x - 4.0).abs() < 1e-4 && (min.y + 2.0).abs() < 1e-4,
                "{min} {max}"
            );
            continue;
        }
        // All of its triangles go around counterclockwise, seen from outside.
        let done = convert("a.wrl", format!("#VRML V2.0 utf8\n{text}").into()).unwrap();
        let s = open(done.glb);
        let g = &s.primitives[0].geometry;
        let at = |i: u32| Vec3::from_slice(&g.positions[i as usize * 3..][..3]);
        for t in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(at);
            let normal = (b - a).cross(c - a);
            assert!(normal.dot(a + b + c) >= -1e-5, "{geometry}: {a} {b} {c}");
        }
    }
}

#[test]
fn the_other_shapes_of_x3d_are_read() {
    let coord = "coord Coordinate { point [ 0 0 0, 1 0 0, 0 1 0, 1 1 0, 0 2 0 ] }";
    for (geometry, counts) in [
        (
            "ElevationGrid { xDimension 3 zDimension 2 height [ 0 1 2 3 4 5 ] creaseAngle 1 }",
            [0, 0, 4],
        ),
        (
            &format!("IndexedTriangleStripSet {{ {coord} index [ 0 1 2 3 4 -1 0 1 2 ] }}"),
            [0, 0, 4],
        ),
        (
            &format!("TriangleFanSet {{ {coord} fanCount [ 5 ] }}"),
            [0, 0, 3],
        ),
        (
            &format!("IndexedQuadSet {{ {coord} index [ 0 1 3 2 ] }}"),
            [0, 0, 2],
        ),
        (&format!("TriangleSet {{ {coord} }}"), [0, 0, 1]),
        (
            &format!("IndexedLineSet {{ {coord} coordIndex [ 0 1 3 -1 2 4 -1 ] }}"),
            [0, 3, 0],
        ),
        (
            &format!("LineSet {{ {coord} vertexCount [ 2 3 ] }}"),
            [0, 3, 0],
        ),
        (
            &format!("LineSet {{ {coord} vertexCount [ 0 1 2 9 ] }}"),
            [0, 2, 0],
        ),
        (
            &format!("PointSet {{ {coord} color Color {{ color [ 1 0 0 ] }} }}"),
            [5, 0, 0],
        ),
    ] {
        let (.., found) = measure(&format!("Shape {{ geometry {geometry} }}"));
        assert_eq!(found, counts, "{geometry}");
    }
}

#[test]
fn what_is_not_shown_of_a_vrml_is_told() {
    let text = "#VRML V2.0 utf8
        PROTO Mine [] { Shape { geometry Box {} } }
        Mine {}
        PointLight {}
        DEF Same Shape { geometry Box {} appearance Appearance { material Material { transparency .5 } } }
        Switch { whichChoice 0 choice [ USE Same, Shape { geometry Sphere {} } ] }
        LOD { level [ USE Same, Shape { geometry Text { string \"a\" } } ] }
        DEF T TimeSensor {} DEF C ColorInterpolator {}
        ROUTE T.fraction_changed TO C.set_fraction
        ROUTE C.value_changed TO M.set_diffuseColor";
    let done = convert("a.wrl", text.into()).unwrap();
    let all = ["animations", "hidden", "lights", "lods", "parts"];
    assert_eq!(done.skipped, all);
    let s = open(done.glb);
    // One box, three times
    assert_eq!((s.meshes.len(), s.mesh_count()), (1, 3));
    assert_eq!(s.materials[0].color[3], 0.5);
    let twice = "DEF A0 Group { children Shape { geometry Box {} } }".to_owned();
    let twice = (1..40).fold(twice, |t, i| {
        format!(
            "{t}\nDEF A{i} Group {{ children [ USE A{0} USE A{0} ] }}",
            i - 1
        )
    });
    let e = convert("a.wrl", format!("#VRML V2.0 utf8\n{twice}").into());
    assert_eq!(e.err().unwrap().code, Code::TooLarge);
}

#[test]
fn an_x3d_hides_and_chooses_what_it_says() {
    let count = |scene: &str| {
        let text = format!("<X3D version='4.0'><Scene><Shape><Box/></Shape>{scene}</Scene></X3D>");
        let done = convert("a.x3d", text.into()).unwrap();
        (open(done.glb).counts()[2], done.skipped)
    };
    let hidden = "<Transform visible='false'><Shape><Box/></Shape></Transform>";
    assert_eq!(count(hidden), (12, vec!["hidden"]));
    // Notes do not count, and what is not there does.
    let nodes = "<MetadataString/><Shape USE='no'/><Shape><Box/></Shape>";
    let switch = |i| count(&format!("<Switch whichChoice='{i}'>{nodes}</Switch>"));
    assert_eq!(switch(0), (12, vec!["hidden"]));
    assert_eq!(switch(1), (24, vec!["hidden"]));
    let text = "Shape { geometry Box {} } Switch { whichChoice 1 choice [ NULL Shape { geometry Box {} } ] }";
    assert_eq!(measure(text).2[2], 24);
}

/// Each of these would take minutes or gigabytes, or more of the stack than there is.
#[test]
fn small_files_that_stand_for_very_much_are_refused() {
    let start = std::time::Instant::now();
    let code = |name: &str, bytes: Vec<u8>| convert(name, bytes).err().map(|e| e.code);
    let wrl = |text: String| code("a.wrl", format!("#VRML V2.0 utf8\n{text}").into());

    let chain: String = (1..5000)
        .map(|i| format!("DEF A{i} Group {{ children USE A{} }}\n", i - 1))
        .collect();
    let first = "DEF A0 Shape { geometry Box {} }";
    let deep = format!("Switch {{ whichChoice -1 choice [ {first} {chain} ] }} USE A4999");
    let small = std::thread::Builder::new().stack_size(1 << 20);
    let deep = format!("#VRML V2.0 utf8\n{deep}");
    let deep = small.spawn(move || convert("a.wrl", deep.into()).err().unwrap());
    assert_eq!(deep.unwrap().join().unwrap().code, Code::TooLarge);

    let n = 6000;
    let clocks = "DEF C TimeSensor {}\n".repeat(n);
    let routes = "ROUTE C.fraction TO I.f\nROUTE I.value TO X.t\n".repeat(n);
    let box_ = "Shape { geometry Box {} } DEF I PositionInterpolator {}";
    assert_eq!(
        wrl(format!("{box_}\n{clocks}{routes}")),
        Some(Code::TooLarge)
    );

    let (zeros, uses) = ("0 ".repeat(100_000), "USE A ".repeat(20_000));
    let long =
        format!("DEF A Transform {{ translation {zeros} children Shape {{ geometry Box {{}} }} }}");
    assert_eq!(wrl(format!("{long}\n{uses}")), Some(Code::TooLarge));

    let chunk = |id: &[u8], numbers: &[u32]| {
        let numbers = numbers.iter().flat_map(|n| n.to_le_bytes());
        let body: Vec<u8> = numbers.collect();
        [id, &(body.len() as u32).to_le_bytes(), &[0; 4], &body].concat()
    };
    let vox = |chunks: Vec<Vec<u8>>| {
        let head = [&b"VOX "[..], &150u32.to_le_bytes(), &chunk(b"MAIN", &[])].concat();
        code("a.vox", [head, chunks.concat()].concat())
    };
    let model = |size: u32| [chunk(b"SIZE", &[size; 3]), chunk(b"XYZI", &[1, 1 << 24])].concat();
    let groups = (0..90).map(|i| chunk(b"nGRP", &[i, 0, 2, i + 1, i + 1]));
    assert_eq!(
        vox([model(1)].into_iter().chain(groups).collect()),
        Some(Code::TooLarge)
    );
    assert_eq!(vox(vec![model(256); 256]), Some(Code::TooLarge));
    // As many as there is room for are nearly empty, and take no time.
    assert_eq!(vox(vec![model(256); 100]), None);

    // An object that holds itself, with a long name
    let data = 1u64 << 63;
    let name = 100_000;
    let mut abc = b"Ogawa\xff\0\x01\x10\0\0\0\0\0\0\0".to_vec();
    for v in [
        6,
        data,
        data,
        72,
        data,
        data,
        data,
        3,
        0,
        72,
        data | 104,
        name + 37,
    ] {
        abc.extend(v.to_le_bytes());
    }
    abc.extend((name as u32).to_le_bytes());
    abc.extend(vec![b'a'; name as usize + 33]);
    let at = abc.len() - 33;
    abc[at..].fill(0);
    assert_eq!(code("a.abc", abc), Some(Code::TooLarge));

    let fields = |v: &str| format!(" {v}").repeat(8189);
    let head = format!(
        "FIELDS x y z{}\nSIZE 8 8 8{}\nTYPE F F F{}\nCOUNT 65536 65536 65536{}\nPOINTS 1\nDATA binary\n",
        fields("a"),
        fields("8"),
        fields("F"),
        fields("65536")
    );
    assert_eq!(code("a.pcd", head.into()), Some(Code::Truncated));
    let time = start.elapsed().as_secs();
    assert!(time < 60, "{time} s");
}

#[test]
fn an_object_that_no_constellation_has_is_shown() {
    let object = |id: u32, x: u32| {
        let at = |x: u32, y: u32| {
            format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>")
        };
        let vertices = [at(x, 0), at(x + 1, 0), at(x, 1)].concat();
        format!(
            "<object id='{id}'><mesh><vertices>{vertices}</vertices><volume><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object>"
        )
    };
    let group = "<constellation id='3'><instance objectid='1'/><instance objectid='1'><deltax>9</deltax></instance></constellation>";
    let text = format!("<amf>{}{}{group}</amf>", object(1, 0), object(2, 5));
    let s = open(convert("a.amf", text.into()).unwrap().glb);
    assert_eq!(s.counts(), [0, 0, 3]);
}

#[test]
fn a_broken_x3d_never_panics() {
    never_panics("tube.x3d", &REASONS, 1500);
}

#[test]
fn a_broken_vrml_never_panics() {
    never_panics("tube.wrl", &REASONS, 500);
    // Without the packing, which finds most of what is broken
    let text = miru3d_packed_text::text(&read("tube.wrl"), &[])
        .unwrap()
        .into_owned();
    never_panic_as("tube.wrl", text.into(), &REASONS, 1500);
}

#[test]
fn an_alembic_shows_the_tube_as_it_starts() {
    let glb = open(read("tube.glb"));
    let done = convert("tube.abc", read("tube.abc")).unwrap();
    assert_eq!((&done.format[..], done.unit), ("Alembic", false));
    assert_eq!(done.skipped, ["animations"]);
    let s = open(done.glb);
    assert_eq!(
        (s.counts(), s.mesh_count(), s.bone_count()),
        (glb.counts(), 1, 0)
    );
    same_box(&s, &glb, None, "tube.abc");
    same(&corners(&s, true), &corners(&glb, true), "tube.abc");
    // The faces look out.
    let g = &s.primitives[0].geometry;
    let i = s.nodes.iter().position(|n| n.mesh.is_some()).unwrap();
    let world = s.pose(None).world[i];
    let at = |i: u32| world.transform_point3(Vec3::from_slice(&g.positions[i as usize * 3..][..3]));
    for t in g.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(at);
        let middle = (a + b + c) / 3.0 - Vec3::Y;
        assert!((b - a).cross(c - a).dot(middle) > 0.0);
    }
}

#[test]
fn an_alembic_without_normals_is_smooth() {
    // The vertices of the tube that have several normals, once it has lost those of the file
    let mut file = read("tube.abc");
    let uvs = file.windows(3).rposition(|w| w == b"\x02uv").unwrap();
    let name = uvs + file[uvs..].windows(2).position(|w| w == b"\x01N").unwrap() + 1;
    let sharp = |file: Vec<u8>| {
        let s = open(convert("tube.abc", file).unwrap().glb);
        let g = &s.primitives[0].geometry;
        let mut all: std::collections::HashMap<[u32; 3], BTreeSet<[i32; 3]>> = Default::default();
        let places = g.positions.as_chunks::<3>().0.iter();
        for (p, n) in places.zip(g.normals.as_chunks::<3>().0) {
            let normal = n.map(|v| (v * 100.0).round() as i32);
            all.entry(p.map(f32::to_bits)).or_default().insert(normal);
        }
        all.values().filter(|n| n.len() > 1).count()
    };
    assert!(sharp(file.clone()) > 0);
    file[name] = b'M';
    assert_eq!(sharp(file), 0);
}

#[test]
fn a_broken_alembic_never_panics() {
    never_panics("tube.abc", &REASONS, 1500);
}

#[test]
fn broken_points_never_panic() {
    never_panics("tube.pcd", &REASONS, 1500);
    never_panics("tube.xyz", &REASONS, 1500);
}

#[test]
fn a_broken_3ds_never_panics() {
    never_panics("tube.3ds", &REASONS, 1500);
}

#[test]
fn a_broken_obj_never_panics() {
    never_panics("tube.obj", &[Code::Broken, Code::Empty], 1500);
}

#[test]
fn a_broken_stl_never_panics() {
    never_panics("tube.stl", &[Code::Truncated], 1500);
}

#[test]
fn a_broken_ply_never_panics() {
    let codes = [Code::Truncated, Code::Broken, Code::Empty];
    never_panics("tube.ply", &codes, 1500);
}
