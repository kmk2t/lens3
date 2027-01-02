//! A model in memory: shapes, materials, nodes, skins and animations, and the pose they give at a time.

use crate::array::{Array, STEP};
use glam::{BVec3, Mat4, Quat, Vec3};
use miru3d_splats::{Splats, WIDTH};
use std::cell::OnceCell;
use std::ops::Range;

/// How a surface lets the light through
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alpha {
    /// Not at all
    Opaque,
    /// All or nothing, by [`Material::cutoff`]
    Mask,
    /// As much as the alpha says
    Blend,
}

/// An image and how to sample it (a glTF sampler)
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TexRef {
    /// An index into [`Scene::images`]
    pub image: usize,
    /// The magnification filter, as the number of OpenGL
    pub mag: u32,
    /// The minification filter, as the number of OpenGL
    pub min: u32,
    /// What happens across past the edge, as the number of OpenGL
    pub wrap_s: u32,
    /// What happens down past the edge, as the number of OpenGL
    pub wrap_t: u32,
}

/// A texture on a material, and where it goes
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Map {
    /// The image
    pub texture: TexRef,
    /// Uses `Geometry::uvs1`
    pub second_uv: bool,
    /// Two columns
    pub matrix: [f32; 4],
    /// Added after `matrix`
    pub offset: [f32; 2],
}

impl Map {
    /// Whether the first UVs are used as they are
    pub fn is_plain(&self) -> bool {
        !self.second_uv && self.matrix == [1.0, 0.0, 0.0, 1.0] && self.offset == [0.0; 2]
    }
}

/// What a surface looks like, as the metallic-roughness material of glTF and its extensions
#[derive(Clone, Debug)]
pub struct Material {
    /// The name in the file
    pub name: String,
    /// RGBA, linear
    pub color: [f32; 4],
    /// From 0 to 1
    pub metalness: f32,
    /// With `specular`, this is the glossiness.
    pub roughness: f32,
    /// The specular color of the older workflow, which has no metalness
    pub specular: Option<[f32; 3]>,
    /// Light that the surface gives off, linear
    pub emissive: [f32; 3],
    /// How strong the normal map is
    pub normal_scale: f32,
    /// How strong the occlusion map is
    pub ao_strength: f32,
    /// How the alpha is used
    pub alpha: Alpha,
    /// Below this alpha nothing is drawn, with [`Alpha::Mask`].
    pub cutoff: f32,
    /// Both sides are seen.
    pub double_sided: bool,
    /// Shown in its color, without light and shade
    pub unlit: bool,
    /// Color, metalness and roughness (or specular and glossiness), normal, emissive, occlusion,
    /// then of the clear coat its strength, roughness and normal, and of glass how much goes through
    /// and the thickness
    pub maps: [Option<Map>; MAPS],
    /// The strength of the clear coat, its roughness, and the strength of its normal map
    pub coat: [f32; 3],
    /// The index of refraction
    pub ior: f32,
    /// How much light goes through, the thickness, and 1 / the way after which light has the `tint`
    pub glass: [f32; 3],
    /// The color that light has after the way of `glass`
    pub tint: [f32; 3],
}

/// How many maps a material can have
pub const MAPS: usize = 10;

impl Material {
    /// How much a surface that is not metal mirrors from straight above
    pub fn f0(&self) -> f32 {
        // The formula gives almost this. The shaders have the number itself, unless there is an `IOR`.
        if self.ior == 1.5 {
            return 0.04;
        }
        ((self.ior - 1.0) / (self.ior + 1.0)).powi(2)
    }
}

impl Default for Material {
    fn default() -> Self {
        Material {
            name: String::new(),
            color: [1.0; 4],
            metalness: 1.0,
            roughness: 1.0,
            specular: None,
            emissive: [0.0; 3],
            normal_scale: 1.0,
            ao_strength: 1.0,
            alpha: Alpha::Opaque,
            cutoff: 0.5,
            double_sided: false,
            unlit: false,
            maps: [None; MAPS],
            coat: [0.0, 0.0, 1.0],
            ior: 1.5,
            glass: [0.0; 3],
            tint: [1.0; 3],
        }
    }
}

