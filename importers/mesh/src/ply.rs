use miru3d_glb_writer::poly::triangulate;
use miru3d_glb_writer::words::{digits, find, float};
use miru3d_glb_writer::{
    Code, Converted, Failure, Glb, Material, Node, Primitive, STEP, Shape, Texture, beside, room,
    to_linear,
};
use ply_rs_bw::parser::{Parser, Reader};
use ply_rs_bw::ply::{ElementDef, Encoding, PropertyAccess, PropertyType, ScalarType};

/// The crate reads the header only. Its way to read the rest asks for the name of every number.
struct Nothing;
impl PropertyAccess for Nothing {
    fn new() -> Nothing {
        Nothing
    }
}

/// What a number of a vertex is for. The second number tells which one of it: x, y or z.
#[derive(Clone, Copy)]
enum Use {
    Position(usize),
    Normal(usize),
    /// Numbers of light from 0 to 1, or floats
    Color(usize),
    /// Captures of real places as splats keep the color as the first part of a wave.
    Wave(usize),
    Uv(usize),
    /// Of a face: numbers of vertices
    Corners,
    /// Of a face: two numbers for every corner
    Uvs,
    Nothing,
}

impl Use {
    fn new(name: &str, list: bool) -> Use {
        match name {
            "vertex_indices" | "vertex_index" if list => Use::Corners,
            "texcoord" if list => Use::Uvs,
            _ if list => Use::Nothing,
            "x" => Use::Position(0),
            "y" => Use::Position(1),
            "z" => Use::Position(2),
            "nx" => Use::Normal(0),
            "ny" => Use::Normal(1),
            "nz" => Use::Normal(2),
            "red" | "diffuse_red" | "r" => Use::Color(0),
            "green" | "diffuse_green" | "g" => Use::Color(1),
            "blue" | "diffuse_blue" | "b" => Use::Color(2),
            "f_dc_0" => Use::Wave(0),
            "f_dc_1" => Use::Wave(1),
            "f_dc_2" => Use::Wave(2),
            "s" | "u" | "texture_u" => Use::Uv(0),
            "t" | "v" | "texture_v" => Use::Uv(1),
            _ => Use::Nothing,
        }
    }

    fn turned(self, kind: &ScalarType, v: f32) -> f32 {
        match self {
            Use::Color(_) => to_linear(match kind {
                ScalarType::Float | ScalarType::Double => v,
                ScalarType::UShort => v / 65535.0,
                _ => v / 255.0,
            }),
            Use::Wave(_) => to_linear(0.5 + 0.282_094_8 * v),
            Use::Uv(1) => 1.0 - v,
            _ => v,
        }
    }
}

struct Column {
    /// What the count of a list is
    list: Option<ScalarType>,
    kind: ScalarType,
    to: Use,
}

/// The arrays of the vertices. Those that the file does not have stay empty.
#[derive(Default)]
struct Vertices {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    /// Linear
    colors: Vec<[f32; 4]>,
    uvs: Vec<[f32; 2]>,
}

impl Vertices {
    /// The array for a number, how many it has for every vertex, and which one of these it is
    fn of(&mut self, to: Use) -> Option<(&mut [f32], usize, usize)> {
        let (all, width, k) = match to {
            Use::Position(k) => (self.positions.as_flattened_mut(), 3, k),
            Use::Normal(k) => (self.normals.as_flattened_mut(), 3, k),
            Use::Color(k) | Use::Wave(k) => (self.colors.as_flattened_mut(), 4, k),
            Use::Uv(k) => (self.uvs.as_flattened_mut(), 2, k),
            _ => return None,
        };
        (!all.is_empty()).then_some((all, width, k))
    }

    /// The same vertices in another order, or only some of them
    fn picked(&self, from: impl Iterator<Item = usize> + Clone) -> Vertices {
        fn pick<T: Copy>(all: &[T], from: impl Iterator<Item = usize>) -> Vec<T> {
            from.filter_map(|i| all.get(i).copied()).collect()
        }
        Vertices {
            positions: pick(&self.positions, from.clone()),
            normals: pick(&self.normals, from.clone()),
            colors: pick(&self.colors, from.clone()),
            uvs: pick(&self.uvs, from),
        }
    }
}

