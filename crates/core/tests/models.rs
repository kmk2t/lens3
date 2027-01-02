//! Opens the models in fixtures/ (scripts/make-fixtures.mjs says what is in them) without a GPU.

use glam::{Mat4, Vec3};
use miru3d_core::gltf::Loader;
use miru3d_core::scene::{Animation, Material, Mode, Scene};
use miru3d_core::{Error, scene::Pose};
use std::path::PathBuf;

fn read(name: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read(dir.join(name)).unwrap()
}

fn open(file: Vec<u8>) -> Result<Scene, Error> {
    let mut loader = Loader::new(file)?;
    for job in 0..loader.draco().len() {
        let ids = loader.draco()[job].attributes.iter();
        let ids: Vec<u32> = ids.flat_map(|(_, id, n)| [*id, *n as u32]).collect();
        let data = loader.draco_data(job)?.to_vec();
        if let Ok(mut d) = miru3d_draco::decode(&data, &ids) {
            loader.provide_draco(job, d.take_indices(), d.points(), d.take_values())?;
        }
    }
    loader.finish()
}

fn code(file: Vec<u8>) -> &'static str {
    open(file).map(|_| "opened").unwrap_or_else(|e| e.code)
}

#[track_caller]
fn near(a: Vec3, b: [f32; 3]) {
    assert!((a - Vec3::from(b)).abs().max_element() < 1e-3, "{a} {b:?}");
}

#[track_caller]
fn box_is(scene: &Scene, pose: &Pose, min: [f32; 3], max: [f32; 3]) {
    let b = scene.bounds(pose);
    near(b.0, min);
    near(b.1, max);
}

#[test]
fn bones_under_a_scale_of_100() {
    let s = open(read("bones.glb")).unwrap();
    box_is(&s, &s.pose(None), [-0.5, 0.0, -0.25], [0.5, 2.5, 0.25]);
    assert_eq!(s.counts(), [0, 0, 12]);
    assert_eq!((s.mesh_count(), s.bone_count()), (1, 2));
    assert_eq!(s.format, "GLB");
}

