//! Turns FBX into GLB, with its bones, weights, morph targets, animations and materials. The file is
//! read by ufbx, which also puts it in meters with Y up.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.fbx");
//! // `path` is an FBX file.
//! let done = miru3d_import_fbx::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod animation;
#[cfg(target_arch = "wasm32")]
mod libc;
mod material;
mod mesh;

use miru3d_glb_writer::{Channel, Glb, Node, charge, importer, most, room};
use std::collections::HashMap;
use ufbx::{ElementType, ErrorType, Scene};

importer!(deps, convert);

/// Everything is in the file, except images. The viewer looks for those by itself.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let scene = load(bytes)?;
    if too_large(&scene) {
        return Err(Failure::too_large("the FBX has too many morph targets"));
    }
    let mut skipped = left_out(&scene);
    let mut glb = Glb::default();

    // Nodes keep their numbers.
    let mut nodes: Vec<Node> = scene.nodes.iter().map(|n| node(n)).collect();
    let shown = shown(&scene, &mut skipped);
    let mut materials = material::Materials::default();
    // A mesh that is used many times is stored once, for every choice of materials.
    let mut meshes: HashMap<(u32, Vec<Option<u32>>), Option<usize>> = HashMap::new();
    for (i, n) in scene.nodes.iter().enumerate() {
        let Some(m) = n.mesh.as_ref().filter(|_| shown[i]) else {
            continue;
        };
        // A corner is a vertex of its own at worst. One mesh may be written for many nodes.
        room(m.num_indices, 100)?;
        charge(8 * m.material_parts.len())?;
        let own = owner(n);
        let used: Vec<_> = (0..m.material_parts.len())
            .map(|k| own.materials.get(k).or(m.materials.get(k)).map(|r| &**r))
            .collect();
        let ids = used.iter().map(|m| m.map(|m| m.element.typed_id)).collect();
        let mesh = *meshes
            .entry((m.element.typed_id, ids))
            .or_insert_with(|| mesh::write(&mut glb, m, &used, &mut materials, &mut skipped));
        nodes[i].mesh = mesh;
        if mesh.is_some() {
            nodes[i].skin = mesh::skin(&mut glb, m, i);
        }
    }
    if nodes.iter().all(|n| n.mesh.is_none()) {
        return Err(Failure::empty("the FBX has no surfaces that are shown"));
    }
    let animated: Vec<(String, Vec<Channel>)> = scene
        .anim_stacks
        .iter()
        .map(|stack| {
            let channels = animation::read(&scene, stack, &nodes)?;
            let own = channels.iter();
            let own = own.map(|c| 4 * (c.times.len() + c.values.len()) + 100);
            charge(own.sum())?;
            Ok((stack.element.name.to_string(), channels))
        })
        .collect::<Result<_, Failure>>()?;
    for node in nodes {
        glb.node(node);
    }
    for (name, channels) in animated.iter().filter(|(_, c)| !c.is_empty()) {
        glb.animation(name, channels);
    }
    let v = scene.metadata.version;
    skipped.sort_unstable();
    skipped.dedup();
    Ok(Converted {
        glb: glb.finish(),
        format: format!("FBX {}.{}", v / 1000, v / 100 % 10),
        unit: true,
        skipped,
    })
}

fn load(bytes: &[u8]) -> Result<ufbx::SceneRoot, Failure> {
    let options = ufbx::LoadOpts {
        target_axes: ufbx::CoordinateAxes::right_handed_y_up(),
        target_unit_meters: 1.0,
        // glTF knows neither transforms of only the shape, nor bones that ignore the scale of the
        // bone above.
        geometry_transform_handling: ufbx::GeometryTransformHandling::HelperNodes,
        inherit_mode_handling: ufbx::InheritModeHandling::Compensate,
        generate_missing_normals: true,
        normalize_normals: true,
        use_blender_pbr_material: true,
        ignore_missing_external_files: true,
        temp_allocator: allocator(2),
        result_allocator: allocator(1),
        ..Default::default()
    };
    ufbx::load_memory(bytes, options).map_err(failure)
}

/// ufbx asks for memory with these, and stops before it takes more than one part of `parts`.
fn allocator(parts: usize) -> ufbx::AllocatorOpts {
    ufbx::AllocatorOpts {
        // Zero would be no limit.
        memory_limit: most(usize::MAX, parts).max(1),
        ..Default::default()
    }
}

fn failure(e: ufbx::Error) -> Failure {
    let code = match e.type_ {
        ErrorType::TruncatedFile => Code::Truncated,
        ErrorType::EmptyFile => Code::Empty,
        ErrorType::UnrecognizedFileFormat => Code::Format,
        ErrorType::UnsupportedVersion => Code::Version,
        ErrorType::OutOfMemory | ErrorType::MemoryLimit | ErrorType::AllocationLimit => {
            Code::TooLarge
        }
        _ => Code::Broken,
    };
    Failure::new(code, &*e.description)
}

fn node(n: &ufbx::Node) -> Node {
    let t = &n.local_transform;
    Node {
        name: n.element.name.to_string(),
        translation: vec3(&t.translation),
        rotation: quat(&t.rotation),
        scale: vec3(&t.scale),
        children: n
            .children
            .iter()
            .map(|c| c.element.typed_id as usize)
            .collect(),
        ..Node::default()
    }
}

/// Which nodes show their mesh: not the hidden ones, and of the versions for far away only the
/// first, most detailed one.
fn shown(scene: &Scene, skipped: &mut Vec<&'static str>) -> Vec<bool> {
    let mut out = vec![true; scene.nodes.len()];
    for n in scene.nodes.iter() {
        if n.attrib_type == ElementType::LodGroup && n.children.len() > 1 {
            skipped.push("lods");
            let mut below: Vec<_> = n.children.iter().skip(1).collect();
            while let Some(n) = below.pop() {
                out[n.element.typed_id as usize] = false;
                below.extend(n.children.iter());
            }
        }
        if !owner(n).visible {
            out[n.element.typed_id as usize] = false;
            if n.mesh.is_some() {
                skipped.push("hidden");
            }
        }
    }
    out
}

/// The node of the file. ufbx moves a mesh with a transform of its own to a node below, which knows
/// neither the materials nor whether it is hidden.
fn owner(n: &ufbx::Node) -> &ufbx::Node {
    match &n.parent {
        Some(parent) if n.is_geometry_transform_helper => parent,
        _ => n,
    }
}

/// Morph targets are written for every vertex, so a small file can ask for more than there is.
fn too_large(scene: &Scene) -> bool {
    let numbers = |m: &ufbx::Mesh| mesh::channels(m).count() as u64 * m.num_vertices as u64;
    let vertices: u64 = scene.meshes.iter().map(|m| numbers(m)).sum();
    vertices > most(50_000_000, 40) as u64
}

fn left_out(scene: &Scene) -> Vec<&'static str> {
    let curves = scene.line_curves.len() + scene.nurbs_curves.len();
    [
        ("lights", scene.lights.len()),
        ("curves", curves + scene.nurbs_surfaces.len()),
        ("constraints", scene.constraints.len()),
        ("caches", scene.cache_deformers.len()),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .map(|(name, _)| name)
    .collect()
}

fn vec3(v: &ufbx::Vec3) -> [f32; 3] {
    [v.x, v.y, v.z].map(|v| v as f32)
}

fn quat(q: &ufbx::Quat) -> [f32; 4] {
    [q.x, q.y, q.z, q.w].map(|v| v as f32)
}