#[derive(Default)]
struct Faces {
    /// Numbers of vertices. One below 0 becomes one that is too large, and there is no such vertex.
    corners: Vec<u32>,
    uvs: Vec<f32>,
    /// Where the corners and the `uvs` of every face end
    ends: Vec<[u32; 2]>,
    /// Whether some do not have three corners, or have `uvs`
    mixed: bool,
}

impl Faces {
    fn end(&mut self) {
        let end = [self.corners.len() as u32, self.uvs.len() as u32];
        self.mixed |= end != [self.ends.len() as u32 * 3 + 3, 0];
        self.ends.push(end);
    }

    /// The corners and the `uvs` of every face
    fn iter(&self) -> impl Iterator<Item = (&[u32], &[f32])> {
        let mut start = [0; 2];
        self.ends.iter().map(move |end| {
            let [from, to] = [start, *end].map(|e| e.map(|e| e as usize));
            start = *end;
            (&self.corners[from[0]..to[0]], &self.uvs[from[1]..to[1]])
        })
    }
}

/// The part of the file after the header
struct Body<'a> {
    bytes: &'a [u8],
    at: usize,
    encoding: Encoding,
}

fn size(kind: &ScalarType) -> usize {
    match kind {
        ScalarType::Char | ScalarType::UChar => 1,
        ScalarType::Short | ScalarType::UShort => 2,
        ScalarType::Int | ScalarType::UInt | ScalarType::Float => 4,
        ScalarType::Double => 8,
    }
}

/// `b` has as many bytes as the number takes, or more.
fn number(b: &[u8], kind: &ScalarType, big: bool) -> f64 {
    let (mut all, size) = ([0; 8], size(kind));
    all[..size].copy_from_slice(&b[..size]);
    if big {
        all[..size].reverse();
    }
    let [a, b, c, d, ..] = all;
    match kind {
        ScalarType::Char => (a as i8).into(),
        ScalarType::UChar => a.into(),
        ScalarType::Short => i16::from_le_bytes([a, b]).into(),
        ScalarType::UShort => u16::from_le_bytes([a, b]).into(),
        ScalarType::Int => i32::from_le_bytes([a, b, c, d]).into(),
        ScalarType::UInt => u32::from_le_bytes([a, b, c, d]).into(),
        ScalarType::Float => f32::from_le_bytes([a, b, c, d]).into(),
        ScalarType::Double => f64::from_le_bytes(all),
    }
}

/// The number of a vertex. One below 0 becomes one that is too large.
fn whole(v: f64) -> u32 {
    if v < 0.0 { v as i32 as u32 } else { v as u32 }
}

