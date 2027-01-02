use crate::material::{Materials, textured};
use crate::vec3;
use miru3d_glb_writer::same::Vertices;
use miru3d_glb_writer::{Glb, Primitive, STEP, Target, over, room, to_linear};
use ufbx::{BlendChannel, Matrix, Mesh, MeshPart, Vec3};

struct Morph {
    /// For every vertex of the file
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
}

/// The parts of a mesh in arrays, as they go into the GLB
#[derive(Default)]
struct Part {
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: Vec<Vec<f32>>,
    colors: Vec<f32>,
    joints: Vec<u16>,
    weights: Vec<f32>,
    targets: Vec<Target>,
    indices: Vec<u32>,
    material: usize,
}

/// `materials` has one for every part. Nothing is written for a mesh without surfaces.
pub fn write(
    glb: &mut Glb,
    m: &Mesh,
    materials: &[Option<&ufbx::Material>],
    written: &mut Materials,
    skipped: &mut Vec<&'static str>,
) -> Option<usize> {
    let morphs: Vec<Morph> = channels(m).map(|c| morph(m, c)).collect();
    let mut parts = vec![];
    let mut moved = 0;
    let mut seen = Vertices::new(m.num_vertices);
    for (part, material) in m.material_parts.iter().zip(materials) {
        if part.num_triangles == 0 {
            continue;
        }
        // glTF puts the colors of the vertices on top of the image. In FBX they mostly mean
        // something else then, and the apps that write FBX do not show them.
        let colored = m.vertex_color.exists;
        let colors = colored && !material.is_some_and(textured);
        if colored && !colors {
            skipped.push("vertex-colors");
        }
        let mut out = read(m, part, colors, &morphs, &mut seen, &mut moved);
        seen.clear();
        out.material = match material {
            Some(material) => written.write(glb, material, m, skipped),
            None => glb.plain(),
        };
        parts.push(out);
    }
    if parts.is_empty() {
        return None;
    }
    if m.uv_sets.len() > 2 {
        skipped.push("uv-sets");
    }
    if m.skin_deformers.len() > 1 {
        skipped.push("skins");
    }
    if channels(m).any(|c| c.keyframes.len() > 1) {
        skipped.push("morph-steps");
    }
    let primitives: Vec<Primitive> = parts
        .iter()
        .map(|p| Primitive {
            positions: &p.positions,
            normals: &p.normals,
            uvs: &p.uvs,
            colors: &p.colors,
            joints: &p.joints,
            weights: &p.weights,
            targets: &p.targets,
            indices: &p.indices,
            material: Some(p.material),
            ..Primitive::default()
        })
        .collect();
    let weights: Vec<f32> = channels(m).map(|c| c.weight as f32).collect();
    Some(glb.mesh(&m.element.name, &primitives, &weights))
}

/// The morph targets, in the order in which they are written
pub fn channels(m: &Mesh) -> impl Iterator<Item = &BlendChannel> {
    let all = m.blend_deformers.iter().flat_map(|d| d.channels.iter());
    all.map(|c| &**c).filter(|c| c.target_shape.is_some())
}

fn morph(m: &Mesh, c: &BlendChannel) -> Morph {
    let mut out = Morph {
        positions: vec![[0.0; 3]; m.num_vertices],
        normals: vec![],
    };
    let Some(shape) = &c.target_shape else {
        return out;
    };
    let bends = |n: &Vec3| vec3(n) != [0.0; 3];
    if shape.normal_offsets.iter().any(bends) {
        out.normals = vec![[0.0; 3]; m.num_vertices];
    }
    for (i, v) in shape.offset_vertices.iter().enumerate() {
        let v = *v as usize;
        if let (Some(to), Some(by)) = (out.positions.get_mut(v), shape.position_offsets.get(i)) {
            *to = vec3(by);
        }
        if let (Some(to), Some(by)) = (out.normals.get_mut(v), shape.normal_offsets.get(i)) {
            *to = vec3(by);
        }
    }
    out
}

/// `moved` counts the vertices of all the morph targets of the mesh. `seen` is empty, and for the
/// vertices of the mesh.
fn read(
    m: &Mesh,
    part: &MeshPart,
    colored: bool,
    morphs: &[Morph],
    seen: &mut Vertices<11>,
    moved: &mut usize,
) -> Part {
    let mut reader = Reader {
        m,
        colored,
        seen,
        corners: vec![0u32; m.max_face_triangles * 3],
        vertices: vec![],
        out: Part {
            uvs: vec![vec![]; m.uv_sets.len().min(2)],
            ..Part::default()
        },
    };
    let indices = &mut reader.out.indices;
    indices.reserve_exact(part.num_triangles * 3);
    let faces = part.face_indices.chunks(STEP / 8);
    faces.for_each(|some| reader.some(some));
    let Reader {
        mut out, vertices, ..
    } = reader;
    // A vertex of the file can be many here, and each has a place and a normal in every target.
    *moved = moved.saturating_add(vertices.len().saturating_mul(morphs.len()));
    if room(*moved, 48).is_err() {
        over("the morph targets need too much memory");
        return out;
    }
    let pick = |all: &[[f32; 3]]| -> Vec<f32> {
        if all.is_empty() {
            return vec![];
        }
        vertices.iter().flat_map(|v| all[*v]).collect()
    };
    out.targets = morphs
        .iter()
        .map(|m| Target {
            positions: pick(&m.positions),
            normals: pick(&m.normals),
        })
        .collect();
    out
}