/// What the indices of a shape make
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    /// One point each
    Points,
    /// A line for every two
    Lines,
    /// A triangle for every three
    #[default]
    Triangles,
}

/// What a morph target moves, without the vertices that stay
#[derive(Default)]
pub struct Target {
    /// The vertices that move
    pub at: Vec<u32>,
    /// How far each one of `at` moves
    pub positions: Vec<Vec3>,
    /// How far each normal of `at` turns
    pub normals: Vec<Vec3>,
}

impl Target {
    /// Takes the vertices of `positions` and `normals`, 3 numbers each, that move at all.
    pub fn new(positions: &[f32], normals: &[f32], count: usize) -> Target {
        let (p, n) = (positions.as_chunks::<3>().0, normals.as_chunks::<3>().0);
        let mut out = Target::default();
        for i in 0..count {
            let of = |v: &[[f32; 3]]| v.get(i).map_or(Vec3::ZERO, |v| Vec3::from(*v));
            let (p, n) = (of(p), of(n));
            if p != Vec3::ZERO || n != Vec3::ZERO {
                out.at.push(i as u32);
                out.positions.push(p);
                out.normals.push(n);
            }
        }
        out
    }
}

/// `positions` has 3 numbers per vertex. The others may be empty.
#[derive(Default)]
pub struct Geometry {
    /// What the indices make
    pub mode: Mode,
    /// 3 numbers per vertex
    pub positions: Array<f32>,
    /// 3 numbers per vertex
    pub normals: Array<f32>,
    /// 2 numbers per vertex
    pub uvs: Array<f32>,
    /// A second set of UVs
    pub uvs1: Array<f32>,
    /// RGBA (linear)
    pub colors: Array<f32>,
    /// 4 per vertex
    pub joints: Array<f32>,
    /// 4 per vertex, which add up to 1
    pub weights: Array<f32>,
    /// Vertices: 3 for every triangle, 2 for every line, 1 for every point. Without any, all the
    /// vertices are used in their order.
    pub indices: Array<u32>,
    /// The morph targets
    pub targets: Vec<Target>,
    pub(crate) ends: OnceCell<(Vec3, Vec3)>,
}

impl Geometry {
    fn arrays(&mut self) -> [(&mut Array<f32>, usize); 7] {
        [
            (&mut self.positions, 3),
            (&mut self.normals, 3),
            (&mut self.uvs, 2),
            (&mut self.uvs1, 2),
            (&mut self.colors, 4),
            (&mut self.joints, 4),
            (&mut self.weights, 4),
        ]
    }

    /// How many bytes the numbers take
    pub fn bytes(&mut self) -> usize {
        let targets: usize = self.targets.iter().map(|t| t.at.len() * 28).sum();
        let arrays: usize = self.arrays().iter().map(|(v, _)| v.len() * 4).sum();
        arrays + targets + self.indices.len() * 4
    }

    /// How many vertices are drawn, as often as they are
    pub fn corners(&self) -> usize {
        match self.indices.len() {
            0 => self.positions.len() / 3,
            n => n,
        }
    }

    /// The box around the positions, without those that are not finite
    pub fn extent(&self) -> (Vec3, Vec3) {
        *self.ends.get_or_init(|| extent(&self.positions))
    }

    /// Some files give every part of a model the vertices of the whole model. This keeps the ones in use.
    pub fn drop_unused(&mut self) {
        let count = self.positions.len() / 3;
        if self.corners() >= count {
            return;
        }
        let kept = renumber(self.indices.to_mut());
        let mut new = vec![u32::MAX; count];
        for (to, i) in kept.iter().enumerate() {
            new[*i as usize] = to as u32;
        }
        for (v, n) in self.arrays() {
            if !v.is_empty() {
                *v = kept
                    .iter()
                    .flat_map(|i| &v[*i as usize * n..*i as usize * n + n])
                    .copied()
                    .collect::<Vec<f32>>()
                    .into();
            }
        }
        for t in &mut self.targets {
            let old = std::mem::take(t);
            for (k, at) in old.at.iter().enumerate() {
                if new[*at as usize] != u32::MAX {
                    t.at.push(new[*at as usize]);
                    t.positions.push(old.positions[k]);
                    t.normals.push(old.normals[k]);
                }
            }
        }
    }