#[test]
fn every_way_to_store_the_quad_gives_the_same_shape() {
    for name in [
        "quad.glb",
        "webp.glb",
        "ktx2.glb",
        "draco.glb",
        "meshopt.glb",
        "old-material.glb",
        "sparse.glb",
        "data.gltf",
    ] {
        let s = open(read(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        box_is(&s, &s.pose(None), [-1.0, -1.0, 0.0], [1.0, 1.0, 0.0]);
        assert_eq!(s.counts(), [0, 0, 2], "{name}");
        assert!(s.ignored.is_empty(), "{name}: {:?}", s.ignored);
        assert_eq!(s.images.len(), 1, "{name}");
        assert!(!s.images[0].bytes.is_empty(), "{name}");
        // The corner at (-1, 1) has the upper left of the image, however the file is packed.
        let g = &s.primitives[0].geometry;
        let map = s.materials[0].maps[0].unwrap();
        let corner = |p: &[f32; 3]| p[0] < 0.0 && p[1] > 0.0;
        let at = g
            .positions
            .as_chunks::<3>()
            .0
            .iter()
            .position(corner)
            .unwrap();
        let uv = [
            g.uvs[at * 2] * map.matrix[0],
            g.uvs[at * 2 + 1] * map.matrix[3],
        ];
        assert!(uv.iter().all(|v| v.abs() < 1e-3), "{name}: {uv:?}");
        let up = g.normals.as_chunks::<3>().0.iter().all(|n| n[2] > 0.99);
        assert!(up, "{name}");
    }
}

#[test]
fn the_old_material_keeps_its_own_values() {
    let s = open(read("old-material.glb")).unwrap();
    assert_eq!(s.materials[0].specular, Some([0.0; 3]));
}

#[test]
fn glass_has_the_values_of_the_file_or_those_of_the_format() {
    let s = open(read("glass.glb")).unwrap();
    let [thin, thick, _, tinted, mapped, straight, stripes] = &s.materials[..] else {
        panic!("{} materials", s.materials.len());
    };
    assert_eq!((thin.glass, thin.ior), ([1.0, 0.0, 0.0], 1.5));
    assert_eq!((thick.glass, thick.tint), ([1.0, 0.5, 0.0], [1.0; 3]));
    assert_eq!(
        (tinted.glass, tinted.tint),
        ([1.0, 0.5, 2.0], [0.9, 0.2, 0.2])
    );
    let maps = |m: &Material| [8, 9].map(|i| m.maps[i].is_some());
    assert_eq!(
        [thick, mapped, tinted].map(maps),
        [[false; 2], [true, false], [false, true]]
    );
    assert_eq!((straight.ior, straight.f0(), thin.f0()), (1.0, 0.0, 0.04));
    assert_eq!(stripes.glass[0], 0.0);
}

#[test]
fn other_files_are_asked_for() {
    let mut loader = Loader::new(read("outside/outside.gltf")).unwrap();
    assert_eq!(loader.needs(), ["outside.bin"]);
    loader.provide("outside.bin", read("outside/outside.bin"));
    assert!(loader.needs().is_empty());
    let s = loader.finish().unwrap();
    assert_eq!(s.counts(), [0, 0, 2]);
    // An image does not stop the shape. The page looks for it afterwards.
    assert_eq!(s.images[0].file, "images/four colors.png");

    let e = open(read("outside/outside.gltf")).err().unwrap();
    assert_eq!((e.code, e.detail.as_str()), ("missing", "outside.bin"));
}

fn at(s: &Scene, node: usize, animation: usize, time: f32) -> Mat4 {
    s.pose(Some((animation, time))).world[node]
}

#[test]
fn animations_have_the_values_of_their_curves() {
    let s = open(read("moves.glb")).unwrap();
    let all: Vec<(&str, f32)> = s
        .animations
        .iter()
        .map(|a: &Animation| (a.name.as_str(), a.duration))
        .collect();
    assert_eq!(all, [("all", 2.0), ("first only", 1.0)]);
    let y = |node, time| at(&s, node, 0, time).w_axis.y;
    for (node, expected) in [
        // Linear, step, cubic: at 0, 0.5, 1, 1.5, 2 and after the end
        (0, [0.0, 1.0, 2.0, 1.5, 1.0, 1.0]),
        (1, [0.0, 0.0, 2.0, 2.0, 1.0, 1.0]),
        (2, [0.0, 1.25, 2.0, 2.0, 1.0, 1.0]),
    ] {
        let got = [0.0, 0.5, 1.0, 1.5, 2.0, 9.0].map(|t| y(node, t));
        let same = got.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(same, "node {node}: {got:?}");
    }
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let x_axis = |time| at(&s, 3, 0, time).x_axis.truncate();
    near(x_axis(0.5), [half, half, 0.0]);
    near(x_axis(1.0), [0.0, 1.0, 0.0]);
    near(x_axis(1.5), [-half, half, 0.0]);
    // The second animation leaves the others where the file has them.
    near(at(&s, 0, 1, 0.5).w_axis.truncate(), [-4.0, 1.5, 0.0]);
    near(at(&s, 1, 1, 0.5).w_axis.truncate(), [-2.0, 0.0, 0.0]);
}

#[test]
fn morph_targets_follow_the_animation() {
    let s = open(read("moves.glb")).unwrap();
    let pose = s.pose(Some((0, 1.5)));
    assert_eq!(pose.weights[4], [0.75, 0.5]);
    let shape = &s.primitives[4].geometry;
    let (positions, _) = shape.morphed(&pose.weights[4]);
    near(Vec3::from_slice(&positions), [-0.4 + 0.5, -0.4 + 1.5, 0.0]);
    // The size of the model is measured with them.
    let (_, max) = s.bounds(&pose);
    assert!((max.x - 4.9).abs() < 1e-3, "{max}");
}

#[test]
fn an_editor_moves_nodes_from_outside() {
    let up = Some(Mat4::from_translation(Vec3::new(0.0, 5.0, 0.0)));
    let mut s = open(read("moves.glb")).unwrap();
    s.nodes[1].moved = up;
    // The animation goes on inside the move.
    near(at(&s, 1, 0, 1.5).w_axis.truncate(), [-2.0, 7.0, 0.0]);
    near(at(&s, 0, 0, 0.5).w_axis.truncate(), [-4.0, 1.0, 0.0]);
    // It is in the space of the parent, which is scaled by 100 here. Bones take the shape along.
    let mut s = open(read("bones.glb")).unwrap();
    s.nodes[1].moved = Some(Mat4::from_translation(Vec3::new(0.0, 0.05, 0.0)));
    box_is(&s, &s.pose(None), [-0.5, 5.0, -0.25], [0.5, 7.5, 0.25]);
}

#[test]
fn files_that_are_cut_off_say_so() {
    let glb = read("quad.glb");
    for end in [0, 3, 11, 19, 200, glb.len() - 1] {
        let expected = if end < 4 { "format" } else { "truncated" };
        assert_eq!(code(glb[..end].to_vec()), expected, "{end}");
    }
    let gltf = read("data.gltf");
    assert_eq!(code(gltf[..gltf.len() / 2].to_vec()), "truncated");
}

#[test]
fn other_files_have_a_reason() {
    assert_eq!(code(b"\x89PNG\r\n\x1a\nxxxxxxxxxxxxxxx".to_vec()), "format");
    assert_eq!(code(b"o box\nv 0 0 0\n".to_vec()), "format");
    assert_eq!(code(b"{\"name\": \"x\"}".to_vec()), "format");
    let with = |rest: &str| format!("{{\"asset\":{{\"version\":\"2.0\"}}{rest}}}").into_bytes();
    assert_eq!(code(br#"{"asset":{"version":"1.0"}}"#.to_vec()), "version");
    assert_eq!(code(with("")), "empty");
    // The numbers are outside of the data.
    let far = r#","buffers":[{"byteLength":4,"uri":"data:,abcd"}],
        "bufferViews":[{"buffer":0,"byteLength":4000}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":300,"type":"VEC3"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"nodes":[{"mesh":0}]"#;
    assert!(["broken", "truncated"].contains(&code(with(far))));
    // More memory than there is.
    let huge = r#","accessors":[{"componentType":5126,"count":999999999,"type":"VEC3"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"nodes":[{"mesh":0}]"#;
    assert_eq!(code(with(huge)), "too-large");
    // Nodes that are their own parents.
    let ring = r#","nodes":[{"children":[1]},{"children":[0]}]"#;
    assert!(["broken", "empty"].contains(&code(with(ring))));
}

/// An accessor without data stands for zeros, so a file of a few hundred bytes can ask for any
/// amount of memory. It is refused before the memory is taken: in the browser, running out of it
/// stops the WASM for good.
#[test]
fn a_few_bytes_cannot_ask_for_all_memory() {
    let accessors = r#"{"componentType":5126,"count":80000000,"type":"VEC3"},
        {"componentType":5126,"count":60000000,"type":"VEC4"},
        {"componentType":5126,"count":14000000,"type":"MAT4"},
        {"componentType":5126,"count":250000000,"type":"SCALAR"},
        {"componentType":5126,"count":3,"type":"VEC3"}"#;
    let with = |attributes: &str, rest: &str| {
        format!(
            r#"{{"asset":{{"version":"2.0"}},"accessors":[{accessors}],"nodes":[{{"mesh":0,
            "skin":0}}],"meshes":[{{"primitives":[{{"attributes":{{{attributes}}}{rest}}}"#
        )
        .into_bytes()
    };
    let many = |one: &str| vec![one; 400].join(",");
    let started = std::time::Instant::now();

    let all = r#""POSITION":0,"NORMAL":0,"COLOR_0":1,"JOINTS_0":1,"WEIGHTS_0":1"#;
    assert_eq!(code(with(all, "}]}]")), "too-large");
    assert_eq!(code(with(r#""POSITION":4"#, "}]}]")), "opened");

    let targets = format!(r#","targets":[{}]}}]}}]"#, many(r#"{"POSITION":0}"#));
    assert_eq!(code(with(r#""POSITION":4"#, &targets)), "too-large");
    let skin = r#"{"joints":[0],"inverseBindMatrices":2}"#;
    let skins = format!(r#"}}]}}],"skins":[{}]"#, many(skin));
    assert_eq!(code(with(r#""POSITION":4"#, &skins)), "too-large");
    let channel = r#"{"sampler":0,"target":{"node":0,"path":"weights"}}"#;
    let animation = format!(
        r#"}}]}}],"animations":[{{"samplers":[{{"input":3,"output":3}}],"channels":[{channel}]}}]"#
    );
    assert_eq!(code(with(r#""POSITION":4"#, &animation)), "too-large");
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
fn what_grows_while_it_is_read_is_counted_first() {
    let open = |accessors: &str, primitive: &str, rest: &str| {
        code(
            format!(
                r#"{{"asset":{{"version":"2.0"}},"accessors":[
                {{"componentType":5126,"count":3,"type":"VEC3"}},{accessors}],
                "meshes":[{{"primitives":[{{"attributes":{{{primitive}}}]}}]{rest}}}"#
            )
            .into_bytes(),
        )
    };
    let started = std::time::Instant::now();

    let indices = r#"{"componentType":5125,"count":90000000,"type":"SCALAR"}"#;
    let nodes = r#","nodes":[{"mesh":0}]"#;
    for mode in [5, 6] {
        let strip = format!(r#""POSITION":0}},"indices":1,"mode":{mode}"#);
        assert_eq!(open(indices, &strip, nodes), "too-large", "{mode}");
    }
    let small = r#"{"componentType":5125,"count":4,"type":"SCALAR"}"#;
    assert_eq!(
        open(small, r#""POSITION":0},"indices":1,"mode":5"#, nodes),
        "opened"
    );

    let sparse = r#"{"componentType":5126,"count":3,"type":"VEC3","sparse":{"count":900000000,
        "indices":{"bufferView":0,"componentType":5125},"values":{"bufferView":0}}}"#;
    assert_eq!(open(sparse, r#""POSITION":1}"#, nodes), "broken");

    let large = r#"{"componentType":5126,"count":3000000,"type":"VEC3"},
        {"componentType":5126,"count":3000000,"type":"VEC4"}"#;
    let skinned = r#""POSITION":1,"JOINTS_0":2,"WEIGHTS_0":2}"#;
    let many = vec![r#"{"mesh":0,"skin":0}"#; 20000].join(",");
    let rest = format!(r#","nodes":[{many}],"skins":[{{"joints":[0]}}]"#);
    assert_eq!(open(large, skinned, &rest), "opened");
    assert!(started.elapsed().as_secs() < 30, "{:?}", started.elapsed());
}

#[test]
fn many_nodes_cannot_show_many_parts_each() {
    let file = |parts: usize, nodes: usize| {
        let parts = vec![r#"{"attributes":{"POSITION":0},"mode":0}"#; parts].join(",");
        let nodes = vec![r#"{"mesh":0}"#; nodes].join(",");
        format!(
            r#"{{"asset":{{"version":"2.0"}},
            "accessors":[{{"componentType":5126,"count":1,"type":"VEC3"}}],
            "meshes":[{{"primitives":[{parts}]}}],"nodes":[{nodes}]}}"#
        )
        .into_bytes()
    };
    assert_eq!(code(file(300, 300)), "opened");
    assert_eq!(code(file(5000, 5000)), "too-large");
}

#[test]
fn the_box_of_a_large_shape_on_many_nodes_does_not_read_every_point() {
    let points = 200_000;
    let mut bin = vec![0u8; points * 12];
    for (at, v) in [1f32, 2.0, 3.0, 5.0].iter().enumerate() {
        bin[at * 4..at * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    let many = |one: &str, last: &str| [vec![one; 150].join(","), last.to_string()].join(",");
    // Turned by 45 degrees. No point of it is as far to the left, or as high, as the corners of its box.
    let turned = r#"{"mesh":0,"rotation":[0,0,0.38268343,0.9238795]}"#;
    let corner = std::f32::consts::SQRT_2;
    let opened = |nodes: &str| open(glb(&bin, points, r#""POSITION":0"#, nodes, "")).unwrap();
    // The others are not turned and need no points, so there is time for those of this one.
    let scene = opened(&many(r#"{"mesh":0}"#, turned));
    let (low, high) = ([-1.0 / corner, 0.0, 0.0], [5.0, 5.0 / corner, 3.0]);
    box_is(&scene, &scene.pose(None), low, high);
    let scene = opened(&many(turned, turned));
    let (low, high) = ([-corner, 0.0, 0.0], [5.0 / corner, 7.0 / corner, 3.0]);
    box_is(&scene, &scene.pose(None), low, high);

    // One that bends has no box of its own to stand for it. Of the last one, the first point is
    // still read, and the second one, which is further to the right, is not.
    let one = 1f32.to_le_bytes();
    bin.extend((0..points).flat_map(|_| [one, [0; 4], [0; 4], [0; 4]].concat()));
    let last = r#"{"mesh":0,"skin":1},{"translation":[10,0,0]}"#;
    let nodes = many(r#"{"mesh":0,"skin":0}"#, last);
    let skinned = r#""POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2"#;
    let skins = r#","skins":[{"joints":[0]},{"joints":[151]}]"#;
    let scene = open(glb(&bin, points, skinned, &nodes, skins)).unwrap();
    box_is(&scene, &scene.pose(None), [0.0, 0.0, 0.0], [11.0, 2.0, 3.0]);
}

#[test]
fn parts_read_only_their_own_of_the_vertices_that_they_share() {
    // Whole, these would be 12 GB.
    let part = r#"{"attributes":{"POSITION":0},"indices":1}"#;
    let file = format!(
        r#"{{"asset":{{"version":"2.0"}},"nodes":[{{"mesh":0}}],"accessors":[
        {{"componentType":5126,"count":1000000,"type":"VEC3"}},
        {{"componentType":5125,"count":3,"type":"SCALAR"}}],
        "meshes":[{{"primitives":[{}]}}]}}"#,
        vec![part; 1000].join(",")
    );
    let scene = open(file.into_bytes()).unwrap();
    assert_eq!(scene.primitives.len(), 1000);
    assert_eq!(scene.primitives[0].geometry.positions, [0.0; 3]);
}

#[test]
fn a_part_of_the_vertices_is_the_same_as_in_the_whole() {
    let floats = |all: &[f32]| -> Vec<u8> { all.iter().flat_map(|v| v.to_le_bytes()).collect() };
    let places: Vec<f32> = (0..24).map(|v| v as f32).collect();
    let colors: Vec<u8> = (0..8).flat_map(|v| [v * 30, 255, 0, 9]).collect();
    let moved = floats(&[0.0, 0.0, 7.0]);
    let bin = [floats(&places), colors, vec![6, 2, 3, 6, 0, 0, 0, 0], moved].concat();
    let data: String = bin.iter().map(|b| format!("%{b:02x}")).collect();
    let part = |indices: usize| {
        format!(
            r#"{{"attributes":{{"POSITION":0,"COLOR_0":1,"NORMAL":5}},"indices":{indices},
            "targets":[{{"POSITION":2}}]}}"#
        )
    };
    let file = format!(
        r#"{{"asset":{{"version":"2.0"}},"nodes":[{{"mesh":0}}],
        "buffers":[{{"byteLength":{},"uri":"data:,{data}"}}],
        "bufferViews":[{{"buffer":0,"byteLength":96}},
            {{"buffer":0,"byteOffset":96,"byteLength":32,"byteStride":4}},
            {{"buffer":0,"byteOffset":128,"byteLength":8}},
            {{"buffer":0,"byteOffset":136,"byteLength":12}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3"}},
            {{"bufferView":1,"componentType":5121,"normalized":true,"count":8,"type":"VEC3"}},
            {{"componentType":5126,"count":8,"type":"VEC3","sparse":{{"count":1,
                "indices":{{"bufferView":2,"byteOffset":3,"componentType":5121}},
                "values":{{"bufferView":3}}}}}},
            {{"bufferView":2,"componentType":5121,"count":3,"type":"SCALAR"}},
            {{"componentType":5121,"count":9,"type":"SCALAR"}},
            {{"bufferView":0,"componentType":5126,"count":7,"type":"VEC3"}}],
        "meshes":[{{"primitives":[{},{}]}}]}}"#,
        bin.len(),
        part(3),
        part(4)
    );
    let scene = open(file.into_bytes()).unwrap();
    let [some, all] = [0, 1].map(|i| &scene.primitives[i].geometry);
    assert_eq!(
        (&some.indices[..], all.positions.len()),
        (&[0, 1, 2][..], 24)
    );
    for (new, old) in [6, 2, 3].into_iter().enumerate() {
        let of = |v: &[f32], i: usize, n: usize| v[i * n..i * n + n].to_vec();
        assert_eq!(of(&some.positions, new, 3), of(&all.positions, old, 3));
        assert_eq!(of(&some.colors, new, 4), of(&all.colors, old, 4));
    }
    assert!((some.colors[0] - 180.0 / 255.0).abs() < 1e-6);
    assert_eq!((some.targets[0].at[0], all.targets[0].at[0]), (0, 6));
    assert_eq!(some.targets[0].positions, all.targets[0].positions);
    // There are fewer of these than vertices.
    assert!(some.normals.is_empty() && all.normals.is_empty());
}

/// A GLB of one shape of points, with the place of each in `bin` and then a weight of four numbers
fn glb(bin: &[u8], points: usize, attributes: &str, nodes: &str, rest: &str) -> Vec<u8> {
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],
        "bufferViews":[{{"buffer":0,"byteLength":{}}},
            {{"buffer":0,"byteOffset":{},"byteLength":{}}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":{points},"type":"VEC3"}},
            {{"componentType":5121,"count":{points},"type":"VEC4"}},
            {{"bufferView":1,"componentType":5126,"count":{points},"type":"VEC4"}}],
        "meshes":[{{"primitives":[{{"attributes":{{{attributes}}},"mode":0}}]}}],
        "nodes":[{nodes}]{rest}}}"#,
        bin.len(),
        points * 12,
        points * 12,
        bin.len() - points * 12,
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let mut file = vec![];
    let total = 28 + json.len() + bin.len();
    for part in [0x46546c67, 2, total, json.len(), 0x4e4f534a] {
        file.extend((part as u32).to_le_bytes());
    }
    file.extend(json);
    file.extend((bin.len() as u32).to_le_bytes());
    file.extend(0x004e4942u32.to_le_bytes());
    file.extend(bin);
    file
}

#[test]
fn broken_bytes_never_panic() {
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        (seed >> 8) as usize
    };
    for name in [
        "quad.glb",
        "draco.glb",
        "meshopt.glb",
        "sparse.glb",
        "bones.glb",
        "moves.glb",
    ] {
        let file = read(name);
        for end in (0..file.len()).step_by(3) {
            assert!(open(file[..end].to_vec()).is_err(), "{name} {end}");
        }
        for _ in 0..3000 {
            let mut bad = file.clone();
            for _ in 0..1 + random() % 4 {
                let (at, digit) = (random() % bad.len(), random());
                // In the JSON, digits do more harm than letters.
                bad[at] = if bad[at].is_ascii_digit() {
                    b'0' + (digit % 10) as u8
                } else {
                    digit as u8
                };
            }
            if let Ok(s) = open(bad) {
                s.bounds(&s.pose(Some((0, 0.7))));
            }
        }
    }
}

#[test]
fn points_and_lines_are_counted_apart() {
    let gltf = r#"{"asset":{"version":"2.0"},
        "buffers":[{"byteLength":36,"uri":"data:;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA"}],
        "bufferViews":[{"buffer":0,"byteLength":36}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}],
        "meshes":[{"primitives":[{"mode":0,"attributes":{"POSITION":0}},{"mode":2,"attributes":{"POSITION":0}},{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0},{"mesh":0,"translation":[5,0,0]}]}"#;
    let s = open(gltf.into()).unwrap();
    assert_eq!(s.counts(), [6, 6, 2]);
    assert_eq!(s.primitives[1].geometry.mode, Mode::Lines);
    box_is(&s, &s.pose(None), [0.0; 3], [6.0, 1.0, 0.0]);
}

#[test]
fn brings_the_splats_of_all_nodes_together() {
    let bytes = std::fs::read("../../fixtures/splats.glb").unwrap();
    let loader = Loader::new(bytes.clone()).unwrap();
    assert!(loader.has_splats());
    let scene = loader.finish().unwrap();
    assert_eq!(scene.splats.degree, 3);
    assert_eq!(scene.splat_nodes, [0, 1]);
    let parts: Vec<usize> = scene.splats.parts().collect();
    assert_eq!(parts, [0, 0, 0, 0, 1, 1, 1]);
    assert_eq!((scene.counts(), scene.mesh_count()), ([0, 0, 0], 2));
    let (min, max) = scene.bounds(&scene.pose(None));
    assert!(min.abs_diff_eq(Vec3::new(-1.0, -1.0, -0.5), 1e-5));
    assert!(max.abs_diff_eq(Vec3::new(1.0, 2.0, 0.5), 1e-5));

    // Without all of their numbers they are points, as for readers that do not know splats.
    let text = String::from_utf8_lossy(&bytes);
    let at = text.find("KHR_gaussian_splatting:SCALE").unwrap();
    let mut points = bytes.clone();
    points[at] = b'_';
    let scene = Loader::new(points).unwrap().finish().unwrap();
    assert_eq!((scene.counts(), scene.splats.len()), ([4, 0, 0], 3));
}
