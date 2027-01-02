use miru3d_glb_writer::poly::triangulate;
use miru3d_glb_writer::words::{digits, few_digits, find, float, tiny, word};
use miru3d_glb_writer::{
    Converted, Failure, Files, Glb, Material, Node, Primitive, STEP, Texture, beside, charge,
    to_linear,
};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The MTL files
pub fn deps(bytes: &[u8]) -> Vec<String> {
    let mut out = vec![];
    let mut from = 0;
    // The lines with numbers, which are nearly all, have no such letter.
    while let Some(at) = find(bytes, from, b'm') {
        from = at + 1;
        let Some(rest) = bytes[at..].strip_prefix(b"mtllib ") else {
            continue;
        };
        let before = bytes[..at]
            .iter()
            .rev()
            .find(|b| !matches!(b, b' ' | b'\t'));
        if matches!(before, None | Some(b'\n' | b'\r')) {
            let end = find(rest, 0, b'\n').unwrap_or(rest.len());
            out.push(String::from_utf8_lossy(&rest[..end]).trim().to_owned());
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn convert(name: &str, bytes: &[u8], files: &Files) -> Result<Converted, Failure> {
    let mut obj = Obj::new(bytes, files);
    #[cfg(not(target_arch = "wasm32"))]
    {
        obj.needed = needs(bytes);
        miru3d_glb_writer::room(obj.needed, 1)?;
    }
    while obj.at < bytes.len() {
        obj.lines()?;
    }
    obj.end_part();

    let mut out = Converted {
        format: "OBJ".into(),
        skipped: std::mem::take(&mut obj.skipped),
        ..Converted::default()
    };
    let mut glb = Glb::default();
    let mut images = HashMap::new();
    let materials: Vec<usize> = obj
        .materials
        .iter()
        .map(|m| material(&mut glb, m, &mut images, &mut out))
        .collect();

    let mut white = None;
    let mut meshes = 0;
    // An object with several materials comes as several parts with the same name.
    for object in obj.parts.chunk_by(|a, b| a.name == b.name) {
        let shapes: Result<Vec<Shape>, _> = object.iter().map(|p| obj.shape(p)).collect();
        let shapes = shapes?;
        let primitives = object.iter().zip(&shapes).map(|(p, s)| Primitive {
            positions: s.positions.as_flattened(),
            normals: s.normals.as_flattened(),
            uvs: &s.uvs,
            colors: s.colors.as_flattened(),
            indices: &s.indices,
            material: Some(match p.material {
                Some(i) => materials[i],
                None if s.colors.is_empty() => glb.plain(),
                // The colors of the vertices are the whole color, not a tint on gray.
                None => *white.get_or_insert_with(|| {
                    glb.material(&Material {
                        color: [1.0; 4],
                        ..Material::default()
                    })
                }),
            }),
            ..Primitive::default()
        });
        let primitives: Vec<Primitive> = primitives.collect();
        let label = match &*object[0].name {
            "" => name,
            own => own,
        };
        let mesh = glb.mesh(label, &primitives, &[]);
        glb.node(Node {
            name: label.into(),
            mesh: Some(mesh),
            ..Node::default()
        });
        meshes += 1;
    }
    if meshes == 0 {
        return Err(Failure::empty("the OBJ has no faces"));
    }
    out.glb = glb.finish();
    Ok(out)
}

/// About how many bytes the lines of an OBJ or an MTL take in memory
#[cfg(not(target_arch = "wasm32"))]
fn needs(bytes: &[u8]) -> usize {
    let line = |line: &[u8]| match line.trim_ascii_start() {
        [] | [b'#', ..] => 0,
        [b'v', ..] => 40,
        [b'o' | b'g' | b'u' | b'm', ..] => 1000,
        [b'n', ..] => 1500,
        // The corners of a face, also when they go on in this line
        rest => 100 * rest.iter().filter(|b| matches!(b, b' ' | b'\t')).count(),
    };
    let lines = bytes.split(|b| *b == b'\n').map(line);
    lines.fold(bytes.len().saturating_mul(3), usize::saturating_add)
}

/// There is none, or it is not said which.
const NONE: u32 = u32::MAX;

/// A corner of a face: where its place, its place on the image, and its normal are in their lists
type Corner = [u32; 3];

/// Faces that become one shape: they have one material, and all or none of them have UVs or normals.
struct Part {
    /// Of the object. Empty for one without a name
    name: Rc<str>,
    material: Option<usize>,
    /// In `Obj::vertices`
    vertices: Range<usize>,
    /// In `Obj::indices`
    indices: Range<usize>,
    /// How many corners each face has. Without any, all are triangles.
    sizes: Vec<u32>,
}

/// A part with the numbers of its own vertices
struct Shape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: [Vec<f32>; 1],
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

struct Obj<'a> {
    bytes: &'a [u8],
    at: usize,
    files: &'a Files,
    positions: Vec<[f32; 3]>,
    /// sRGB. As many as positions, or none
    colors: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    normals: Vec<[f32; 3]>,
    /// The corners that differ, part by part
    vertices: Vec<Corner>,
    /// For each of these another one of the same place, or `NONE`
    others: Vec<u32>,
    /// For each place the vertex that was made of it last, or `NONE`
    last: Vec<u32>,
    /// The vertices of places that have very many
    far: HashMap<Corner, u32>,
    /// Of the faces, in `vertices`
    indices: Vec<u32>,
    parts: Vec<Part>,
    now: Part,
    /// Whether the faces of it have UVs and normals, once there is one
    layout: Option<[bool; 2]>,
    face: Vec<Corner>,
    /// Of all the MTL files, in the order that they are named
    materials: Vec<Mtl>,
    names: HashMap<String, usize>,
    skipped: Vec<&'static str>,
    #[cfg(not(target_arch = "wasm32"))]
    needed: usize,
}

fn lost() -> Failure {
    Failure::broken("a face of the OBJ has a vertex that does not exist")
}

impl<'a> Obj<'a> {
    fn new(bytes: &'a [u8], files: &'a Files) -> Obj<'a> {
        Obj {
            bytes,
            at: 0,
            files,
            positions: vec![],
            colors: vec![],
            uvs: vec![],
            normals: vec![],
            vertices: vec![],
            others: vec![],
            last: vec![],
            far: HashMap::new(),
            indices: vec![],
            parts: vec![],
            now: Part {
                name: "".into(),
                material: None,
                vertices: 0..0,
                indices: 0..0,
                sizes: vec![],
            },
            layout: None,
            face: vec![],
            materials: vec![],
            names: HashMap::new(),
            skipped: vec![],
            #[cfg(not(target_arch = "wasm32"))]
            needed: 0,
        }
    }

    fn byte(&self, at: usize) -> u8 {
        self.bytes.get(at).copied().unwrap_or(b'\n')
    }

    /// Goes on to the next word, and tells whether there is one in this line. A line that ends with
    /// a backslash goes on in the next one.
    fn more(&mut self) -> bool {
        loop {
            match self.byte(self.at) {
                b'\n' => return false,
                b'\\' => {
                    let mut end = self.at + 1;
                    while matches!(self.byte(end), b' ' | b'\t' | b'\r') {
                        end += 1;
                    }
                    if self.bytes.get(end) != Some(&b'\n') {
                        return true;
                    }
                    self.at = end + 1;
                }
                b if b > b' ' => return true,
                _ => self.at += 1,
            }
        }
    }

    /// The rest of the line, without the spaces around it
    fn rest(&mut self) -> String {
        let mut out = vec![];
        while self.more() {
            let end = find(self.bytes, self.at, b'\n').unwrap_or(self.bytes.len());
            let line = self.bytes[self.at..end].trim_ascii_end();
            self.at = end;
            match line.strip_suffix(b"\\") {
                Some(line) if end < self.bytes.len() => {
                    out.extend(line);
                    out.push(b' ');
                    self.at = end + 1;
                }
                _ => {
                    out.extend(line);
                    break;
                }
            }
        }
        String::from_utf8_lossy(&out).trim().to_owned()
    }

    #[inline(never)]
    fn lines(&mut self) -> Result<(), Failure> {
        for _ in 0..STEP / 16 {
            if self.at >= self.bytes.len() {
                break;
            }
            self.line()?;
            self.at += 1;
        }
        Ok(())
    }

    /// Reads a line, up to where it ends.
    fn line(&mut self) -> Result<(), Failure> {
        if !self.more() {
            return Ok(());
        }
        let start = self.at;
        let next = [1, 2].map(|i| self.byte(start + i));
        match (self.byte(start), next) {
            (b'#', _) => {
                self.at = find(self.bytes, start, b'\n').unwrap_or(self.bytes.len());
                return Ok(());
            }
            (b'v', [0..=b' ', _]) => {
                self.at += 1;
                let usual = self.colors.is_empty().then(|| self.usual_numbers());
                match usual.flatten() {
                    Some(place) => self.positions.push(place),
                    None => self.position()?,
                }
            }
            (b'v', [b'n', 0..=b' ']) => {
                self.at += 2;
                let normal = match self.usual_numbers() {
                    Some(normal) => normal,
                    None => [self.number()?, self.number()?, self.number()?],
                };
                self.normals.push(normal);
            }
            (b'v', [b't', 0..=b' ']) => {
                self.at += 2;
                if let Some(uv) = self.usual_numbers() {
                    self.uvs.push(uv);
                    return Ok(());
                }
                let mut uv = [0.0; 2];
                for v in &mut uv {
                    if self.more() {
                        *v = self.number()?;
                    }
                }
                self.uvs.push(uv);
            }
            (b'f' | b'l', [0..=b' ', _]) => {
                if self.byte(start) == b'l' {
                    self.skipped.push("lines");
                }
                self.at += 1;
                match self.usual_face() {
                    Some((corners, end)) => {
                        self.add_face(&corners)?;
                        self.at = end;
                    }
                    None => self.face()?,
                }
            }
            _ => return self.word(),
        }
        if self.more() {
            self.rest();
        }
        Ok(())
    }

    /// So many short numbers with a space before each and nothing else in the line. Goes to its end.
    #[inline(always)]
    fn usual_numbers<const N: usize>(&mut self) -> Option<[f32; N]> {
        let (mut out, mut at) = ([0.0; N], self.at);
        for v in &mut out {
            if self.byte(at) != b' ' {
                return None;
            }
            (*v, at) = tiny(self.bytes, at + 1)?;
        }
        self.at = self.end(at)?;
        Some(out)
    }

    /// A triangle with a space before each corner and nothing else in the line, and where that ends
    #[inline(always)]
    fn usual_face(&self) -> Option<([Corner; 3], usize)> {
        let (mut out, mut at) = ([[NONE; 3]; 3], self.at);
        for corner in &mut out {
            let mut before = b' ';
            for i in corner {
                if self.byte(at) != before {
                    break;
                }
                let (v, n) = few_digits(self.bytes, at + 1);
                if n > 0 {
                    *i = v.wrapping_sub(1);
                } else if before == b' ' || self.byte(at + 1) != b'/' {
                    return None;
                }
                at += 1 + n;
                before = b'/';
            }
        }
        let end = self.end(at)?;
        out.iter().all(|c| c[0] != NONE).then_some((out, end))
    }

    /// Where the line ends, when that is here
    #[inline(always)]
    fn end(&self, at: usize) -> Option<usize> {
        match self.byte(at) {
            b'\n' => Some(at),
            b'\r' if self.byte(at + 1) == b'\n' => Some(at + 1),
            _ => None,
        }
    }

    fn number(&mut self) -> Result<f32, Failure> {
        let found = if self.more() {
            let (v, end) = float(self.bytes, self.at);
            let start = std::mem::replace(&mut self.at, end);
            // The backslash can touch the number.
            v.or_else(|| {
                let text = self.bytes[start..end].strip_suffix(b"\\")?;
                self.at -= 1;
                float(text, 0).0
            })
        } else {
            None
        };
        found.ok_or_else(|| {
            let line = self.bytes[..self.at].iter().filter(|b| **b == b'\n');
            let line = line.count() + 1;
            Failure::broken(format!("line {line} of the OBJ lacks a number"))
        })
    }

    fn position(&mut self) -> Result<(), Failure> {
        let place = [self.number()?, self.number()?, self.number()?];
        // Three more are a color, whatever comes after them. One more is a weight that is for curves.
        if self.more() {
            let mut color = [1.0; 3];
            let mut count = 0;
            while count < 3 && self.more() {
                let (Some(v), end) = float(self.bytes, self.at) else {
                    break;
                };
                (color[count], self.at) = (v, end);
                count += 1;
            }
            if count == 3 {
                self.colors.resize(self.positions.len(), [1.0; 3]);
                self.colors.push(color);
            }
        }
        self.positions.push(place);
        if !self.colors.is_empty() {
            self.colors.resize(self.positions.len(), [1.0; 3]);
        }
        Ok(())
    }

    /// One of the numbers of a corner, which counts from 1, or from the last one back
    fn index(&mut self, there: usize) -> Result<u32, Failure> {
        let (v, n) = digits(self.bytes, self.at);
        if n > 0 && n <= 9 {
            self.at += n;
            return Ok((v as u32).wrapping_sub(1));
        }
        let sign = self.byte(self.at);
        if n == 0 && !matches!(sign, b'-' | b'+') {
            return Ok(NONE);
        }
        let (v, n) = digits(self.bytes, self.at + 1);
        self.at += 1 + n;
        let i = match sign {
            b'-' => there.checked_sub(v as usize),
            _ => (v as usize).checked_sub(1),
        };
        i.filter(|_| (1..9).contains(&n))
            .map(|i| i as u32)
            .ok_or_else(lost)
    }

    fn face(&mut self) -> Result<(), Failure> {
        let mut face = std::mem::take(&mut self.face);
        face.clear();
        while self.more() {
            let mut corner = [self.index(self.positions.len())?, NONE, NONE];
            if self.byte(self.at) == b'/' {
                self.at += 1;
                corner[1] = self.index(self.uvs.len())?;
                if self.byte(self.at) == b'/' {
                    self.at += 1;
                    corner[2] = self.index(self.normals.len())?;
                }
            }
            if !matches!(self.byte(self.at), 0..=b' ' | b'\\') || corner[0] == NONE {
                return Err(lost());
            }
            face.push(corner);
        }
        // Points and lines are not shown.
        if face.len() >= 3 {
            self.add_face(&face)?;
        }
        self.face = face;
        Ok(())
    }

    #[inline(always)]
    fn add_face(&mut self, face: &[Corner]) -> Result<(), Failure> {
        let layout = Some([face[0][1] != NONE, face[0][2] != NONE]);
        if self.layout.is_some() && self.layout != layout {
            charge(4 * self.now.name.len() + 1000)?;
            self.end_part();
        }
        self.layout = layout;
        let size = face.len();
        if size > 3 && self.now.sizes.is_empty() {
            let before = self.indices.len() - self.now.indices.start;
            self.now.sizes.resize(before / 3, 3);
        }
        if size > 3 || !self.now.sizes.is_empty() {
            self.now.sizes.push(size as u32);
        }
        for corner in face {
            let i = self.vertex(*corner)?;
            self.indices.push(i);
        }
        Ok(())
    }

    /// The vertex of this part that has these three, which is new when there is none yet
    fn vertex(&mut self, corner: Corner) -> Result<u32, Failure> {
        let place = corner[0] as usize;
        if place >= self.last.len() {
            // It may come later in the file, if that is long enough: the shortest is "v 0 0 0".
            if place > self.bytes.len() / 7 {
                return Err(lost());
            }
            let len = self.positions.len().max(place + 1);
            self.last.resize(len, NONE);
        }
        // Those before the start are of other parts.
        let start = self.now.vertices.start as u32;
        let mut at = self.last[place];
        let mut left = 16;
        while at != NONE && at >= start {
            if self.vertices[at as usize] == corner {
                return Ok(at);
            }
            at = self.others[at as usize];
            left -= 1;
            if left == 0 {
                let known = self.far.get(&corner).filter(|i| **i >= start);
                if let Some(i) = known {
                    return Ok(*i);
                }
                let new = self.vertices.len() as u32;
                self.far.insert(corner, new);
                self.vertices.push(corner);
                self.others.push(NONE);
                return Ok(new);
            }
        }
        let new = self.vertices.len() as u32;
        self.vertices.push(corner);
        self.others.push(self.last[place]);
        self.last[place] = new;
        Ok(new)
    }

    /// What comes after this has another name, material or layout.
    fn end_part(&mut self) {
        let (vertices, indices) = (self.vertices.len(), self.indices.len());
        let next = Part {
            name: self.now.name.clone(),
            material: self.now.material,
            vertices: vertices..vertices,
            indices: indices..indices,
            sizes: vec![],
        };
        let mut part = std::mem::replace(&mut self.now, next);
        part.vertices.end = vertices;
        part.indices.end = indices;
        if !part.indices.is_empty() {
            self.parts.push(part);
        }
        self.layout = None;
    }

    /// A line that is not one of the usual numbers
    fn word(&mut self) -> Result<(), Failure> {
        let start = self.at;
        self.at = word(self.bytes, start);
        match &self.bytes[start..self.at] {
            b"o" | b"g" => {
                self.end_part();
                self.now.name = self.rest().into();
            }
            b"usemtl" => {
                charge(self.now.name.len())?;
                let name = self.rest();
                let name = if name.is_empty() { "unnamed" } else { &name };
                let material = self.names.get(name).copied();
                if material != self.now.material {
                    let layout = self.layout;
                    self.end_part();
                    (self.layout, self.now.material) = (layout, material);
                }
            }
            b"mtllib" => {
                let name = self.rest();
                self.mtl(&name)?;
            }
            other => {
                if other == b"p" {
                    self.skipped.push("lines");
                } else if other.starts_with(b"curv") || other == b"surf" {
                    self.skipped.push("curves");
                }
                self.rest();
            }
        }
        Ok(())
    }

    fn mtl(&mut self, name: &str) -> Result<(), Failure> {
        let bytes = self.files.get(name).map_or(&[][..], |b| b);
        // Every line that names an MTL reads it again.
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.needed = self.needed.saturating_add(needs(bytes));
            if miru3d_glb_writer::room(self.needed, 1).is_err() {
                return Err(Failure::too_large(
                    "the materials of the OBJ need too much memory",
                ));
            }
        }
        for m in mtl(name, &String::from_utf8_lossy(bytes)) {
            self.names.insert(m.name.clone(), self.materials.len());
            self.materials.push(m);
        }
        Ok(())
    }

    fn shape(&self, part: &Part) -> Result<Shape, Failure> {
        let vertices = &self.vertices[part.vertices.clone()];
        let mut shape = Shape {
            positions: pick(vertices, 0, &self.positions, |v| v)?,
            normals: pick(vertices, 2, &self.normals, |v| v)?,
            // The V axis of OBJ points up.
            uvs: [pick(vertices, 1, &self.uvs, |[u, v]| [u, 1.0 - v])?
                .as_flattened()
                .to_vec()],
            colors: if self.colors.is_empty() {
                vec![]
            } else {
                pick(vertices, 0, &self.colors, |c| {
                    let [r, g, b] = c.map(to_linear);
                    [r, g, b, 1.0]
                })?
            },
            indices: Vec::with_capacity(part.indices.len()),
        };
        let start = part.vertices.start as u32;
        for some in self.indices[part.indices.clone()].chunks(STEP) {
            shape.indices.extend(some.iter().map(|i| i - start));
        }
        if !part.sizes.is_empty() {
            let faces = std::mem::take(&mut shape.indices);
            let mut left = &faces[..];
            for some in part.sizes.chunks(STEP) {
                left = cut(&shape.positions, some, left, &mut shape.indices);
            }
        }
        Ok(shape)
    }
}