    /// Positions and normals with the morph targets added
    pub fn morphed(&self, weights: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let (mut p, mut n) = (self.positions.to_vec(), self.normals.to_vec());
        for (t, w) in self.targets.iter().zip(weights) {
            if *w == 0.0 {
                continue;
            }
            for (to, by) in [(&mut p, &t.positions), (&mut n, &t.normals)] {
                let to = to.as_chunks_mut::<3>().0;
                for (at, by) in t.at.iter().zip(by) {
                    if let Some([x, y, z]) = to.get_mut(*at as usize) {
                        *x += by.x * w;
                        *y += by.y * w;
                        *z += by.z * w;
                    }
                }
            }
        }
        (p, n)
    }
}

/// Morph targets by vertex: each one is read and written once, however many targets move it.
#[derive(Default)]
pub(crate) struct Moves {
    /// For each vertex, where its own in `all` end
    ends: Vec<u32>,
    /// The target, and how far it moves the position and the normal
    all: Vec<(u32, [f32; 6])>,
}

impl Moves {
    pub(crate) fn new(g: &Geometry) -> Moves {
        if g.targets.is_empty() {
            return Moves::default();
        }
        let mut ends = vec![0u32; g.positions.len() / 3];
        for t in &g.targets {
            for some in t.at.chunks(STEP) {
                count_some(&mut ends, some);
            }
        }
        let mut sum = 0;
        for e in &mut ends {
            sum += *e;
            *e = sum - *e;
        }
        let mut all = vec![(0, [0.0; 6]); sum as usize];
        for (k, t) in g.targets.iter().enumerate() {
            let by = t.positions.chunks(STEP).zip(t.normals.chunks(STEP));
            for (at, (p, n)) in t.at.chunks(STEP).zip(by) {
                sort_some(&mut ends, &mut all, k as u32, at, p, n);
            }
        }
        Moves { ends, all }
    }

    pub(crate) fn none(&self) -> bool {
        self.ends.is_empty()
    }

    /// Like [`Geometry::morphed`], in the place of what is in `out`
    pub(crate) fn apply(&self, g: &Geometry, weights: &[f32], out: &mut (Vec<f32>, Vec<f32>)) {
        for (to, from) in [(&mut out.0, &g.positions), (&mut out.1, &g.normals)] {
            to.clear();
            to.extend_from_slice(from);
        }
        let mut first = 0;
        let (p, n) = (out.0.as_chunks_mut::<3>().0, out.1.as_chunks_mut::<3>().0);
        for (k, ends) in self.ends.chunks(STEP).enumerate() {
            let at = k * STEP;
            let n = n.get_mut(at..).unwrap_or_default();
            first = move_some(&self.all, first, ends, weights, &mut p[at..], n);
        }
    }
}

#[inline(never)]
fn count_some(ends: &mut [u32], at: &[u32]) {
    for i in at {
        ends[*i as usize] += 1;
    }
}

#[inline(never)]
fn sort_some(
    ends: &mut [u32],
    all: &mut [(u32, [f32; 6])],
    k: u32,
    at: &[u32],
    p: &[Vec3],
    n: &[Vec3],
) {
    for ((i, p), n) in at.iter().zip(p).zip(n) {
        let to = &mut ends[*i as usize];
        all[*to as usize] = (k, [p.x, p.y, p.z, n.x, n.y, n.z]);
        *to += 1;
    }
}

#[inline(never)]
fn move_some(
    all: &[(u32, [f32; 6])],
    mut first: usize,
    ends: &[u32],
    weights: &[f32],
    p: &mut [[f32; 3]],
    n: &mut [[f32; 3]],
) -> usize {
    for (i, (end, p)) in ends.iter().zip(p).enumerate() {
        let own = &all[first..*end as usize];
        first = *end as usize;
        if own.is_empty() {
            continue;
        }
        let [mut a, mut b, mut c] = *p;
        let [mut d, mut e, mut f] = [0.0; 3];
        for (k, by) in own {
            let w = weights.get(*k as usize).copied().unwrap_or(0.0);
            a += by[0] * w;
            b += by[1] * w;
            c += by[2] * w;
            d += by[3] * w;
            e += by[4] * w;
            f += by[5] * w;
        }
        *p = [a, b, c];
        if let Some([x, y, z]) = n.get_mut(i) {
            *x += d;
            *y += e;
            *z += f;
        }
    }
    first
}