/// Brings the faces of a mesh into the arrays of a part.
struct Reader<'a> {
    m: &'a Mesh,
    colored: bool,
    seen: &'a mut Vertices<11>,
    /// Of one face, as triangles
    corners: Vec<u32>,
    /// The numbers in the file of those in `out`
    vertices: Vec<usize>,
    out: Part,
}

impl Reader<'_> {
    /// For up to `STEP / 8` faces
    #[inline(never)]
    fn some(&mut self, faces: &[u32]) {
        let (m, out) = (self.m, &mut self.out);
        let skin = m.skin_deformers.first();
        // The joint for vertices that no bone holds, see `skin`
        let still = skin.map_or(0, |s| s.clusters.len()) as u16;
        for f in faces {
            let Some(face) = m.faces.get(*f as usize) else {
                continue;
            };
            let count = ufbx::triangulate_face(&mut self.corners, m, *face) as usize * 3;
            for corner in &self.corners[..count] {
                let c = *corner as usize;
                let vertex = m.vertex_indices[c] as usize;
                let [x, y, z] = if m.vertex_normal.exists {
                    vec3(&m.vertex_normal[c])
                } else {
                    [0.0; 3]
                };
                let mut uvs = [[0.0f32; 2]; 2];
                for (to, uv) in uvs.iter_mut().zip(m.uv_sets.iter()) {
                    let v = &uv.vertex_uv[c];
                    *to = [v.x as f32, 1.0 - v.y as f32];
                }
                let [red, green, blue] = if self.colored {
                    let c = &m.vertex_color[c];
                    [c.x, c.y, c.z].map(|v| v as f32)
                } else {
                    [0.0; 3]
                };
                let [[a, b], [c, d]] = uvs;
                let values = [x, y, z, a, b, c, d, red, green, blue, 1.0].map(f32::to_bits);
                let (i, new) = self.seen.add(vertex, values);
                out.indices.push(i);
                if !new {
                    continue;
                }
                self.vertices.push(vertex);
                let place = &m.vertex_position[*corner as usize];
                out.positions.extend(vec3(place));
                if m.vertex_normal.exists {
                    out.normals.extend([x, y, z]);
                }
                for (to, uv) in out.uvs.iter_mut().zip(uvs) {
                    to.extend(uv);
                }
                if self.colored {
                    out.colors.extend([red, green, blue].map(to_linear));
                    out.colors.push(1.0);
                }
                if let Some(skin) = skin {
                    let (joints, weights) = strongest(skin, vertex, still);
                    out.joints.extend(joints);
                    out.weights.extend(weights);
                }
            }
        }
    }
}

/// The four bones that hold a vertex the most
fn strongest(skin: &ufbx::SkinDeformer, vertex: usize, still: u16) -> ([u16; 4], [f32; 4]) {
    let (mut joints, mut weights) = ([0; 4], [0.0; 4]);
    if let Some(v) = skin.vertices.get(vertex) {
        // ufbx has sorted them, the largest first.
        let all = skin.weights.iter().skip(v.weight_begin as usize);
        for (i, w) in all.take(v.num_weights.min(4) as usize).enumerate() {
            joints[i] = w.cluster_index as u16;
            weights[i] = w.weight as f32;
        }
    }
    let sum: f32 = weights.iter().sum();
    if sum > 0.0 {
        return (joints, weights.map(|w| w / sum));
    }
    ([still, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

/// `node` is the one with the mesh. Vertices that no bone holds follow it.
pub fn skin(glb: &mut Glb, m: &Mesh, node: usize) -> Option<usize> {
    let skin = m.skin_deformers.first()?;
    let id = |c: &ufbx::SkinCluster| c.bone_node.as_ref().map(|b| b.element.typed_id as usize);
    let mut joints: Vec<usize> = vec![];
    let mut inverse = vec![];
    for c in skin.clusters.iter() {
        joints.push(id(c).unwrap_or(node));
        inverse.push(columns(&c.geometry_to_bone));
    }
    // Also with weights that are all zero
    let free = |v: usize| strongest(skin, v, u16::MAX).0[0] == u16::MAX;
    if joints.is_empty() || (0..skin.vertices.len()).any(free) {
        joints.push(node);
        let mut same = [0.0; 16];
        same.iter_mut().step_by(5).for_each(|v| *v = 1.0);
        inverse.push(same);
    }
    Some(glb.skin(&joints, &inverse))
}

#[rustfmt::skip]
fn columns(m: &Matrix) -> [f32; 16] {
    [
        m.m00, m.m10, m.m20, 0.0,
        m.m01, m.m11, m.m21, 0.0,
        m.m02, m.m12, m.m22, 0.0,
        m.m03, m.m13, m.m23, 1.0,
    ]
    .map(|v| v as f32)
}