/// What the vertices have of `all`, or nothing when some have none
fn pick<const N: usize, const M: usize>(
    vertices: &[Corner],
    which: usize,
    all: &[[f32; N]],
    change: impl Fn([f32; N]) -> [f32; M],
) -> Result<Vec<[f32; M]>, Failure> {
    let mut out = Vec::new();
    // Without any in the file, the faces may say what they want. Places there always have to be.
    if all.is_empty() && which > 0 {
        return Ok(out);
    }
    out.reserve_exact(vertices.len());
    let mut whole = true;
    for some in vertices.chunks(STEP) {
        whole &= pick_some(some, which, all, &change, &mut out)?;
    }
    Ok(if whole { out } else { vec![] })
}

#[inline(never)]
fn pick_some<const N: usize, const M: usize>(
    vertices: &[Corner],
    which: usize,
    all: &[[f32; N]],
    change: &impl Fn([f32; N]) -> [f32; M],
    out: &mut Vec<[f32; M]>,
) -> Result<bool, Failure> {
    for v in vertices {
        match all.get(v[which] as usize) {
            Some(v) => out.push(change(*v)),
            None if v[which] == NONE => return Ok(false),
            None => return Err(lost()),
        }
    }
    Ok(true)
}

/// Makes triangles of faces with so many corners each, and gives the rest of `corners`.
#[inline(never)]
fn cut<'a>(
    positions: &[[f32; 3]],
    sizes: &[u32],
    mut corners: &'a [u32],
    out: &mut Vec<u32>,
) -> &'a [u32] {
    for size in sizes {
        let (face, rest) = corners.split_at(*size as usize);
        triangulate(positions, face, out);
        corners = rest;
    }
    corners
}