/// The box around points, without those that are not finite: one of these would hide everything.
pub(crate) fn around(points: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
    let none = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let points = points.filter(|p| p.is_finite());
    points.fold(none, |(low, high), p| (low.min(p), high.max(p)))
}

pub(crate) fn extent(positions: &[f32]) -> (Vec3, Vec3) {
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for some in positions.as_chunks::<3>().0.chunks(STEP) {
        let (a, b) = some_extent(some);
        (low, high) = (low.min(a), high.max(b));
    }
    (low, high)
}

#[inline(never)]
fn some_extent(points: &[[f32; 3]]) -> (Vec3, Vec3) {
    // Times 0, a number that is not finite is NaN, and so is every sum with it. Mostly there is none,
    // and nothing has to be asked point by point.
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let mut none = Vec3::ZERO;
    for p in points {
        let p = Vec3::from(*p);
        (low, high) = (low.min(p), high.max(p));
        none += p * 0.0;
    }
    if none == Vec3::ZERO {
        return (low, high);
    }
    around(points.iter().map(|p| Vec3::from(*p)))
}

/// The corners of a box in a place
pub(crate) fn corners((low, high): (Vec3, Vec3), m: Mat4) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |k| {
        let high_at = BVec3::new(k & 1 != 0, k & 2 != 0, k & 4 != 0);
        m.transform_point3(Vec3::select(high_at, high, low))
    })
}

/// Whether every axis still points along one: the box of a shape is then the box of its corners.
pub(crate) fn is_straight(m: Mat4) -> bool {
    [m.x_axis, m.y_axis, m.z_axis].iter().all(|a| {
        let a = a.truncate().abs();
        a.element_sum() - a.max_element() <= a.max_element() * 1e-6
    })
}

fn ends(indices: &[u32]) -> (usize, usize) {
    let low = indices.iter().min().copied().unwrap_or(0);
    let high = indices.iter().max().copied().unwrap_or(0);
    (low as usize, high as usize)
}

/// The bytes that `renumber` takes
pub fn renumber_cost(indices: &[u32]) -> usize {
    let (low, high) = ends(indices);
    (high - low + 1 + indices.len()) * 4
}

/// Makes the indices count only the vertices in use, and gives those in their new order.
pub fn renumber(indices: &mut [u32]) -> Vec<u32> {
    let (low, high) = ends(indices);
    let mut new = vec![u32::MAX; high - low + 1];
    let mut kept = vec![];
    for i in indices {
        let to = &mut new[*i as usize - low];
        if *to == u32::MAX {
            *to = kept.len() as u32;
            kept.push(*i);
        }
        *i = *to;
    }
    kept
}

/// A shape with one material
pub struct Primitive {
    /// The shape
    pub geometry: Geometry,
    /// An index into [`Scene::materials`]. Without one, [`Material::default`] is used.
    pub material: Option<usize>,
}

/// The shapes that a node shows together
pub struct Mesh {
    /// Indices into [`Scene::primitives`]
    pub primitives: Range<usize>,
    /// Of the morph targets
    pub weights: Vec<f32>,
}

/// An image of the file, not decoded
#[derive(Default)]
pub struct Image {
    /// The name in the file
    pub name: String,
    /// Such as `image/png`
    pub mime: String,
    /// The path of another file. Empty when the image is in `bytes`.
    pub file: String,
    /// The encoded image, when it is inside the file
    pub bytes: Vec<u8>,
}

/// Translation, rotation and scale
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    /// Along the three axes
    pub translation: Vec3,
    /// As a quaternion
    pub rotation: Quat,
    /// Along the three axes
    pub scale: Vec3,
}

/// A place in the tree of the model
pub struct Node {
    /// An index into [`Scene::nodes`]
    pub parent: Option<usize>,
    /// From the node to its parent
    pub local: Trs,
    /// Instead of `local`
    pub matrix: Option<Mat4>,
    /// An index into [`Scene::meshes`]
    pub mesh: Option<usize>,
    /// An index into [`Scene::skins`]
    pub skin: Option<usize>,
    /// Of the morph targets
    pub weights: Vec<f32>,
    /// It is in the scene.
    pub shown: bool,
    /// What an editor put between the node and its parent
    pub moved: Option<Mat4>,
}

