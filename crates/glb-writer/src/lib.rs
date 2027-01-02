//! Writes a GLB (binary glTF 2.0). Every importer turns its format into this one,
//! so the viewer itself only ever reads glTF.

mod bytes;
mod corners;
mod import;
mod limits;
pub mod poly;
pub mod same;
pub mod words;
pub use bytes::Bytes;
pub use corners::{Corner, Corners, cross, smooth, unit};
pub use import::*;
pub use limits::*;
#[doc(hidden)]
pub use miru3d_memory as memory;
use miru3d_splats::{EXTENSION, Splats, WIDTH};

/// How much a loop over a large model should do in one call. Browsers run WASM in a slow form at first,
/// and only go over to the fast one when a function is called again: in one long call it would stay
/// slow.
pub const STEP: usize = 4096;

/// An image on a surface
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    /// From `Glb::image` or `Glb::image_file`
    pub image: usize,
    /// Which of `Primitive::uvs`
    pub set: usize,
    pub offset: [f32; 2],
    /// In radians, as in KHR_texture_transform
    pub rotation: f32,
    pub scale: [f32; 2],
    /// Whether the edge goes on instead of the image starting again, across and down
    pub clamp: [bool; 2],
}

impl Texture {
    pub fn new(image: usize) -> Texture {
        Texture {
            image,
            set: 0,
            offset: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
            clamp: [false; 2],
        }
    }

    /// Moves the image as a format with V going up does it: `m` turns UVs, with 1 below them, into
    /// places on the image. glTF has V going down, so the move is turned over with it.
    pub fn placed(self, [[a, b, x], [c, d, y]]: [[f64; 3]; 2]) -> Texture {
        let across = a.hypot(c);
        if across == 0.0 {
            return self;
        }
        Texture {
            offset: [x + b, 1.0 - d - y].map(|v| v as f32),
            rotation: c.atan2(a) as f32,
            scale: [across, (a * d - b * c) / across].map(|v| v as f32),
            ..self
        }
    }
}

#[derive(Clone, Debug)]
pub struct Material {
    pub name: String,
    /// RGBA, linear. Below 1, the last one makes it transparent.
    pub color: [f32; 4],
    pub metalness: f32,
    pub roughness: f32,
    /// Linear
    pub emissive: [f32; 3],
    pub map: Option<Texture>,
    pub normal_map: Option<Texture>,
    pub emissive_map: Option<Texture>,
    /// Roughness in green, metalness in blue
    pub metal_rough_map: Option<Texture>,
    /// In red
    pub occlusion_map: Option<Texture>,
    /// Leaves out the parts where the alpha of `map` is below this
    pub cutout: Option<f32>,
    /// Lets the light through as the alpha of `map` or of the vertices says
    pub blend: bool,
}

impl Default for Material {
    fn default() -> Material {
        Material {
            name: "default".into(),
            color: [0.8, 0.8, 0.8, 1.0],
            metalness: 0.0,
            roughness: 0.8,
            emissive: [0.0; 3],
            map: None,
            normal_map: None,
            emissive_map: None,
            metal_rough_map: None,
            occlusion_map: None,
            cutout: None,
            blend: false,
        }
    }
}

/// The offsets of one morph target. `normals` may be empty.
#[derive(Default)]
pub struct Target {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Shape {
    #[default]
    Triangles,
    /// Every two vertices are a line.
    Lines,
    Points,
}

/// A shape with one material. Only the positions have to be there.
#[derive(Default)]
pub struct Primitive<'a> {
    pub shape: Shape,
    pub positions: &'a [f32],
    pub normals: &'a [f32],
    /// Up to two sets. The origin is the top left corner of the image, as in glTF.
    pub uvs: &'a [Vec<f32>],
    /// RGBA, linear
    pub colors: &'a [f32],
    /// Four for every vertex, together with `weights`
    pub joints: &'a [u16],
    pub weights: &'a [f32],
    pub targets: &'a [Target],
    /// Without any, the vertices are used in their order.
    pub indices: &'a [u32],
    /// From `Glb::material`
    pub material: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    /// Instead of the three above, column by column. Such a node cannot be animated.
    pub matrix: Option<[f32; 16]>,
    /// Indices of nodes, which may be added later
    pub children: Vec<usize>,
    /// From `Glb::mesh`
    pub mesh: Option<usize>,
    /// From `Glb::skin`
    pub skin: Option<usize>,
}

