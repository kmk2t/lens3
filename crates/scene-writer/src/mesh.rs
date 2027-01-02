use crate::material::Materials;
use baozi_core::{
    AttributeDomain, ColorChannel, ColorInterpretation, InfluenceRows, LogicalMesh, MeshInstance,
    MorphDelta, MorphMode, Primitive, Scene, TexcoordValues, TopologyKind,
};
use miru3d_glb_writer::same::Vertices;
use miru3d_glb_writer::{Glb, STEP, Shape, Target, most, poly, to_linear};
use std::collections::HashMap;

/// A primitive in arrays, as it goes into the GLB
#[derive(Default)]
struct Part {
    shape: Shape,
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

/// What makes a mesh of the GLB: the mesh, how many joints hold it, and its morph weights
type MeshKey = (usize, Option<usize>, Vec<u32>);

pub struct Writer<'a> {
    scene: &'a Scene,
    materials: Materials,
    plain_colors: bool,
    /// Messages that name the meshes to be rounded
    cages: &'a [&'a str],
    written: HashMap<MeshKey, Option<usize>>,
}

impl<'a> Writer<'a> {
    pub fn new(scene: &'a Scene, plain_colors: bool, cages: &'a [&'a str]) -> Writer<'a> {
        Writer {
            scene,
            materials: Materials::default(),
            plain_colors,
            cages,
            written: HashMap::new(),
        }
    }

    /// A mesh that is used many times is stored once. Nothing is written for an empty one.
    pub fn write(
        &mut self,
        glb: &mut Glb,
        instance: &MeshInstance,
        skipped: &mut Vec<&'static str>,
    ) -> Option<usize> {
        let m = self.scene.mesh(instance.mesh)?;
        let joints = instance.skin.map(|s| self.scene[s].joints.len());
        let mut weights = instance
            .morph_weights
            .clone()
            .unwrap_or_else(|| m.default_morph_weights.clone());
        weights.resize(m.morph_targets.len(), 0.0);
        let bits = weights.iter().map(|w| w.to_bits()).collect();
        let key = (instance.mesh.index(), joints, bits);
        if let Some(i) = self.written.get(&key) {
            return *i;
        }
        let mut parts = vec![];
        for p in &m.primitives {
            let mut part = self.read(m, p, joints, skipped);
            if part.positions.is_empty() {
                continue;
            }
            let clear = part.colors.as_chunks::<4>().0.iter().any(|c| c[3] < 1.0);
            let colored = (!part.colors.is_empty()).then_some(clear);
            let material = p.material.and_then(|m| self.scene.material(m));
            part.material = match (material, colored) {
                (None, None) => glb.plain(),
                (m, colored) => {
                    let id = p.material.filter(|_| m.is_some());
                    (self.materials).write(glb, self.scene, id, colored, skipped)
                }
            };
            parts.push(part);
        }
        let primitives: Vec<_> = parts.iter().map(primitive).collect();
        let name = m.name.as_deref().unwrap_or_default();
        let mesh = (!parts.is_empty()).then(|| glb.mesh(name, &primitives, &weights));
        self.written.insert(key, mesh);
        mesh
    }

    fn read(
        &self,
        m: &LogicalMesh,
        p: &Primitive,
        joints: Option<usize>,
        skipped: &mut Vec<&'static str>,
    ) -> Part {
        if p.texcoords.len() > 2 {
            skipped.push("uv-sets");
        }
        let textured = (p.material).is_some_and(|m| self.materials.textured(self.scene, m));
        let colors = p
            .primary_color()
            .filter(|_| p.material.is_none() || !self.plain_colors);
        if colors.is_some() && textured {
            skipped.push("vertex-colors");
        }
        let colors = colors.filter(|_| !textured);
        let positions = p.positions.to_f32_vec();
        let (shape, corners) = corners(p, &positions);
        // baozi gives rounded surfaces the normals of their flat faces, and they would look like
        // cut stones.
        let name = m.name.as_deref().unwrap_or_default();
        let round = flat(p, &corners)
            && shape == Shape::Triangles
            && (self.cages.iter()).any(|c| c.contains(&format!(" {name}: ")));
        let round = round.then(|| smooth(p, &positions, &corners));
        let mut reader = Reader {
            p,
            positions: &positions,
            round: round.as_deref(),
            colors,
            influences: p.influences.as_ref().zip(joints),
            seen: Vertices::new(positions.len()),
            vertices: vec![],
            out: Part {
                shape,
                uvs: vec![vec![]; p.texcoords.len().min(2)],
                ..Part::default()
            },
        };
        reader.out.indices.reserve_exact(corners.len());
        corners.chunks(STEP).for_each(|some| reader.some(some));
        let Reader {
            mut out, vertices, ..
        } = reader;
        out.targets = morphs(m, p, &positions, &vertices);
        out
    }

    /// `node` is the one with the mesh. Vertices that no joint holds follow it.
    pub fn skin(&self, glb: &mut Glb, instance: &MeshInstance, node: usize) -> Option<usize> {
        let skin = &self.scene[instance.skin?];
        let m = self.scene.mesh(instance.mesh)?;
        let held = |p: &'a Primitive| Some((p.influences.as_ref()?, p.positions.len()));
        let influences: Vec<_> = m.primitives.iter().filter_map(held).collect();
        if influences.is_empty() {
            return None;
        }
        let same: [f32; 16] = baozi_core::Mat4::default().into();
        let mut joints: Vec<usize> = skin.joints.iter().map(|j| j.index()).collect();
        let inverse = skin.inverse_bind_matrices.iter().map(|m| (*m).into());
        let mut inverse: Vec<[f32; 16]> = inverse.take(joints.len()).collect();
        inverse.resize(joints.len(), same);
        let still = joints.len();
        let free = |(rows, count): &(&InfluenceRows, usize)| {
            (0..*count).any(|v| strongest(rows, v, still).0[0] == still as u16)
        };
        if joints.is_empty() || influences.iter().any(free) {
            joints.push(node);
            inverse.push(same);
        }
        Some(glb.skin(&joints, &inverse))
    }
}

/// Brings the corners of a primitive into the arrays of a part.
struct Reader<'a> {
    p: &'a Primitive,
    positions: &'a [[f32; 3]],
    /// Normals for every vertex, instead of those of the file
    round: Option<&'a [[f32; 3]]>,
    colors: Option<&'a ColorChannel>,
    influences: Option<(&'a InfluenceRows, usize)>,
    seen: Vertices<11>,
    /// The numbers in the file of those in `out`
    vertices: Vec<usize>,
    out: Part,
}

impl Reader<'_> {
    /// For up to `STEP` corners
    #[inline(never)]
    fn some(&mut self, corners: &[(usize, usize)]) {
        let (p, out) = (self.p, &mut self.out);
        for (corner, face) in corners.iter().copied() {
            let Some(vertex) = p.try_vertex_index(corner) else {
                continue;
            };
            let at = |domain| match domain {
                AttributeDomain::Vertex => vertex,
                AttributeDomain::Corner => corner,
                AttributeDomain::Face => face,
                _ => usize::MAX,
            };
            let normal = match (self.round, &p.normals) {
                (Some(round), _) => round.get(vertex).copied(),
                (_, Some(n)) => n.values.get(at(n.domain)).copied(),
                _ => None,
            };
            let mut uvs = [0.0f32; 4];
            for (set, channel) in p.texcoords.iter().take(2).enumerate() {
                let i = at(channel.domain);
                let uv = match &channel.values {
                    TexcoordValues::Vec2(v) => v.get(i).copied(),
                    TexcoordValues::Vec3(v) => v.get(i).map(|v| [v[0], v[1]]),
                    _ => None,
                };
                let [u, v] = uv.unwrap_or_default();
                uvs[set * 2..][..2].copy_from_slice(&[u, 1.0 - v]);
            }
            let color =
                (self.colors).map(|c| (c.values.get(at(c.domain)).copied()).unwrap_or([1.0; 4]));
            let ([x, y, z], [a, b, c, d]) = (normal.unwrap_or_default(), uvs);
            let [red, green, blue, alpha] = color.unwrap_or_default();
            let values = [x, y, z, a, b, c, d, red, green, blue, alpha].map(f32::to_bits);
            let (i, new) = self.seen.add(vertex, values);
            out.indices.push(i);
            if !new {
                continue;
            }
            self.vertices.push(vertex);
            out.positions.extend(self.positions[vertex]);
            if let Some(normal) = normal {
                out.normals.extend(normal);
            }
            for (to, uv) in out.uvs.iter_mut().zip(uvs.as_chunks::<2>().0) {
                to.extend(uv);
            }
            if let Some(c) = self.colors {
                let light = match c.color_space {
                    ColorInterpretation::SrgbColor => [red, green, blue].map(to_linear),
                    _ => [red, green, blue],
                };
                out.colors.extend(light);
                out.colors.push(alpha);
            }
            if let Some((rows, still)) = self.influences {
                let (joints, weights) = strongest(rows, vertex, still);
                out.joints.extend(joints);
                out.weights.extend(weights);
            }
        }
    }
}

fn primitive(p: &Part) -> miru3d_glb_writer::Primitive<'_> {
    miru3d_glb_writer::Primitive {
        shape: p.shape,
        positions: &p.positions,
        normals: &p.normals,
        uvs: &p.uvs,
        colors: &p.colors,
        joints: &p.joints,
        weights: &p.weights,
        targets: &p.targets,
        indices: &p.indices,
        material: Some(p.material),
    }
}