/// The bones that bend a shape
pub struct Skin {
    /// Indices into [`Scene::nodes`]
    pub joints: Vec<usize>,
    /// For each joint, from the shape as it was bound to the joint
    pub inverse: Vec<Mat4>,
}

/// Which property of a node a [`Track`] changes
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Path {
    /// [`Trs::translation`]
    Translation,
    /// [`Trs::rotation`]
    Rotation,
    /// [`Trs::scale`]
    Scale,
    /// The weights of the morph targets
    Weights,
}

/// How the values between two keys are found
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Curve {
    /// The one before stays.
    Step,
    /// A straight way from one to the next
    Linear,
    /// A cubic spline with tangents, as in glTF
    Cubic,
}

/// How one property of one node changes over time
pub struct Track {
    /// An index into [`Scene::nodes`]
    pub node: usize,
    /// What it changes
    pub path: Path,
    curve: Curve,
    times: Vec<f32>,
    values: Vec<f32>,
    /// Numbers per key
    width: usize,
}

impl Track {
    /// `None` when there are fewer values than the times need.
    pub fn new(
        node: usize,
        path: Path,
        curve: Curve,
        times: Vec<f32>,
        values: Vec<f32>,
    ) -> Option<Track> {
        let per = if curve == Curve::Cubic { 3 } else { 1 };
        let width = match path {
            Path::Translation | Path::Scale => 3,
            Path::Rotation => 4,
            Path::Weights => values.len().checked_div(times.len() * per)?,
        };
        let enough = !times.is_empty() && width > 0 && times.len() * width * per <= values.len();
        enough.then_some(Track {
            node,
            path,
            curve,
            times,
            values,
            width,
        })
    }

    /// The time of the last key, in seconds
    // A model can have thousands of tracks: see `STEP`. And `f32::max` is no instruction of WASM.
    #[inline(never)]
    pub fn end(&self) -> f32 {
        let later = |end: f32, t: &f32| if *t > end { *t } else { end };
        self.times.iter().fold(0.0, later)
    }

    /// The value at a time. Before the first key and after the last one it stays the same.
    pub fn at(&self, time: f32) -> Vec<f32> {
        let mut out = vec![0.0; self.width];
        self.write(time, &mut out);
        out
    }

    /// Like `at`, to where there is room for all numbers of a key
    fn write(&self, time: f32, out: &mut [f32]) {
        let next = self.times.partition_point(|t| *t <= time);
        let w = self.width;
        let cubic = self.curve == Curve::Cubic;
        // A cubic key is [tangent in, value, tangent out].
        let key = |i: usize, part: usize| {
            let at = if cubic { (i * 3 + part) * w } else { i * w };
            &self.values[at..at + w]
        };
        let (a, b) = (next.saturating_sub(1), next.min(self.times.len() - 1));
        let span = self.times[b] - self.times[a];
        if a == b || self.curve == Curve::Step || span <= 0.0 {
            return out[..w].copy_from_slice(key(a, 1));
        }
        let t = (time - self.times[a]) / span;
        let (from, to) = (key(a, 1), key(b, 1));
        if cubic {
            let (leave, into) = (key(a, 2), key(b, 0));
            let (t2, t3) = (t * t, t * t * t);
            for (i, v) in out[..w].iter_mut().enumerate() {
                *v = (2.0 * t3 - 3.0 * t2 + 1.0) * from[i]
                    + (t3 - 2.0 * t2 + t) * span * leave[i]
                    + (3.0 * t2 - 2.0 * t3) * to[i]
                    + (t3 - t2) * span * into[i];
            }
            return;
        }
        if self.path == Path::Rotation {
            let q = |v: &[f32]| unit(Quat::from_slice(v));
            let turned = q(from).slerp(q(to), t);
            return out[..w].copy_from_slice(&turned.to_array());
        }
        for (v, (a, b)) in out.iter_mut().zip(from.iter().zip(to)) {
            *v = a + (b - a) * t;
        }
    }
}

