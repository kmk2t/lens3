//! What a file from someone else may take: small files that become very large, and what is left of
//! the memory that `Limits` allow.

use miru3d_glb_writer::{Code, Converted, Failure, Limits};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::PathBuf;

/// Counts what the thread of a test has, and the most that it had.
struct Counting;

thread_local! {
    static NOW: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<isize> = const { Cell::new(0) };
}

fn more(bytes: usize) {
    let now = NOW.get() + bytes as isize;
    NOW.set(now);
    PEAK.set(PEAK.get().max(now));
}
fn less(bytes: usize) {
    NOW.set(NOW.get() - bytes as isize);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        more(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        more(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        less(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        more(size);
        less(l.size());
        unsafe { System.realloc(p, l, size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

const MB: usize = 1 << 20;

/// What came of `run`, and how many bytes it had at once
fn measured<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = NOW.get();
    PEAK.set(before);
    let out = run();
    (out, (PEAK.get() - before) as usize)
}

fn within(name: &str, bytes: &[u8], limits: &Limits) -> Result<Converted, Failure> {
    macro_rules! by {
        ($importer:ident) => {
            $importer::convert_within(name, limits, |n| {
                let own = (n == name).then(|| bytes.to_vec());
                let paints = (n == "two.mtl").then(|| b"newmtl a\nnewmtl b\n".to_vec());
                let other = own.or(paints).or_else(|| fixture(n));
                other.map(std::io::Cursor::new)
            })
        };
    }
    match name.rsplit_once('.').unwrap().1 {
        "fbx" => by!(miru3d_import_fbx),
        "usda" | "usdc" | "usdz" => by!(miru3d_import_usd),
        "dae" => by!(miru3d_import_dae),
        "3mf" => by!(miru3d_import_3mf),
        "bvh" => by!(miru3d_import_bvh),
        "vox" => by!(miru3d_import_vox),
        "3ds" => by!(miru3d_import_3ds),
        "pmx" | "pmd" => by!(miru3d_import_mmd),
        "pcd" | "xyz" => by!(miru3d_import_points),
        "off" => by!(miru3d_import_off),
        "amf" => by!(miru3d_import_amf),
        "abc" => by!(miru3d_import_abc),
        "x3d" | "x3dz" | "wrl" | "wrz" => by!(miru3d_import_x3d),
        "spz" | "splat" => by!(miru3d_import_splat),
        _ => by!(miru3d_import_mesh),
    }
}

fn fixture(name: &str) -> Option<Vec<u8>> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    std::fs::read(dir.join(name)).ok()
}

const NAMES: [&str; 28] = [
    "tube.obj",
    "tube.stl",
    "tube.ply",
    "tube.fbx",
    "tube-packed.fbx",
    "tube.usda",
    "tube.usdc",
    "tube.usdz",
    "tube.dae",
    "tube.3mf",
    "tube-colors.3mf",
    "tube.bvh",
    "house.vox",
    "tube.3ds",
    "tube.pmx",
    "tube.pmd",
    "tube.pcd",
    "tube.xyz",
    "tube.off",
    "tube.amf",
    "tube.abc",
    "tube.x3d",
    "tube.wrl",
    "splats.spz",
    "splats-2.spz",
    "splats-4.spz",
    "splats.splat",
    "splats-packed.ply",
];

#[test]
fn files_of_a_usual_size_are_the_same_within_the_limits_for_others() {
    for name in NAMES {
        let bytes = fixture(name).unwrap();
        let all = within(name, &bytes, &Limits::default()).unwrap();
        let some = within(name, &bytes, &Limits::untrusted()).unwrap();
        assert!(all.glb == some.glb, "{name}");
    }
}

#[test]
fn a_model_takes_about_the_memory_that_it_may_or_fails() {
    let mut wrong = vec![];
    for name in NAMES {
        let bytes = fixture(name).unwrap();
        let mut failed = false;
        for kb in [1, 4, 16, 64, 256, 1024, 4096, 16384] {
            let mut limits = Limits::untrusted();
            limits.memory = kb << 10;
            let (done, peak) = measured(|| within(name, &bytes, &limits));
            match done {
                Ok(_) => {}
                Err(e) if e.code == Code::TooLarge => failed = true,
                Err(e) => wrong.push(format!("{name} with {kb} KB: {e}")),
            }
            // The file itself is there twice here, and tables of a fixed size do not count.
            let most = 2 * (kb << 10) as usize + 3 * bytes.len() + MB / 8;
            if peak > most {
                wrong.push(format!("{name} with {kb} KB took {} KB", peak >> 10));
            }
        }
        if !failed {
            wrong.push(format!("{name} always had room"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn packed(raw: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(raw, 6)
}

fn gzip(raw: &[u8]) -> Vec<u8> {
    // Nothing looks at the checksum before the size.
    let head = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
    let size = (raw.len() as u32).to_le_bytes();
    [&head[..], &packed(raw), &[0; 4], &size].concat()
}

#[test]
fn what_unpacks_to_too_much_fails_before_it_is_unpacked() {
    let blanks = vec![b' '; 64 * MB];
    let small = gzip(&blanks);
    assert!(small.len() < MB);
    let mut limits = Limits::untrusted();
    limits.unpacked = 8 << 20;
    for name in ["a.x3dz", "a.wrz", "a.spz"] {
        let (done, peak) = measured(|| within(name, &small, &limits));
        assert_eq!(done.unwrap_err().code, Code::TooLarge, "{name}");
        assert!(peak < 32 * MB, "{name}: {peak}");
    }
}

/// A binary FBX of one mesh with `count` vertices, all at the same place, the `faces`, and
/// `targets` that move one vertex
fn fbx(count: usize, faces: usize, targets: usize) -> Vec<u8> {
    struct Tag(&'static str, Vec<Vec<u8>>, Vec<Tag>);
    fn write(tag: &Tag, at: usize) -> Vec<u8> {
        let props = tag.1.concat();
        let mut kids = vec![];
        for kid in &tag.2 {
            let start = at + 13 + tag.0.len() + props.len() + kids.len();
            kids.extend(write(kid, start));
        }
        if !tag.2.is_empty() {
            kids.extend([0; 13]);
        }
        let end = at + 13 + tag.0.len() + props.len() + kids.len();
        let numbers = [end, tag.1.len(), props.len()].map(|n| (n as u32).to_le_bytes());
        let name = [&[tag.0.len() as u8], tag.0.as_bytes()].concat();
        [numbers.concat(), name, props, kids].concat()
    }
    let text = |s: &str| [b"S", &(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
    let id = |n: i64| [b"L", &n.to_le_bytes()[..]].concat();
    let list = |kind: u8, count: usize, raw: &[u8]| {
        let z = miniz_oxide::deflate::compress_to_vec_zlib(raw, 6);
        let numbers = [count, 1, z.len()].map(|n| (n as u32).to_le_bytes());
        [&[kind], &numbers.concat()[..], &z].concat()
    };
    let corners = [0i32, 1, -3].map(i32::to_le_bytes).concat().repeat(faces);
    let places = list(b'd', count * 3, &vec![0; count * 24]);
    let mut mesh = vec![
        Tag("Vertices", vec![places], vec![]),
        Tag(
            "PolygonVertexIndex",
            vec![list(b'i', 3 * faces, &corners)],
            vec![],
        ),
    ];
    // Another place on the image for every corner
    let uvs: Vec<u8> = (0..6 * faces)
        .flat_map(|i| (i as f64).to_le_bytes())
        .collect();
    let uvs = vec![
        Tag(
            "MappingInformationType",
            vec![text("ByPolygonVertex")],
            vec![],
        ),
        Tag("ReferenceInformationType", vec![text("Direct")], vec![]),
        Tag("UV", vec![list(b'd', 6 * faces, &uvs)], vec![]),
    ];
    let first = [b"I", &0i32.to_le_bytes()[..]].concat();
    mesh.push(Tag("LayerElementUV", vec![first], uvs));
    let geometry = vec![id(1), text("g\0\x01Geometry"), text("Mesh")];
    let model = vec![id(2), text("m\0\x01Model"), text("Mesh")];
    let mut objects = vec![Tag("Geometry", geometry, mesh), Tag("Model", model, vec![])];
    let link = |from, to| Tag("C", vec![text("OO"), id(from), id(to)], vec![]);
    let mut links = vec![link(1, 2), link(2, 0)];
    if targets > 0 {
        let blend = vec![id(3), text("b\0\x01Deformer"), text("BlendShape")];
        objects.push(Tag("Deformer", blend, vec![]));
        links.push(link(3, 1));
    }
    for i in 0..targets as i64 {
        let (channel, shape) = (1000 + 2 * i, 1001 + 2 * i);
        let kind = text("BlendShapeChannel");
        let own = vec![id(channel), text("c\0\x01SubDeformer"), kind];
        objects.push(Tag("Deformer", own, vec![]));
        let moved = [0f64, 0.0, 1.0].map(f64::to_le_bytes).concat();
        let parts = vec![
            Tag("Indexes", vec![list(b'i', 1, &[0; 4])], vec![]),
            Tag("Vertices", vec![list(b'd', 3, &moved)], vec![]),
        ];
        let own = vec![id(shape), text("s\0\x01Geometry"), text("Shape")];
        objects.push(Tag("Geometry", own, parts));
        links.extend([link(channel, 3), link(shape, channel)]);
    }
    let mut out = [&b"Kaydara FBX Binary  \0\x1a\0"[..], &7400u32.to_le_bytes()].concat();
    for tag in [
        Tag("Objects", vec![], objects),
        Tag("Connections", vec![], links),
    ] {
        out.extend(write(&tag, out.len()));
    }
    out.extend([0; 13]);
    out
}

#[test]
fn an_fbx_that_unpacks_to_too_much_fails_and_a_small_one_opens() {
    let mut limits = Limits::untrusted();
    limits.memory = 16 << 20;
    assert!(within("a.fbx", &fbx(3, 1, 0), &limits).is_ok());

    let large = fbx(64 * MB / 24, 1, 0);
    assert!(large.len() < MB);
    let (done, peak) = measured(|| within("a.fbx", &large, &limits));
    assert_eq!(done.unwrap_err().code, Code::TooLarge);
    assert!(peak < 16 * MB, "{peak}");
}

/// A chunk of a 3DS
fn chunk(id: u16, body: &[u8]) -> Vec<u8> {
    let size = (body.len() as u32 + 6).to_le_bytes();
    [&id.to_le_bytes()[..], &size, body].concat()
}

/// A VOX of one voxel and what its scene is made of
fn vox(scene: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let part = |id: &[u8; 4], body: &[u8]| {
        let size = (body.len() as u32).to_le_bytes();
        [&id[..], &size, &[0; 4], body].concat()
    };
    let mut out = [&b"VOX "[..], &150u32.to_le_bytes(), &part(b"MAIN", &[])].concat();
    out.extend(part(b"SIZE", &whole(&[1, 1, 1])));
    out.extend(part(b"XYZI", &[1, 0, 0, 0, 0, 0, 0, 1]));
    for (id, body) in scene {
        out.extend(part(id, body));
    }
    out
}

fn whole(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// A PMX of one triangle, which `paints` materials have, all with the same image
fn pmx(paints: usize, image: &str) -> Vec<u8> {
    let text = |s: &str| [&whole(&[s.len() as u32])[..], s.as_bytes()].concat();
    let mut out = [
        &b"PMX "[..],
        &2f32.to_le_bytes(),
        &[8, 1, 0, 1, 1, 1, 1, 1, 1],
    ]
    .concat();
    out.extend([0; 16]);
    out.extend(whole(&[3]));
    for i in 0..3u8 {
        let place = [
            f32::from(i % 2),
            f32::from(i / 2),
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
        ];
        out.extend(place.map(f32::to_le_bytes).concat());
        // It follows no bone.
        out.extend([0, 255, 0, 0, 0, 0]);
    }
    out.extend(whole(&[3 * paints as u32]));
    out.extend([0, 1, 2].repeat(paints));
    out.extend(whole(&[1]));
    out.extend(text(image));
    out.extend(whole(&[paints as u32]));
    for _ in 0..paints {
        // The names, the colors, the outline, the images, and a note
        out.extend([0; 8 + 44 + 21]);
        out.extend([0, 255, 0, 1, 0]);
        out.extend(whole(&[0, 3]));
    }
    out.extend(whole(&[0]));
    out
}

/// Small files in which something small is there again and again, or takes far more memory than in
/// the file. `times` says how often.
fn repeated(times: usize) -> Vec<(&'static str, Vec<u8>)> {
    let long = "n".repeat(256 << 10);
    let corners = "v 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\n";
    let kinds = "f 1 2 3\nf 1//1 2//1 3//1\n".repeat(times);
    let paints = "usemtl a\nf 1 2 3\nusemtl b\nf 1 2 3\n".repeat(times);
    let strip = "ply\nformat binary_little_endian 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement tristrips 1\nproperty list int char vertex_indices\nend_header\n";
    let places = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let strip = [
        strip.as_bytes(),
        &places.map(f32::to_le_bytes).concat(),
        &whole(&[1000 * times as u32 * 3]),
        &[0, 1, 2].repeat(1000 * times),
    ];
    let tip = chunk(
        0x4110,
        &[&[3, 0][..], &places.map(f32::to_le_bytes).concat()].concat(),
    );
    let face = chunk(0x4120, &[1, 0, 0, 0, 1, 0, 2, 0, 0, 0]);
    let object = [&b"a\0"[..], &chunk(0x4100, &[tip, face].concat())].concat();
    let empty = chunk(0xafff, &[]).repeat(200 * times);
    let all_3ds = [chunk(0x4000, &object), empty].concat();
    let vertex = |x: u8, y: u8| {
        format!("<vertex><coordinates><x>{x}</x><y>{y}</y><z>0</z></coordinates></vertex>")
    };
    let amf = format!(
        "<amf><object id=\"1\"><metadata type=\"name\">{long}</metadata><mesh><vertices>{}{}{}</vertices><volume><triangle><v1>0</v1><v2>1</v2><v3>2</v3></triangle></volume></mesh></object><constellation id=\"2\">{}</constellation></amf>",
        vertex(0, 0),
        vertex(1, 0),
        vertex(0, 1),
        "<instance objectid=\"1\"/>".repeat(times),
    );
    let x3d = format!(
        "<X3D><Scene><Group DEF=\"a\"><Transform DEF=\"{long}\"><Shape><IndexedFaceSet coordIndex=\"0 1 2 -1\"><Coordinate point=\"0 0 0 1 0 0 0 1 0\"/></IndexedFaceSet></Shape></Transform></Group>{}</Scene></X3D>",
        "<Group USE=\"a\"/>".repeat(times),
    );
    let name = [
        &whole(&[1, 5])[..],
        b"_name",
        &whole(&[long.len() as u32]),
        long.as_bytes(),
    ];
    let top = [
        &whole(&[0])[..],
        &name.concat(),
        &whole(&[1, u32::MAX, 0, 0]),
    ]
    .concat();
    let ids = [
        &whole(&[1, 0, times as u32])[..],
        &whole(&[2]).repeat(times),
    ]
    .concat();
    let shape = whole(&[2, 0, 1, 0, 0]);
    let named = vox(&[(b"nTRN", top), (b"nGRP", ids), (b"nSHP", shape.clone())]);
    let steps = 500 * times;
    let frames = [
        &whole(&[0, 0, 2, u32::MAX, 0, steps as u32])[..],
        &vec![0; 4 * steps],
    ];
    let frames = vox(&[(b"nTRN", frames.concat()), (b"nSHP", shape)]);
    let bvh = format!(
        "HIERARCHY\nROOT a\n{{\nOFFSET 0 0 0\nCHANNELS 0\n{}}}\nMOTION\nFrames: 0\nFrame Time: 0.1\n",
        "End Site\n{\nOFFSET 0 1 0\n}\n".repeat(100 * times),
    );
    vec![
        (
            "layouts.obj",
            format!("o {long}\n{corners}{kinds}").into_bytes(),
        ),
        (
            "paints.obj",
            format!("mtllib two.mtl\no {long}\n{corners}{paints}").into_bytes(),
        ),
        ("strips.ply", strip.concat()),
        ("paints.3ds", chunk(0x4d4d, &chunk(0x3d3d, &all_3ds))),
        ("placed.amf", amf.into_bytes()),
        ("placed.x3d", x3d.into_bytes()),
        ("placed.vox", named),
        ("frames.vox", frames),
        ("images.pmx", pmx(times, &long)),
        ("ends.bvh", bvh.into_bytes()),
        ("targets.fbx", fbx(3, 30 * times, times / 10)),
    ]
}

#[test]
fn what_is_there_again_and_again_counts_every_time() {
    let mut limits = Limits::untrusted();
    limits.memory = 32 << 20;
    let mut wrong = vec![];
    for (name, bytes) in repeated(2) {
        if let Err(e) = within(name, &bytes, &limits) {
            wrong.push(format!("{name}, a small one: {e}"));
        }
    }
    for (name, bytes) in repeated(1000) {
        assert!(bytes.len() < 4 * MB, "{name}: {}", bytes.len());
        let (done, peak) = measured(|| within(name, &bytes, &limits));
        match done {
            Err(e) if e.code == Code::TooLarge => {}
            Err(e) => wrong.push(format!("{name}: {e}")),
            Ok(_) => wrong.push(format!("{name} opened")),
        }
        if peak > 64 * MB + 3 * bytes.len() {
            wrong.push(format!("{name} took {} MB", peak / MB));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_line_that_goes_on_and_on_does_not_take_long() {
    let on = "\\\n".repeat(1_000_000);
    let text = format!("v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0 {on}\nf 1 2 3\n");
    let started = std::time::Instant::now();
    within("a.obj", text.as_bytes(), &Limits::untrusted()).unwrap();
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