/// The corners of triangles, lines or points, each with the number of its face
fn corners(p: &Primitive, positions: &[[f32; 3]]) -> (Shape, Vec<(usize, usize)>) {
    let count = p.corner_count();
    match p.topology {
        TopologyKind::Points => (Shape::Points, (0..count).map(|c| (c, c)).collect()),
        TopologyKind::Lines => {
            let ends = 0..count - count % 2;
            (Shape::Lines, ends.map(|c| (c, c / 2)).collect())
        }
        TopologyKind::LineStrip | TopologyKind::LineLoop => {
            let pairs = (1..count).flat_map(|c| [(c - 1, 0), (c, 0)]);
            let mut out: Vec<_> = pairs.collect();
            if p.topology == TopologyKind::LineLoop && count > 2 {
                out.extend([(count - 1, 0), (0, 0)]);
            }
            (Shape::Lines, out)
        }
        TopologyKind::Polygons => (Shape::Triangles, polygons(p, positions)),
        _ => {
            let faces = 0..p.face_count();
            let corners = |f| {
                p.triangle_corners(f)
                    .into_iter()
                    .flatten()
                    .map(move |c| (c, f))
            };
            (Shape::Triangles, faces.flat_map(corners).collect())
        }
    }
}

fn polygons(p: &Primitive, positions: &[[f32; 3]]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let (mut start, count) = (0, p.corner_count());
    let (mut outline, mut places, mut cut) = (vec![], vec![], vec![]);
    for (face, size) in p.polygon_face_sizes.iter().flatten().enumerate() {
        let end = start + *size as usize;
        if end > count {
            break;
        }
        // The corners of this polygon alone, because `triangulate` answers with their numbers.
        places.clear();
        places.extend((start..end).map(|c| {
            let v = p.try_vertex_index(c).and_then(|v| positions.get(v));
            v.copied().unwrap_or_default()
        }));
        outline.clear();
        outline.extend(0..*size);
        cut.clear();
        poly::triangulate(&places, &outline, &mut cut);
        out.extend(cut.iter().map(|c| (start + *c as usize, face)));
        start = end;
    }
    out
}

