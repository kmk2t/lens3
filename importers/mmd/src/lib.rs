//! Turns PMX and PMD, the models of MikuMikuDance, into GLB.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.pmx");
//! // `path` is a PMX or PMD file.
//! let done = miru3d_import_mmd::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod pmd;
mod pmx;
mod text;

use miru3d_glb_writer::{
    Glb, Material, Node, Primitive, Texture, beside, check, extension, importer, room, to_linear,
    unit,
};
use std::collections::HashMap;

importer!(deps, convert);

/// Images are not among them. The viewer looks for those by itself.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// What both formats have. All numbers are as in the file: Z points away from the viewer.
#[derive(Default)]
struct Model {
    format: String,
    vertices: Vec<Vertex>,
    /// Three for each triangle
    indices: Vec<u32>,
    /// Each has the triangles after those of the one before.
    paints: Vec<Paint>,
    bones: Vec<Bone>,
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    /// `None` holds nothing.
    bones: [Option<u32>; 4],
    weights: [f32; 4],
}

#[derive(Default)]
struct Paint {
    name: String,
    color: [f32; 4],
    ambient: [f32; 3],
    map: Option<String>,
    /// Whether it has an image that is put on top as a reflection
    sphere: bool,
    /// How many indices
    count: u32,
}

#[derive(Default)]
struct Bone {
    name: String,
    position: [f32; 3],
    parent: Option<u32>,
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let model = if bytes.starts_with(b"Pmd") {
        pmd::read(bytes)?
    } else {
        pmx::read(bytes)?
    };
    // Materials share no vertices, so in the worst case there is one for every corner.
    room(model.indices.len(), 90)?;
    room(model.bones.len(), 500)?;
    let mut glb = Glb::default();
    let bones = model.bones.len();
    if bones > usize::from(u16::MAX) {
        return Err(Failure::too_large(format!("the model has {bones} bones")));
    }
    let mut parts = vec![];
    let mut at = 0usize;
    let mut skipped = vec![];
    for paint in &model.paints {
        let own = (at.checked_add(paint.count as usize))
            .and_then(|end| model.indices.get(at..end))
            .ok_or_else(|| Failure::broken("the materials have more faces than there are"))?;
        at += own.len();
        if own.len() < 3 {
            continue;
        }
        if paint.sphere {
            skipped.push("texture-layers");
        }
        let material = material(&mut glb, main, paint);
        check()?;
        parts.push(part(&model, own, material)?);
    }
    if parts.is_empty() {
        return Err(Failure::empty("the model has no faces"));
    }

    let skin = if bones > 0 {
        Some(skeleton(&mut glb, &model.bones)?)
    } else {
        None
    };
    let primitives: Vec<Primitive> = (parts.iter())
        .map(|p| Primitive {
            positions: &p.positions,
            normals: &p.normals,
            uvs: &p.uvs,
            joints: if bones > 0 { &p.joints } else { &[] },
            weights: if bones > 0 { &p.weights } else { &[] },
            indices: &p.indices,
            material: Some(p.material),
            ..Primitive::default()
        })
        .collect();
    let mesh = glb.mesh("Model", &primitives, &[]);
    glb.node(Node {
        name: "Model".into(),
        mesh: Some(mesh),
        skin,
        ..Node::default()
    });
    skipped.dedup();
    Ok(Converted {
        glb: glb.finish(),
        format: model.format,
        unit: false,
        skipped,
    })
}

/// To the right-handed axes of glTF. The model then looks to +Z, as it should there.
fn turned([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, y, -z]
}

/// The faces of one material, with only the vertices they need
#[derive(Default)]
struct Part {
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: [Vec<f32>; 1],
    joints: Vec<u16>,
    weights: Vec<f32>,
    indices: Vec<u32>,
    material: usize,
}