impl Default for Node {
    fn default() -> Node {
        Node {
            name: String::new(),
            translation: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            matrix: None,
            children: vec![],
            mesh: None,
            skin: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Path {
    Translation,
    Rotation,
    Scale,
    /// One number for every morph target of the mesh
    Weights,
}

/// What happens between two times
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Curve {
    #[default]
    Linear,
    /// The value stays until the next time.
    Step,
    /// Every time has three values: the slope before it, the value, and the slope after it.
    Cubic,
}

/// How one property of a node changes
#[derive(Debug)]
pub struct Channel {
    pub node: usize,
    pub path: Path,
    pub curve: Curve,
    /// In seconds
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

#[derive(Default)]
pub struct Glb {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
    images: Vec<String>,
    samplers: Vec<String>,
    textures: Vec<String>,
    materials: Vec<String>,
    /// The material for surfaces that have none
    plain: Option<usize>,
    meshes: Vec<String>,
    nodes: Vec<Node>,
    skins: Vec<String>,
    animations: Vec<String>,
}

/// About how many bytes the text about a node or a list of numbers takes
const JSON: usize = 300;

const FLOAT: u32 = 5126;
const U32: u32 = 5125;
const U16: u32 = 5123;

impl Glb {
    /// Embeds an encoded image. The viewer recognizes it by its bytes, so any kind may be given.
    pub fn image(&mut self, name: &str, bytes: &[u8]) -> usize {
        let view = self.view(bytes);
        let mime = if bytes.starts_with(&[0xff, 0xd8]) {
            "image/jpeg"
        } else {
            "image/png"
        };
        self.images.push(format!(
            r#"{{"name":{},"bufferView":{view},"mimeType":"{mime}"}}"#,
            text(fits(name)),
        ));
        self.images.len() - 1
    }

    /// Names an image next to the model. The viewer looks for it.
    pub fn image_file(&mut self, name: &str) -> usize {
        self.images
            .push(format!(r#"{{"uri":"{}"}}"#, uri(fits(name))));
        self.images.len() - 1
    }

    pub fn material(&mut self, m: &Material) -> usize {
        let map = |glb: &mut Glb, name: &str, t: &Option<Texture>| match t {
            Some(t) => format!(r#","{name}":{}"#, glb.texture(t)),
            None => String::new(),
        };
        let base = map(self, "baseColorTexture", &m.map);
        let normal = map(self, "normalTexture", &m.normal_map);
        let emissive = map(self, "emissiveTexture", &m.emissive_map);
        let metal_rough = map(self, "metallicRoughnessTexture", &m.metal_rough_map);
        let occlusion = map(self, "occlusionTexture", &m.occlusion_map);
        let alpha = match m.cutout {
            _ if m.blend || m.color[3] < 1.0 => r#","alphaMode":"BLEND""#.into(),
            Some(cut) => format!(r#","alphaMode":"MASK","alphaCutoff":{}"#, number(cut)),
            None => String::new(),
        };
        self.materials.push(format!(
            r#"{{"name":{},"doubleSided":true{alpha},"emissiveFactor":[{}],"pbrMetallicRoughness":{{"baseColorFactor":[{}],"metallicFactor":{},"roughnessFactor":{}{base}{metal_rough}}}{normal}{emissive}{occlusion}}}"#,
            text(fits(&m.name)),
            numbers(&m.emissive),
            numbers(&m.color),
            number(m.metalness),
            number(m.roughness),
        ));
        self.materials.len() - 1
    }

    /// The gray material for surfaces without one. Made only when it is asked for, because the
    /// viewer lists the materials.
    pub fn plain(&mut self) -> usize {
        if let Some(i) = self.plain {
            return i;
        }
        let i = self.material(&Material::default());
        self.plain = Some(i);
        i
    }

    /// `weights` are those of the morph targets.
    pub fn mesh(&mut self, name: &str, primitives: &[Primitive], weights: &[f32]) -> usize {
        let all: Vec<String> = primitives.iter().map(|p| self.primitive(p)).collect();
        let weights = if weights.is_empty() {
            String::new()
        } else {
            format!(r#","weights":[{}]"#, numbers(weights))
        };
        self.meshes.push(format!(
            r#"{{"name":{},"primitives":[{}]{weights}}}"#,
            text(fits(name)),
            all.join(",")
        ));
        self.meshes.len() - 1
    }

    /// A mesh of splats. Its extension in `KHR_gaussian_splatting` is only for the viewer.
    pub fn splats(&mut self, name: &str, splats: Splats) -> usize {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for some in splats.data.chunks(STEP * WIDTH) {
            reach(&places(some), &mut min, &mut max);
        }
        let range = range(&min, &max);
        let (count, degree) = (splats.len(), splats.degree);
        let data = self.strided(&splats.data, WIDTH * 4);
        let position = self.accessor(data, FLOAT, count, "VEC3", &range);
        let shine = match degree {
            0 => String::new(),
            _ => format!(r#","shine":{}"#, self.pack(&splats.shine)),
        };
        let space = if splats.linear {
            "lin_rec709_display"
        } else {
            "srgb_rec709_display"
        };
        self.meshes.push(format!(
            r#"{{"name":{},"primitives":[{{"mode":0,"attributes":{{"POSITION":{position}}},"extensions":{{"KHR_gaussian_splatting":{{"kernel":"ellipse","colorSpace":"{space}","extensions":{{"{EXTENSION}":{{"data":{data}{shine},"degree":{degree}}}}}}}}}}}]}}"#,
            text(fits(name)),
        ));
        self.meshes.len() - 1
    }

    pub fn node(&mut self, mut node: Node) -> usize {
        // It fails in the end when there is no room.
        write(JSON);
        if fits(&node.name).len() < node.name.len() {
            node.name = String::new();
        }
        self.nodes.push(node);
        self.nodes.len() - 1
    }

    /// `inverse` has a matrix for every joint, column by column.
    pub fn skin(&mut self, joints: &[usize], inverse: &[[f32; 16]]) -> usize {
        let i = self.floats(inverse.as_flattened(), "MAT4", 16, "");
        self.skins.push(format!(
            r#"{{"joints":[{}],"inverseBindMatrices":{i}}}"#,
            list(joints)
        ));
        self.skins.len() - 1
    }

    pub fn animation(&mut self, name: &str, channels: &[Channel]) {
        let (mut samplers, mut targets) = (vec![], vec![]);
        for (i, c) in channels.iter().enumerate() {
            let input = self.floats(&c.times, "SCALAR", 1, &bounds::<1>(&c.times));
            let (path, kind, parts) = match c.path {
                Path::Translation => ("translation", "VEC3", 3),
                Path::Rotation => ("rotation", "VEC4", 4),
                Path::Scale => ("scale", "VEC3", 3),
                Path::Weights => ("weights", "SCALAR", 1),
            };
            let output = self.floats(&c.values, kind, parts, "");
            let curve = match c.curve {
                Curve::Linear => "",
                Curve::Step => r#","interpolation":"STEP""#,
                Curve::Cubic => r#","interpolation":"CUBICSPLINE""#,
            };
            samplers.push(format!(r#"{{"input":{input},"output":{output}{curve}}}"#));
            targets.push(format!(
                r#"{{"sampler":{i},"target":{{"node":{},"path":"{path}"}}}}"#,
                c.node
            ));
        }
        self.animations.push(format!(
            r#"{{"name":{},"samplers":[{}],"channels":[{}]}}"#,
            text(fits(name)),
            samplers.join(","),
            targets.join(",")
        ));
    }

    pub fn finish(self) -> Vec<u8> {
        let part = |name: &str, items: &[String]| {
            if items.is_empty() {
                String::new()
            } else {
                format!(r#","{name}":[{}]"#, items.join(","))
            }
        };
        let mut below = vec![false; self.nodes.len()];
        for c in self.nodes.iter().flat_map(|n| &n.children) {
            if let Some(b) = below.get_mut(*c) {
                *b = true;
            }
        }
        let roots: Vec<usize> = (0..below.len()).filter(|i| !below[*i]).collect();
        let nodes: Vec<String> = self.nodes.iter().map(node_json).collect();
        let mut json = [
            format!(
                r#"{{"asset":{{"version":"2.0","generator":"miru3d"}},"scene":0,"scenes":[{{"nodes":[{}]}}]"#,
                list(&roots)
            ),
            part("nodes", &nodes),
            part("meshes", &self.meshes),
            part("materials", &self.materials),
            part("samplers", &self.samplers),
            part("textures", &self.textures),
            part("images", &self.images),
            part("skins", &self.skins),
            part("animations", &self.animations),
            part("accessors", &self.accessors),
            part("bufferViews", &self.views),
            format!(r#","buffers":[{{"byteLength":{}}}]}}"#, self.bin.len()),
        ]
        .concat()
        .into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let total = 12 + 8 + json.len() + 8 + self.bin.len();
        let mut head = Vec::with_capacity(total - self.bin.len());
        head.extend(b"glTF");
        head.extend(2u32.to_le_bytes());
        head.extend((total as u32).to_le_bytes());
        head.extend((json.len() as u32).to_le_bytes());
        head.extend(b"JSON");
        head.extend(json);
        head.extend((self.bin.len() as u32).to_le_bytes());
        head.extend(b"BIN\0");
        // Moved up in its own memory: a second one would take far longer, and twice the room.
        let mut out = self.bin;
        out.splice(0..0, head);
        out
    }

    fn texture(&mut self, t: &Texture) -> String {
        let wrap = t.clamp.map(|c| if c { 33071 } else { 10497 });
        let sampler = format!(r#"{{"wrapS":{},"wrapT":{}}}"#, wrap[0], wrap[1]);
        let sampler = same(&mut self.samplers, sampler);
        let texture = format!(r#"{{"source":{},"sampler":{sampler}}}"#, t.image);
        let index = same(&mut self.textures, texture);
        let moved = if (t.offset, t.rotation, t.scale) == ([0.0; 2], 0.0, [1.0; 2]) {
            String::new()
        } else {
            format!(
                r#","extensions":{{"KHR_texture_transform":{{"offset":[{}],"rotation":{},"scale":[{}]}}}}"#,
                numbers(&t.offset),
                number(t.rotation),
                numbers(&t.scale)
            )
        };
        format!(r#"{{"index":{index},"texCoord":{}{moved}}}"#, t.set)
    }

    fn primitive(&mut self, p: &Primitive) -> String {
        let count = p.positions.len() / 3;
        let uvs: usize = p.uvs.iter().map(Vec::len).sum();
        let floats = p.positions.len() + p.normals.len() + uvs + p.weights.len();
        let shorts = p.colors.len() + p.joints.len();
        // Without this, it grows step by step and is moved each time.
        self.bin
            .reserve((floats + p.indices.len()) * 4 + shorts * 2 + 4096);
        let i = self.floats(p.positions, "VEC3", 3, &bounds::<3>(p.positions));
        let mut attributes = format!(r#""POSITION":{i}"#);
        if p.normals.len() == count * 3 {
            let i = self.floats(p.normals, "VEC3", 3, "");
            attributes += &format!(r#","NORMAL":{i}"#);
        }
        for (set, uvs) in p.uvs.iter().enumerate() {
            if uvs.len() == count * 2 {
                let i = self.floats(uvs, "VEC2", 2, "");
                attributes += &format!(r#","TEXCOORD_{set}":{i}"#);
            }
        }
        if p.colors.len() == count * 4 {
            let short = |c: &f32| (c.clamp(0.0, 1.0) * 65535.0).round() as u16;
            let colors: Vec<u16> = p.colors.iter().map(short).collect();
            let i = self.shorts(&colors, r#","normalized":true"#);
            attributes += &format!(r#","COLOR_0":{i}"#);
        }
        if p.joints.len() == count * 4 && p.weights.len() == count * 4 {
            let joints = self.shorts(p.joints, "");
            let weights = self.floats(p.weights, "VEC4", 4, "");
            attributes += &format!(r#","JOINTS_0":{joints},"WEIGHTS_0":{weights}"#);
        }
        let mut out = format!(r#"{{"attributes":{{{attributes}}}"#);
        let mut targets = vec![];
        for t in p.targets {
            let i = self.floats(&t.positions, "VEC3", 3, &bounds::<3>(&t.positions));
            let mut target = format!(r#"{{"POSITION":{i}"#);
            if t.normals.len() == count * 3 {
                let i = self.floats(&t.normals, "VEC3", 3, "");
                target += &format!(r#","NORMAL":{i}"#);
            }
            targets.push(target + "}");
        }
        if !targets.is_empty() {
            out += &format!(r#","targets":[{}]"#, targets.join(","));
        }
        if !p.indices.is_empty() {
            let view = self.pack(p.indices);
            let i = self.accessor(view, U32, p.indices.len(), "SCALAR", "");
            out += &format!(r#","indices":{i}"#);
        }
        if let Some(i) = p.material {
            out += &format!(r#","material":{i}"#);
        }
        out += match p.shape {
            Shape::Triangles => "",
            Shape::Lines => r#","mode":1"#,
            Shape::Points => r#","mode":0"#,
        };
        out + "}"
    }

    fn view(&mut self, bytes: &[u8]) -> usize {
        // It fails in the end when there is no room.
        let bytes = if write(bytes.len() + JSON) {
            bytes
        } else {
            &[]
        };
        let (start, len) = (self.bin.len(), bytes.len());
        self.bin.extend_from_slice(bytes);
        self.bin.resize((start + len).next_multiple_of(4), 0);
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{start},"byteLength":{len}}}"#
        ));
        self.views.len() - 1
    }

    fn pack<T: Plain>(&mut self, values: &[T]) -> usize {
        const { assert!(cfg!(target_endian = "little")) };
        // SAFETY: a `Plain` number has no padding, so it can be read as bytes.
        self.view(unsafe {
            std::slice::from_raw_parts(values.as_ptr().cast(), size_of_val(values))
        })
    }

    /// A view whose elements are `stride` bytes apart
    fn strided(&mut self, values: &[u32], stride: usize) -> usize {
        let i = self.pack(values);
        self.views[i].pop();
        self.views[i] += &format!(r#","byteStride":{stride}}}"#);
        i
    }

    /// Numbers that are not finite become 0, because one of them could hide the whole model.
    fn floats(&mut self, values: &[f32], kind: &str, parts: usize, extra: &str) -> usize {
        let view = if values.chunks(STEP).all(all_finite) {
            self.pack(values)
        } else {
            let finite = |v: &f32| if v.is_finite() { *v } else { 0.0 };
            self.pack(&values.iter().map(finite).collect::<Vec<_>>())
        };
        self.accessor(view, FLOAT, values.len() / parts, kind, extra)
    }

    fn shorts(&mut self, values: &[u16], extra: &str) -> usize {
        let view = self.pack(values);
        self.accessor(view, U16, values.len() / 4, "VEC4", extra)
    }

    fn accessor(
        &mut self,
        view: usize,
        component: u32,
        count: usize,
        kind: &str,
        extra: &str,
    ) -> usize {
        self.accessors.push(format!(
            r#"{{"bufferView":{view},"componentType":{component},"count":{count},"type":"{kind}"{extra}}}"#
        ));
        self.accessors.len() - 1
    }
}

/// What goes into the file as it is in memory
trait Plain: Copy {}
impl Plain for f32 {}
impl Plain for u32 {}
impl Plain for u16 {}

/// Times 0, a number that is not finite is NaN, and so is every sum with it.
#[inline(never)]
fn all_finite(values: &[f32]) -> bool {
    let (rows, rest) = values.as_chunks::<4>();
    let mut none = [0.0; 4];
    for row in rows {
        none = [0, 1, 2, 3].map(|k| none[k] + row[k] * 0.0);
    }
    none == [0.0; 4] && rest.iter().all(|v| v.is_finite())
}

fn node_json(n: &Node) -> String {
    let mut out = format!(r#"{{"name":{}"#, text(&n.name));
    out += &match &n.matrix {
        Some(m) => format!(r#","matrix":[{}]"#, numbers(m)),
        None => format!(
            r#","translation":[{}],"rotation":[{}],"scale":[{}]"#,
            numbers(&n.translation),
            numbers(&n.rotation),
            numbers(&n.scale)
        ),
    };
    if !n.children.is_empty() {
        out += &format!(r#","children":[{}]"#, list(&n.children));
    }
    if let Some(i) = n.mesh {
        out += &format!(r#","mesh":{i}"#);
    }
    if let Some(i) = n.skin {
        out += &format!(r#","skin":{i}"#);
    }
    out + "}"
}

/// The index of `item`, which is added when it is not there yet.
fn same(list: &mut Vec<String>, item: String) -> usize {
    list.iter().position(|i| *i == item).unwrap_or_else(|| {
        list.push(item);
        list.len() - 1
    })
}

fn bounds<const N: usize>(values: &[f32]) -> String {
    let (mut min, mut max) = ([f32::INFINITY; N], [f32::NEG_INFINITY; N]);
    for some in values.as_chunks::<N>().0.chunks(STEP) {
        reach(some, &mut min, &mut max);
    }
    range(&min, &max)
}

fn range(min: &[f32], max: &[f32]) -> String {
    format!(r#","min":[{}],"max":[{}]"#, numbers(min), numbers(max))
}

#[inline(never)]
fn places(splats: &[u32]) -> Vec<[f32; 3]> {
    let all = splats.as_chunks::<WIDTH>().0.iter();
    all.map(|s| [s[0], s[1], s[2]].map(f32::from_bits))
        .collect()
}

#[inline(never)]
fn reach<const N: usize>(values: &[[f32; N]], min: &mut [f32; N], max: &mut [f32; N]) {
    let (mut low, mut high) = (*min, *max);
    for v in values {
        for k in 0..N {
            low[k] = if v[k] < low[k] { v[k] } else { low[k] };
            high[k] = if v[k] > high[k] { v[k] } else { high[k] };
        }
    }
    (*min, *max) = (low, high);
}

fn list(values: &[usize]) -> String {
    values
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn numbers(values: &[f32]) -> String {
    let all: Vec<String> = values.iter().map(|v| number(*v)).collect();
    all.join(",")
}

/// JSON has no NaN and no infinity.
fn number(v: f32) -> String {
    if v.is_finite() {
        v.to_string()
    } else {
        "0".into()
    }
}

fn text(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

/// A path as a relative URI. Everything that could mean something else is escaped.
fn uri(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/.-_".contains(&b) {
            out.push(b as char);
        } else {
            out += &format!("%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text_and_keeps_numbers_finite() {
        assert_eq!(text("a\"b\\c\n"), r#""a\"b\\c\u000a""#);
        assert_eq!(number(f32::NAN), "0");
        assert_eq!(number(0.25), "0.25");
        assert_eq!(uri("a b/c:%.png"), "a%20b/c%3A%25.png");
    }

    #[test]
    fn chunks_are_aligned() {
        let mut g = Glb::default();
        g.image("dot", &[1, 2, 3]);
        let out = g.finish();
        assert_eq!(out.len() % 4, 0);
        assert_eq!(
            u32::from_le_bytes(out[8..12].try_into().unwrap()) as usize,
            out.len()
        );
    }
}