/// `q` with length 1, or no rotation when it has no length
pub fn unit(q: Quat) -> Quat {
    if q.length_squared() > 1e-12 {
        q.normalize()
    } else {
        Quat::IDENTITY
    }
}

/// Tracks that play together
#[derive(Default)]
pub struct Animation {
    /// The name in the file
    pub name: String,
    /// In seconds
    pub duration: f32,
    /// What changes
    pub tracks: Vec<Track>,
}

/// Where everything is at one time
pub struct Pose {
    /// Per node, from the node to the scene
    pub world: Vec<Mat4>,
    /// Per node, of the morph targets
    pub weights: Vec<Vec<f32>>,
}

/// A model in memory. [`gltf::Loader`](crate::gltf::Loader) makes one.
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// # let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/moves.glb"))?;
/// use miru3d_core::gltf::Loader;
///
/// let scene = Loader::new(bytes)?.finish()?;
/// // The pose of the file, and half a second into the first animation
/// let still = scene.pose(None);
/// let moving = scene.pose(Some((0, 0.5)));
/// assert_eq!(still.world.len(), moving.world.len());
/// let (min, max) = scene.bounds(&still);
/// assert!(min.cmple(max).all());
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
pub struct Scene {
    /// What the file is, such as `GLB` or `VRM 1.0`
    pub format: &'static str,
    /// The shapes
    pub primitives: Vec<Primitive>,
    /// Groups of `primitives`
    pub meshes: Vec<Mesh>,
    /// What the surfaces look like
    pub materials: Vec<Material>,
    /// The images, not decoded
    pub images: Vec<Image>,
    /// The tree of the model
    pub nodes: Vec<Node>,
    /// Indices of `nodes`, parents before their children
    pub order: Vec<usize>,
    /// The bones of the shapes that bend
    pub skins: Vec<Skin>,
    /// How the model moves
    pub animations: Vec<Animation>,
    /// What the file has but is not shown
    pub ignored: Vec<String>,
    /// All of them, from all places
    pub splats: Splats,
    /// The nodes that the parts of `splats` belong to, in the order of `nodes`
    pub splat_nodes: Vec<usize>,
}

/// Captures of real places have a few splats far away from the rest, for the sky or by mistake.
/// This box leaves them out when they would make everything else tiny.
fn crowd(count: usize, at: impl Fn(usize) -> Vec3) -> Option<(Vec3, Vec3)> {
    /// So few are no capture.
    const FEW: usize = 1000;
    /// Enough to tell where most of them are
    const LOOK_AT: usize = 200_000;
    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    let every = count.div_ceil(LOOK_AT).max(1);
    let mut some: [Vec<f32>; 3] = Default::default();
    for start in (0..count).step_by(STEP) {
        let (low, high) = box_of_some(start..(start + STEP).min(count), &at);
        (min, max) = (min.min(low), max.max(high));
    }
    if count >= FEW {
        let all = (0..count).step_by(every).map(&at);
        for p in all.filter(|p| p.is_finite()) {
            some.iter_mut()
                .zip(p.to_array())
                .for_each(|(s, v)| s.push(v));
        }
    }
    if min.x > max.x {
        return None;
    }
    if some[0].is_empty() {
        return Some((min, max));
    }
    let edge = some[0].len() / 100;
    let ends = some.map(|mut s| {
        let last = s.len() - 1 - edge;
        let low = *s.select_nth_unstable_by(edge, f32::total_cmp).1;
        (low, *s.select_nth_unstable_by(last, f32::total_cmp).1)
    });
    let (low, high) = (Vec3::from(ends.map(|e| e.0)), Vec3::from(ends.map(|e| e.1)));
    if (max - min).length() <= 3.0 * (high - low).length() {
        return Some((min, max));
    }
    Some((low, high))
}

/// The box of those places that are finite. It does at most `STEP` in a call.
#[inline(never)]
fn box_of_some(some: Range<usize>, at: impl Fn(usize) -> Vec3) -> (Vec3, Vec3) {
    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for p in some.map(at).filter(|p| p.is_finite()) {
        (min, max) = (min.min(p), max.max(p));
    }
    (min, max)
}