/// A material of an MTL
#[derive(Default)]
struct Mtl {
    name: String,
    diffuse: Option<[f32; 3]>,
    emissive: [f32; 3],
    alpha: Option<f32>,
    shininess: Option<f32>,
    roughness: Option<f32>,
    metalness: f32,
    map: Option<Image>,
    emissive_map: Option<Image>,
    normal_map: Option<Image>,
    alpha_map: Option<Image>,
    skipped: Vec<&'static str>,
}

struct Image {
    name: String,
    offset: [f32; 2],
    scale: [f32; 2],
    clamp: bool,
}

fn mtl(name: &str, text: &str) -> Vec<Mtl> {
    let mut out: Vec<Mtl> = vec![];
    for line in text.lines() {
        let line = line.trim();
        let (word, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
        let rest = rest.trim();
        if word == "newmtl" {
            out.push(Mtl {
                name: rest.into(),
                ..Mtl::default()
            });
        }
        let Some(m) = out.last_mut() else { continue };
        let one = || rest.split_ascii_whitespace().next()?.parse::<f32>().ok();
        let three = || {
            let mut words = rest.split_ascii_whitespace();
            let mut next = || words.next()?.parse::<f32>().ok();
            let r = next()?;
            // One number is for all three.
            let g = next().unwrap_or(r);
            Some([r, g, next().unwrap_or(g)])
        };
        match word.to_ascii_lowercase().as_str() {
            "kd" => m.diffuse = three(),
            "ke" => m.emissive = three().unwrap_or_default(),
            "d" => m.alpha = one(),
            "tr" => m.alpha = one().map(|t| 1.0 - t),
            "ns" => m.shininess = one(),
            "pr" => m.roughness = one(),
            "pm" => m.metalness = one().unwrap_or(0.0),
            "map_kd" => m.map = image(name, rest),
            "map_ke" => m.emissive_map = image(name, rest),
            "norm" => m.normal_map = image(name, rest),
            "map_d" => m.alpha_map = image(name, rest),
            "map_bump" | "bump" => m.skipped.push("bump-maps"),
            "map_pr" | "map_pm" | "map_ns" => m.skipped.push("roughness-maps"),
            _ => {}
        }
    }
    out
}

/// `-s 2 2 1 -clamp on wood dark.png`
fn image(from: &str, mut rest: &str) -> Option<Image> {
    let mut out = Image {
        name: String::new(),
        offset: [0.0; 2],
        scale: [1.0; 2],
        clamp: false,
    };
    let word = |text: &mut &str| -> String {
        let (word, after) = text.split_once([' ', '\t']).unwrap_or((*text, ""));
        let word = word.to_owned();
        *text = after.trim_start();
        word
    };
    while rest.starts_with('-') {
        let option = word(&mut rest);
        match option.as_str() {
            "-s" | "-o" | "-t" => {
                let to = match option.as_str() {
                    "-s" => &mut out.scale,
                    "-o" => &mut out.offset,
                    _ => &mut [0.0; 2],
                };
                // The third number is for textures with a depth.
                for to in to.iter_mut().chain([&mut 0.0]) {
                    let mut after = rest;
                    let Ok(v) = word(&mut after).parse() else {
                        break;
                    };
                    rest = after;
                    *to = v;
                }
            }
            "-mm" => {
                word(&mut rest);
                word(&mut rest);
            }
            "-clamp" => out.clamp = word(&mut rest) == "on",
            _ => {
                word(&mut rest);
            }
        }
    }
    out.name = beside(from, rest);
    (!rest.is_empty()).then_some(out)
}

fn material(
    glb: &mut Glb,
    m: &Mtl,
    images: &mut HashMap<String, usize>,
    out: &mut Converted,
) -> usize {
    let mut texture = |i: &Option<Image>| {
        let i = i.as_ref()?;
        let image = *images
            .entry(i.name.clone())
            .or_insert_with(|| glb.image_file(&i.name));
        let [across, up] = i.scale;
        Some(Texture {
            offset: [i.offset[0], 1.0 - up - i.offset[1]],
            scale: [across, up],
            clamp: [i.clamp; 2],
            ..Texture::new(image)
        })
    };
    let map = texture(&m.map);
    let normal_map = texture(&m.normal_map);
    let emissive_map = texture(&m.emissive_map);
    let name = |i: &Option<Image>| i.as_ref().map(|i| i.name.clone());
    let cutout = m.alpha_map.is_some() && name(&m.alpha_map) == name(&m.map);
    out.skipped.extend(&m.skipped);
    if m.alpha_map.is_some() && !cutout {
        out.skipped.push("opacity-maps");
    }
    let [r, g, b] = if map.is_some() {
        [1.0; 3]
    } else {
        m.diffuse.unwrap_or([0.8; 3])
    };
    // Blender writes roughness as Ns = (1 - roughness)^2 * 1000.
    let shiny = |ns: f32| 1.0 - (ns.clamp(0.0, 1000.0) / 1000.0).sqrt();
    glb.material(&Material {
        name: m.name.clone(),
        color: [r, g, b, m.alpha.unwrap_or(1.0).clamp(0.0, 1.0)],
        metalness: m.metalness.clamp(0.0, 1.0),
        roughness: (m.roughness.or(m.shininess.map(shiny)))
            .unwrap_or(0.8)
            .clamp(0.0, 1.0),
        emissive: if emissive_map.is_some() {
            [1.0; 3]
        } else {
            m.emissive.map(|c| c.clamp(0.0, 1.0))
        },
        map,
        normal_map,
        emissive_map,
        cutout: cutout.then_some(0.5),
        ..Material::default()
    })
}