impl Body<'_> {
    fn truncated(&self) -> Failure {
        Failure::truncated("the PLY ends within its body")
    }

    /// Reads vertices that take the same number of bytes each, all numbers of one name at a time.
    fn table(
        &mut self,
        columns: &[Column],
        count: usize,
        out: Option<&mut Vertices>,
    ) -> Result<(), Failure> {
        let stride: usize = columns.iter().map(|c| size(&c.kind)).sum();
        let end = count
            .checked_mul(stride)
            .and_then(|n| n.checked_add(self.at));
        let end = end.filter(|end| *end <= self.bytes.len());
        let end = end.ok_or_else(|| self.truncated())?;
        let rows = &self.bytes[self.at..end];
        self.at = end;
        let Some(out) = out else { return Ok(()) };
        let big = self.encoding == Encoding::BinaryBigEndian;
        let mut at = 0;
        for c in columns {
            let (kind, to, from) = (&c.kind, c.to, at);
            at += size(kind);
            let Some((all, width, k)) = out.of(to) else {
                continue;
            };
            // Of a byte there are only so many.
            let table: Vec<f32> = match kind {
                ScalarType::UChar => (0..=255u8).map(|v| to.turned(kind, v.into())).collect(),
                _ => vec![],
            };
            let plain = matches!(to, Use::Position(_) | Use::Normal(_) | Use::Uv(0));
            let some = all.chunks_mut(STEP * width).zip(rows.chunks(STEP * stride));
            for (all, rows) in some {
                let (to_all, from_all) = ((all, width, k), (rows, stride, from));
                match kind {
                    ScalarType::UChar => column(to_all, from_all, |[b]| table[b as usize]),
                    ScalarType::Float if plain && !big => {
                        column(to_all, from_all, f32::from_le_bytes)
                    }
                    ScalarType::Double => column(to_all, from_all, |b: [u8; 8]| {
                        to.turned(kind, number(&b, kind, big) as f32)
                    }),
                    _ if size(kind) == 4 => column(to_all, from_all, |b: [u8; 4]| {
                        to.turned(kind, number(&b, kind, big) as f32)
                    }),
                    _ if size(kind) == 2 => column(to_all, from_all, |b: [u8; 2]| {
                        to.turned(kind, number(&b, kind, big) as f32)
                    }),
                    _ => column(to_all, from_all, |b: [u8; 1]| {
                        to.turned(kind, number(&b, kind, big) as f32)
                    }),
                }
            }
        }
        Ok(())
    }

    /// Reads elements one after the other: lines of text, and those with lists. `start` is the number
    /// of the first one. There are at most `STEP / 8` in a call.
    #[inline(never)]
    fn rows(
        &mut self,
        columns: &[Column],
        elements: std::ops::Range<usize>,
        vertices: &mut Vertices,
        faces: Option<&mut Faces>,
    ) -> Result<(), Failure> {
        let text = self.encoding == Encoding::Ascii;
        let mut none = Faces::default();
        let is_face = faces.is_some();
        let faces = faces.unwrap_or(&mut none);
        for i in elements {
            if text && self.at >= self.bytes.len() {
                return Err(self.truncated());
            }
            for c in columns {
                let Some(list) = &c.list else {
                    let v = self.next(&c.kind)?;
                    if let Some((all, width, k)) = vertices.of(c.to) {
                        all[i * width + k] = c.to.turned(&c.kind, v as f32);
                    }
                    continue;
                };
                let count = self.next(list)?;
                if count.is_nan() || count < 0.0 {
                    return Err(Failure::broken("a list in the PLY has less than nothing"));
                }
                self.list(c, count as usize, faces)?;
            }
            if text {
                let end = find(self.bytes, self.at, b'\n');
                self.at = end.map_or(self.bytes.len(), |end| end + 1);
            }
            if is_face {
                faces.end();
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn list(&mut self, c: &Column, count: usize, faces: &mut Faces) -> Result<(), Failure> {
        let int = matches!(c.kind, ScalarType::Int | ScalarType::UInt);
        if self.encoding == Encoding::BinaryLittleEndian && int {
            let bytes = self.bytes.get(self.at..).unwrap_or_default();
            let all = bytes.as_chunks::<4>().0.get(..count);
            let all = all.ok_or_else(|| self.truncated())?;
            self.at += count * 4;
            if let Use::Corners = c.to {
                match *all {
                    [x, y, z] => faces.corners.extend([x, y, z].map(u32::from_le_bytes)),
                    _ => faces
                        .corners
                        .extend(all.iter().map(|b| u32::from_le_bytes(*b))),
                }
            }
            return Ok(());
        }
        for _ in 0..count {
            let v = self.next(&c.kind)?;
            match c.to {
                Use::Corners => faces.corners.push(whole(v)),
                Use::Uvs => faces.uvs.push(v as f32),
                _ => {}
            }
        }
        Ok(())
    }

    #[inline(always)]
    fn next(&mut self, kind: &ScalarType) -> Result<f64, Failure> {
        if self.encoding != Encoding::Ascii {
            let end = self.at + size(kind);
            let bytes = self.bytes.get(self.at..end);
            let bytes = bytes.ok_or_else(|| self.truncated())?;
            self.at = end;
            let big = self.encoding == Encoding::BinaryBigEndian;
            return Ok(number(bytes, kind, big));
        }
        let byte = |at: usize| self.bytes.get(at).copied().unwrap_or(b'\n');
        while byte(self.at) <= b' ' && byte(self.at) != b'\n' {
            self.at += 1;
        }
        if !matches!(kind, ScalarType::Float | ScalarType::Double) {
            let minus = byte(self.at) == b'-';
            let (v, n) = digits(self.bytes, self.at + usize::from(minus));
            let end = self.at + usize::from(minus) + n;
            if (1..16).contains(&n) && byte(end) <= b' ' {
                self.at = end;
                return Ok(if minus { -(v as f64) } else { v as f64 });
            }
        }
        let (v, end) = float(self.bytes, self.at);
        self.at = end;
        v.map(f64::from)
            .ok_or_else(|| Failure::broken("a line of the PLY lacks a number"))
    }
}

/// One number of each row goes to one of every vertex. Both come as the numbers, how many there are
/// for each, and which one it is.
#[inline(never)]
fn column<const N: usize>(
    (to, width, k): (&mut [f32], usize, usize),
    (from, stride, at): (&[u8], usize, usize),
    turn: impl Fn([u8; N]) -> f32,
) {
    for (to, from) in to.chunks_exact_mut(width).zip(from.chunks_exact(stride)) {
        if let (Some(to), Some(from)) = (to.get_mut(k), from[at..].first_chunk()) {
            *to = turn(*from);
        }
    }
}

fn failure(e: ply_rs_bw::parser::ParseError) -> Failure {
    let code = match e.kind() {
        std::io::ErrorKind::UnexpectedEof => Code::Truncated,
        _ => Code::Broken,
    };
    Failure::new(code, e.to_string())
}

fn has(element: &ElementDef, names: &[&str]) -> bool {
    names.iter().any(|n| element.properties.contains_key(*n))
}

/// Where the body starts
fn split(bytes: &[u8]) -> usize {
    let end = b"end_header";
    let header = bytes.windows(end.len()).position(|w| w == end);
    let end = header.and_then(|h| find(bytes, h, b'\n'));
    end.map_or(bytes.len(), |end| end + 1)
}

/// In memory, a vertex or a face takes less than this.
const ITEM: usize = 192;

pub fn convert(name: &str, bytes: &[u8]) -> Result<Converted, Failure> {
    let start = split(bytes);
    // What a line of the header says takes far more memory than the line.
    #[cfg(not(target_arch = "wasm32"))]
    room(start, 30)?;
    // The crate takes only ASCII.
    let ascii = |b: &u8| if b.is_ascii() { *b } else { b'?' };
    let header: Vec<u8> = bytes[..start].iter().map(ascii).collect();
    let header = Parser::<Nothing>::new()
        .read_header(&mut Reader::new(&header[..]))
        .map_err(failure)?;
    let mut body = Body {
        bytes,
        at: start,
        encoding: header.encoding,
    };
    let mut out = Converted {
        format: "PLY".into(),
        ..Converted::default()
    };
    let (mut vertices, mut faces) = (Vertices::default(), Faces::default());
    let mut all = 0usize;
    for (kind, element) in &header.elements {
        if element.properties.is_empty() {
            continue;
        }
        let count = element.count;
        // Every one takes at least a byte. This also keeps a wrong number from taking all memory.
        if count > bytes.len() {
            return Err(Failure::truncated(format!(
                "the PLY has less than {count} {kind}"
            )));
        }
        // In memory an element takes far more than that byte.
        if count > 30_000_000 {
            return Err(Failure::too_large(format!("the PLY has {count} {kind}")));
        }
        all = all.saturating_add(count);
        room(all, ITEM)?;
        let columns: Vec<Column> = (element.properties.iter())
            .map(|(name, p)| match p.data_type.clone() {
                PropertyType::Scalar(kind) => Column {
                    list: None,
                    kind,
                    to: Use::new(name, false),
                },
                PropertyType::List(list, kind) => Column {
                    list: Some(list),
                    kind,
                    to: Use::new(name, true),
                },
            })
            .collect();
        let colors = has(element, &["red", "diffuse_red", "r"]);
        let mut none = Vertices::default();
        let (mut strips, mut to) = (Faces::default(), None);
        let own = match kind.as_str() {
            "vertex" => {
                let splats = has(element, &["f_dc_0"]);
                if splats {
                    out.skipped.push("splats");
                }
                let size = |on: bool| if on { count } else { 0 };
                let normals = has(element, &["nx"]) && !splats;
                let uvs = has(element, &["s", "u", "texture_u"]);
                vertices = Vertices {
                    positions: vec![[0.0; 3]; count],
                    normals: vec![[0.0; 3]; size(normals)],
                    colors: vec![[0.0, 0.0, 0.0, 1.0]; size(splats || colors)],
                    uvs: vec![[0.0, 1.0]; size(uvs)],
                };
                &mut vertices
            }
            "face" | "tristrips" => {
                if colors {
                    out.skipped.push("face-colors");
                }
                to = Some(if kind == "face" {
                    &mut faces
                } else {
                    &mut strips
                });
                &mut none
            }
            _ => {
                if kind == "edge" && count > 0 {
                    out.skipped.push("lines");
                }
                &mut none
            }
        };
        let fixed = columns.iter().all(|c| c.list.is_none());
        if fixed && to.is_none() && header.encoding != Encoding::Ascii {
            body.table(&columns, count, Some(own))?;
            continue;
        }
        for start in (0..count).step_by(STEP / 8) {
            let some = start..(start + STEP / 8).min(count);
            body.rows(&columns, some, own, to.as_deref_mut())?;
        }
        if kind == "tristrips" {
            // Every number makes a face.
            room(strips.corners.len(), ITEM + 16)?;
            for (strip, _) in strips.iter() {
                add_strips(strip, &mut faces);
            }
        }
    }
    let points = faces.iter().all(|(corners, _)| corners.len() < 3);
    let finite = |p: &[f32; 3]| p.iter().all(|v| v.is_finite());
    if points && !vertices.positions.iter().all(finite) {
        let places = &vertices.positions;
        vertices = vertices.picked((0..places.len()).filter(|i| finite(&places[*i])));
    }
    if vertices.positions.is_empty() {
        return Err(Failure::empty("the PLY has no vertices"));
    }

    let count = vertices.positions.len() as u32;
    let there = |some: &[u32]| some.iter().fold(0, |most, i| most.max(*i)) < count;
    if !faces.corners.chunks(STEP).all(there) {
        return Err(Failure::broken(
            "a face of the PLY has a vertex that does not exist",
        ));
    }
    room(faces.corners.len(), 40)?;
    let mut indices = vec![];
    if !faces.uvs.is_empty() && !points {
        room(faces.corners.len(), ITEM)?;
        // A vertex can have another place on the image in every face, so none is shared.
        let mut own = vertices.picked(faces.corners.iter().map(|i| *i as usize));
        own.uvs.resize(own.positions.len(), [0.0, 1.0]);
        let mut start = 0;
        for (corners, uvs) in faces.iter() {
            let end = start + corners.len();
            for (to, uv) in own.uvs[start..end].iter_mut().zip(uvs.as_chunks().0) {
                let [u, v]: [f32; 2] = *uv;
                *to = [u, 1.0 - v];
            }
            start = end;
        }
        vertices = own;
        faces.corners = (0..faces.corners.len() as u32).collect();
    }
    if faces.mixed {
        indices.reserve(faces.corners.len());
        for (corners, _) in faces.iter() {
            triangulate(&vertices.positions, corners, &mut indices);
        }
    } else {
        indices = std::mem::take(&mut faces.corners);
    }

    let mut glb = Glb::default();
    let images: Vec<&str> = header
        .comments
        .iter()
        .filter_map(|c| c.trim().strip_prefix("TextureFile "))
        .collect();
    let material = match images[..] {
        [image] if !vertices.uvs.is_empty() && !points => {
            let image = glb.image_file(&beside(name, image));
            glb.material(&Material {
                color: [1.0; 4],
                map: Some(Texture::new(image)),
                ..Material::default()
            })
        }
        _ => {
            if !images.is_empty() {
                out.skipped.push("images");
            }
            // The colors of the vertices are the whole color, not a tint on gray.
            if vertices.colors.is_empty() {
                glb.plain()
            } else {
                glb.material(&Material {
                    color: [1.0; 4],
                    ..Material::default()
                })
            }
        }
    };
    let primitive = Primitive {
        shape: if points {
            Shape::Points
        } else {
            Shape::Triangles
        },
        positions: vertices.positions.as_flattened(),
        normals: vertices.normals.as_flattened(),
        uvs: &[vertices.uvs.into_flattened()],
        colors: vertices.colors.as_flattened(),
        indices: &indices,
        material: Some(material),
        ..Primitive::default()
    };
    let mesh = glb.mesh(name, &[primitive], &[]);
    glb.node(Node {
        name: name.into(),
        mesh: Some(mesh),
        ..Node::default()
    });
    out.glb = glb.finish();
    Ok(out)
}

/// The triangles of strips, which are divided by -1. Every other one is turned over.
fn add_strips(all: &[u32], to: &mut Faces) {
    for strip in all.split(|i| *i == u32::MAX) {
        for (i, t) in strip.windows(3).enumerate() {
            let first = [[t[0], t[1]], [t[1], t[0]]][i % 2];
            to.corners.extend(first);
            to.corners.push(t[2]);
            to.end();
        }
    }
}

/// Whether the file can be told to be one by its bytes
pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ply\n") || bytes.starts_with(b"ply\r")
}