impl Scene {
    /// The pose of the file itself, or of an animation at a time.
    pub fn pose(&self, animation: Option<(usize, f32)>) -> Pose {
        let mut local: Vec<Trs> = self.nodes.iter().map(|n| n.local).collect();
        let mut matrix: Vec<Option<Mat4>> = self.nodes.iter().map(|n| n.matrix).collect();
        let mut weights: Vec<Vec<f32>> = self
            .nodes
            .iter()
            .map(|n| match n.mesh {
                Some(m) if n.weights.is_empty() => self.meshes[m].weights.clone(),
                _ => n.weights.clone(),
            })
            .collect();
        let playing = animation.and_then(|(i, time)| Some((self.animations.get(i)?, time)));
        if let Some((animation, time)) = playing {
            for t in &animation.tracks {
                if t.path == Path::Weights {
                    weights[t.node] = t.at(time);
                    continue;
                }
                let mut v = [0.0; 4];
                t.write(time, &mut v);
                let node = &mut local[t.node];
                match t.path {
                    Path::Translation => node.translation = Vec3::from_slice(&v),
                    Path::Rotation => node.rotation = unit(Quat::from_array(v)),
                    _ => node.scale = Vec3::from_slice(&v),
                }
                matrix[t.node] = None;
            }
        }
        let mut world = vec![Mat4::IDENTITY; self.nodes.len()];
        for i in &self.order {
            let l = local[*i];
            let own = matrix[*i].unwrap_or_else(|| {
                Mat4::from_scale_rotation_translation(l.scale, l.rotation, l.translation)
            });
            let n = &self.nodes[*i];
            let own = n.moved.map_or(own, |m| m * own);
            world[*i] = n.parent.map_or(own, |p| world[p] * own);
        }
        Pose { world, weights }
    }

    /// The matrices of a skin: from the shape as it was bound to the scene.
    pub fn joints(&self, skin: usize, pose: &Pose) -> impl Iterator<Item = Mat4> {
        let s = &self.skins[skin];
        let each = s.joints.iter().zip(&s.inverse);
        each.map(|(j, inverse)| pose.world[*j] * inverse)
    }