/// Whether no triangle has different normals at its corners
fn flat(p: &Primitive, corners: &[(usize, usize)]) -> bool {
    let Some(n) = &p.normals else { return true };
    let at = |(corner, _): (usize, usize)| match n.domain {
        AttributeDomain::Corner => n.values.get(corner),
        AttributeDomain::Vertex => p.try_vertex_index(corner).and_then(|v| n.values.get(v)),
        _ => None,
    };
    (corners.as_chunks::<3>().0.iter()).all(|t| at(t[0]) == at(t[1]) && at(t[1]) == at(t[2]))
}

/// The normal of every vertex, from the triangles around it. Larger ones count more.
fn smooth(p: &Primitive, positions: &[[f32; 3]], corners: &[(usize, usize)]) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; positions.len()];
    for t in corners.as_chunks::<3>().0 {
        let v = t.map(|(c, _)| p.try_vertex_index(c).unwrap_or(usize::MAX));
        if v.iter().any(|v| *v >= positions.len()) {
            continue;
        }
        let [a, b, c] = v.map(|v| positions[v]);
        let side = |to: [f32; 3]| [to[0] - a[0], to[1] - a[1], to[2] - a[2]];
        let (e, f) = (side(b), side(c));
        for (k, i) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate() {
            let n = e[i.0] * f[i.1] - e[i.1] * f[i.0];
            v.iter().for_each(|v| out[*v][k] += n);
        }
    }
    for n in &mut out {
        let long = n.iter().map(|n| n * n).sum::<f32>().sqrt();
        *n = if long > 0.0 {
            n.map(|n| n / long)
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    out
}

/// The four joints that hold a vertex the most, or `still`
fn strongest(rows: &InfluenceRows, vertex: usize, still: usize) -> ([u16; 4], [f32; 4]) {
    let (mut joints, mut weights) = ([0; 4], [0.0; 4]);
    if let Some((js, ws)) = rows.row(vertex) {
        let mut all: Vec<(u32, f32)> = js.iter().copied().zip(ws.iter().copied()).collect();
        all.retain(|(j, w)| (*j as usize) < still && *w > 0.0);
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (i, (j, w)) in all.into_iter().take(4).enumerate() {
            joints[i] = j as u16;
            weights[i] = w;
        }
    }
    let sum: f32 = weights.iter().sum();
    if sum > 0.0 {
        return (joints, weights.map(|w| w / sum));
    }
    ([still as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

/// The morph targets for the vertices that were written
fn morphs(m: &LogicalMesh, p: &Primitive, base: &[[f32; 3]], vertices: &[usize]) -> Vec<Target> {
    let count = base.len();
    let normals = (p.normals.as_ref())
        .filter(|n| n.domain == AttributeDomain::Vertex && n.values.len() == count);
    let targets = m.morph_targets.iter().enumerate();
    targets
        .map(|(i, info)| {
            let whole = info.mode == MorphMode::Absolute;
            let deltas = p.morph_deltas.get(i);
            let pick = |delta: Option<&MorphDelta>, base: Option<&[[f32; 3]]>| -> Vec<f32> {
                let Some(delta) = delta else { return vec![] };
                let base = base.filter(|_| whole);
                if whole && base.is_none() {
                    return vec![];
                }
                let all = offsets(delta, base, count);
                vertices.iter().flat_map(|v| all[*v]).collect()
            };
            let mut positions = pick(deltas.and_then(|d| d.positions.as_ref()), Some(base));
            positions.resize(vertices.len() * 3, 0.0);
            let base = normals.map(|n| &n.values[..]);
            Target {
                positions,
                normals: pick(deltas.and_then(|d| d.normals.as_ref()), base),
            }
        })
        .collect()
}

/// For every vertex. With `base`, the target has the places themselves.
fn offsets(delta: &MorphDelta, base: Option<&[[f32; 3]]>, count: usize) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0; 3]; count];
    let mut set = |v: usize, value: &[f32; 3]| {
        if let Some(to) = out.get_mut(v) {
            *to = *value;
            if let Some(b) = base.and_then(|b| b.get(v)) {
                (0..3).for_each(|k| to[k] -= b[k]);
            }
        }
    };
    match delta {
        MorphDelta::Dense(values) => values.iter().enumerate().for_each(|(v, d)| set(v, d)),
        MorphDelta::Sparse { indices, values } => {
            let pairs = indices.iter().zip(values);
            pairs.for_each(|(v, d)| set(*v as usize, d));
        }
        _ => {}
    }
    out
}

/// Morph targets are written for every vertex, so a small file can ask for more than there is.
pub fn too_large(scene: &Scene) -> bool {
    let numbers = |m: &LogicalMesh| {
        let corners: u64 = m.primitives.iter().map(|p| p.corner_count() as u64).sum();
        corners * m.morph_targets.len() as u64
    };
    scene.meshes.iter().map(numbers).sum::<u64>() > most(50_000_000, 40) as u64
}