fn part(model: &Model, indices: &[u32], material: usize) -> Result<Part, Failure> {
    let mut out = Part {
        material,
        ..Part::default()
    };
    let mut known: HashMap<u32, u32> = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        // A mirror turns the faces inside out, so they go around the other way.
        for i in [t[0], t[2], t[1]] {
            let next = known.len() as u32;
            let new = *known.entry(i).or_insert(next);
            out.indices.push(new);
            if new != next {
                continue;
            }
            let v = (model.vertices.get(i as usize)).ok_or_else(|| {
                Failure::broken(format!("a face has the vertex {i}, which does not exist"))
            })?;
            out.positions.extend(turned(v.position));
            out.normals.extend(turned(unit(v.normal)));
            out.uvs[0].extend(v.uv);
            let (joints, weights) = held(v, model.bones.len());
            out.joints.extend(joints);
            out.weights.extend(weights);
        }
    }
    Ok(out)
}

/// The bones that a vertex follows. Those that do not exist are left out, and the rest makes 1.
fn held(v: &Vertex, bones: usize) -> ([u16; 4], [f32; 4]) {
    let (mut joints, mut weights) = ([0; 4], [0.0; 4]);
    for k in 0..4 {
        let there = v.bones[k].filter(|b| (*b as usize) < bones);
        if let Some(bone) = there
            && v.weights[k] > 0.0
            && v.weights[k].is_finite()
        {
            (joints[k], weights[k]) = (bone as u16, v.weights[k]);
        }
    }
    let sum: f32 = weights.iter().sum();
    if sum > 0.0 && sum.is_finite() {
        (joints, weights.map(|w| w / sum))
    } else {
        ([0; 4], [1.0, 0.0, 0.0, 0.0])
    }
}

/// The skin, with a node for every bone. These are the first nodes of the file.
fn skeleton(glb: &mut Glb, bones: &[Bone]) -> Result<usize, Failure> {
    let parent = |i: usize| {
        let p = bones[i].parent? as usize;
        (p < bones.len() && p != i).then_some(p)
    };
    // Whether the way up from a bone is known to end
    let mut ends = vec![false; bones.len()];
    let mut nodes = vec![];
    let mut inverse = vec![];
    for (i, bone) in bones.iter().enumerate() {
        let (mut way, mut at) = (vec![], Some(i));
        while let Some(b) = at.filter(|b| !ends[*b]) {
            if way.len() > bones.len() {
                return Err(Failure::broken(format!(
                    "the bone {:?} is below itself",
                    bone.name
                )));
            }
            way.push(b);
            at = parent(b);
        }
        for b in way {
            ends[b] = true;
        }
        let from = parent(i).map_or([0.0; 3], |p| bones[p].position);
        let place = [0, 1, 2].map(|k| bone.position[k] - from[k]);
        nodes.push(Node {
            name: bone.name.clone(),
            translation: turned(place),
            ..Node::default()
        });
        let [x, y, z] = turned(bone.position).map(|v| -v);
        inverse.push([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0,
        ]);
    }
    for i in 0..bones.len() {
        if let Some(p) = parent(i) {
            nodes[p].children.push(i);
        }
    }
    for node in nodes {
        glb.node(node);
    }
    let all: Vec<usize> = (0..bones.len()).collect();
    Ok(glb.skin(&all, &inverse))
}

fn material(glb: &mut Glb, main: &str, p: &Paint) -> usize {
    let map = p.map.as_ref().map(|file| {
        // In MikuMikuDance every image may be transparent. Only these can be.
        let clear = matches!(&extension(file)[..], "png" | "tga" | "webp" | "gif" | "dds");
        (Texture::new(glb.image_file(&beside(main, file))), clear)
    });
    // What the light of a new scene in MikuMikuDance makes of the two colors
    let lit = |k: usize| to_linear((p.color[k] * 0.6 + p.ambient[k]).clamp(0.0, 1.0));
    let alpha = p.color[3].clamp(0.0, 1.0);
    glb.material(&Material {
        name: p.name.clone(),
        color: [lit(0), lit(1), lit(2), alpha],
        cutout: map.as_ref().is_some_and(|(_, clear)| *clear).then_some(0.5),
        map: map.map(|(texture, _)| texture),
        ..Material::default()
    })
}