    /// (node, primitive) of everything that is drawn
    pub fn instances(&self) -> impl Iterator<Item = (usize, usize)> {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.shown)
            .flat_map(|(i, n)| {
                let mesh = n.mesh.map(|m| self.meshes[m].primitives.clone());
                mesh.into_iter().flatten().map(move |p| (i, p))
            })
    }

    /// The box around the model, with the skins and the morph targets applied
    pub fn bounds(&self, pose: &Pose) -> (Vec3, Vec3) {
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        // A large shape that many nodes show would take minutes point by point. Past this
        // many points, the corners of its own box stand for it: a little too large where
        // it is turned.
        let mut left = 20_000_000usize;
        // What is still spent past it, on shapes that bend
        let mut bent = 4_000_000usize;
        let mut made: (Option<usize>, Vec<Mat4>) = (None, vec![]);
        for (node, primitive) in self.instances() {
            let g = &self.primitives[primitive].geometry;
            let all = g.positions.as_chunks::<3>().0;
            let bends = (self.nodes[node].skin.is_some() && !g.joints.is_empty())
                || (!g.targets.is_empty() && pose.weights[node].iter().any(|w| *w != 0.0));
            let over = all.len() > left;
            // Where it is not turned, its own box is exactly the one that its points make.
            if !bends && (over || is_straight(pose.world[node])) || over && bent == 0 {
                let (low, high) = around(corners(g.extent(), pose.world[node]));
                (min, max) = (min.min(low), max.max(high));
                continue;
            }
            // Its points are all between these. When those are inside already, none can matter.
            let inside = |p: Vec3| p.cmpge(min).all() && p.cmple(max).all();
            if !bends && corners(g.extent(), pose.world[node]).all(inside) {
                continue;
            }
            left = left.saturating_sub(all.len());
            // A shape that bends has no box to stand for it. Past the budget, some thousand of
            // its points do, as long as there is something left for that too.
            let step = if over { all.len() / 4096 + 1 } else { 1 };
            if over {
                bent = bent.saturating_sub(all.len() / step + 1);
            }
            let morphed;
            let mut positions = &g.positions[..];
            if !over && pose.weights[node].iter().any(|w| *w != 0.0) && !g.targets.is_empty() {
                morphed = g.morphed(&pose.weights[node]).0;
                positions = &morphed;
            }
            let points = positions.as_chunks::<3>().0;
            let some = |count: usize| (0..count.div_ceil(step)).map(|i| i * step);
            let (low, high) = match self.nodes[node].skin.filter(|_| !g.joints.is_empty()) {
                None => {
                    let world = pose.world[node];
                    around(some(points.len()).map(|i| world.transform_point3(points[i].into())))
                }
                Some(skin) => {
                    if made.0 != Some(skin) {
                        made = (Some(skin), self.joints(skin, pose).collect());
                        let cost = made.1.len();
                        (left, bent) = (left.saturating_sub(cost), bent.saturating_sub(cost));
                    }
                    let m = &made.1;
                    let (joints, weights) =
                        (g.joints.as_chunks::<4>().0, g.weights.as_chunks::<4>().0);
                    let count = points.len().min(joints.len()).min(weights.len());
                    around(some(count).map(|i| {
                        let (p, j, w) = (points[i].into(), joints[i], weights[i]);
                        let part = |k: usize| m[j[k] as usize].transform_point3(p) * w[k];
                        part(0) + part(1) + part(2) + part(3)
                    }))
                }
            };
            (min, max) = (min.min(low), max.max(high));
        }
        let all = self.splats.data.as_chunks::<WIDTH>().0;
        let at = |i: usize| {
            let [x, y, z, part, ..] = all[i];
            let node = self.splat_nodes.get(part as usize & 0xffff);
            let p = Vec3::from_array([x, y, z].map(f32::from_bits));
            node.map_or(Vec3::NAN, |n| pose.world[*n].transform_point3(p))
        };
        if let Some((low, high)) = crowd(all.len(), at) {
            (min, max) = (min.min(low), max.max(high));
        }
        if min.x > max.x {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        (min, max)
    }

    /// How many points, lines and triangles are drawn. A shape in two places counts twice.
    pub fn counts(&self) -> [usize; 3] {
        let mut out = [0; 3];
        for (_, p) in self.instances() {
            let g = &self.primitives[p].geometry;
            let per = g.mode as usize + 1;
            out[per - 1] += g.corners() / per;
        }
        out
    }

    /// Nodes that have a mesh
    pub fn mesh_count(&self) -> usize {
        let has = |(i, n): &(usize, &Node)| {
            let mesh = n.mesh.filter(|_| n.shown);
            mesh.is_some_and(|m| !self.meshes[m].primitives.is_empty())
                || self.splat_nodes.binary_search(i).is_ok()
        };
        self.nodes.iter().enumerate().filter(has).count()
    }

    /// The joints of all skins, each one once
    pub fn bone_count(&self) -> usize {
        let mut all: Vec<usize> = self.skins.iter().flat_map(|s| s.joints.clone()).collect();
        all.sort_unstable();
        all.dedup();
        all.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morph_targets_by_vertex_move_it_as_far() {
        let count = STEP + 9;
        let numbers = |by: usize| -> Vec<f32> {
            let all = 0..count * 3;
            // Each target leaves some vertices where they are.
            all.map(|i| (i / 3 % by % 2 * (i % 11)) as f32 * 0.25)
                .collect()
        };
        for normals in [true, false] {
            let some = |by| if normals { numbers(by) } else { vec![] };
            let g = Geometry {
                positions: numbers(2).into(),
                normals: some(3).into(),
                targets: [5, 4, 7]
                    .map(|by| Target::new(&numbers(by), &some(by + 1), count))
                    .into(),
                ..Geometry::default()
            };
            let moves = Moves::new(&g);
            let mut out = Default::default();
            for weights in [
                vec![0.5, -2.0, 0.25],
                vec![0.0, 1.0, 0.0],
                vec![1.0],
                vec![],
            ] {
                moves.apply(&g, &weights, &mut out);
                assert!(out == g.morphed(&weights), "{weights:?}");
            }
        }
        assert!(Moves::new(&Geometry::default()).none());
    }
}
