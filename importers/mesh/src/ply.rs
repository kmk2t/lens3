use miru3d_glb_writer::poly::triangulate;
use miru3d_glb_writer::{
    Code, Converted, Failure, Glb, Material, Node, Primitive, Shape, Texture, beside, room,
    to_linear,
};
use ply_rs_bw::parser::{Parser, Reader};
use ply_rs_bw::ply::{ElementDef, Property, PropertyAccess, PropertyAccessResult};

/// A vertex, a face, or something that is not used. One type for all, because the reader is built
/// again for every type, and it is most of the size of this importer.
#[derive(Default, Clone)]
struct Item {
    position: [f32; 3],
    normal: [f32; 3],
    /// sRGB
    color: [f32; 3],
    uv: [f32; 2],
    /// Of a face
    corners: Vec<i32>,
    /// Two numbers for every corner
    uvs: Vec<f32>,
}

impl PropertyAccess for Item {
    fn new() -> Item {
        Item::default()
    }
    fn set_property(&mut self, name: &str, value: Property) -> PropertyAccessResult {
        match (name, value) {
            ("vertex_indices" | "vertex_index", value) => self.corners = whole(value),
            ("texcoord", Property::ListFloat(v)) => self.uvs = v,
            (_, value) => return self.set_number(name, &value),
        }
        PropertyAccessResult::Set
    }
}

impl Item {
    fn set_number(&mut self, name: &str, value: &Property) -> PropertyAccessResult {
        let v = number(value);
        let part = match value {
            Property::Float(_) | Property::Double(_) => v,
            Property::UShort(_) => v / 65535.0,
            _ => v / 255.0,
        };
        // Captures of real places as splats keep the color as the first part of a wave.
        let wave = 0.5 + 0.282_094_8 * v;
        match name {
            "x" => self.position[0] = v,
            "y" => self.position[1] = v,
            "z" => self.position[2] = v,
            "nx" => self.normal[0] = v,
            "ny" => self.normal[1] = v,
            "nz" => self.normal[2] = v,
            "red" | "diffuse_red" | "r" => self.color[0] = part,
            "green" | "diffuse_green" | "g" => self.color[1] = part,
            "blue" | "diffuse_blue" | "b" => self.color[2] = part,
            "f_dc_0" => self.color[0] = wave,
            "f_dc_1" => self.color[1] = wave,
            "f_dc_2" => self.color[2] = wave,
            "s" | "u" | "texture_u" => self.uv[0] = v,
            "t" | "v" | "texture_v" => self.uv[1] = v,
            _ => return PropertyAccessResult::Ignored,
        }
        PropertyAccessResult::Set
    }
}

fn number(value: &Property) -> f32 {
    match *value {
        Property::Char(v) => v.into(),
        Property::UChar(v) => v.into(),
        Property::Short(v) => v.into(),
        Property::UShort(v) => v.into(),
        Property::Int(v) => v as f32,
        Property::UInt(v) => v as f32,
        Property::Float(v) => v,
        Property::Double(v) => v as f32,
        _ => 0.0,
    }
}

/// Numbers of vertices. Those that are too large become negative, and there is no such vertex.
fn whole(value: Property) -> Vec<i32> {
    match value {
        Property::ListInt(v) => v,
        Property::ListUInt(v) => v.into_iter().map(|v| v as i32).collect(),
        Property::ListUChar(v) => v.into_iter().map(i32::from).collect(),
        Property::ListChar(v) => v.into_iter().map(i32::from).collect(),
        Property::ListShort(v) => v.into_iter().map(i32::from).collect(),
        Property::ListUShort(v) => v.into_iter().map(i32::from).collect(),
        _ => vec![],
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

pub fn convert(name: &str, bytes: &[u8]) -> Result<Converted, Failure> {
    let bytes = tidy(bytes);
    // What a line of the header says takes far more memory than the line.
    #[cfg(not(target_arch = "wasm32"))]
    {
        let end = bytes.windows(10).position(|w| w == b"end_header");
        room(end.unwrap_or(bytes.len()), 30)?;
    }
    let mut reader = Reader::new(&bytes[..]);
    let header = Parser::<Item>::new()
        .read_header(&mut reader)
        .map_err(failure)?;
    let mut out = Converted {
        format: "PLY".into(),
        ..Converted::default()
    };
    let mut vertices: Vec<Item> = vec![];
    let mut faces: Vec<Item> = vec![];
    let mut all = 0usize;
    let [mut normals, mut colors, mut uvs] = [false; 3];
    for (kind, element) in &header.elements {
        if element.properties.is_empty() {
            continue;
        }
        // Every one takes at least a byte. This also keeps a wrong number from taking all memory.
        if element.count > bytes.len() {
            let count = element.count;
            return Err(Failure::truncated(format!(
                "the PLY has less than {count} {kind}"
            )));
        }
        // In memory an element takes far more than that byte.
        if element.count > 30_000_000 {
            return Err(Failure::too_large(format!(
                "the PLY has {} {kind}",
                element.count
            )));
        }
        all = all.saturating_add(element.count);
        room(all, 2 * size_of::<Item>())?;
        match kind.as_str() {
            "vertex" => {
                let splats = has(element, &["f_dc_0"]);
                normals = has(element, &["nx"]) && !splats;
                colors = splats || has(element, &["red", "diffuse_red", "r"]);
                uvs = has(element, &["s", "u", "texture_u"]);
                if splats {
                    out.skipped.push("splats");
                }
                vertices = Parser::new()
                    .read_payload_for_element(&mut reader, element, &header)
                    .map_err(failure)?;
            }
            "face" | "tristrips" => {
                if has(element, &["red", "diffuse_red", "r"]) {
                    out.skipped.push("face-colors");
                }
                let read: Vec<Item> = Parser::new()
                    .read_payload_for_element(&mut reader, element, &header)
                    .map_err(failure)?;
                if kind == "face" {
                    faces.extend(read);
                } else {
                    // Every number makes a face.
                    let all = read.iter().map(|f| f.corners.len()).sum();
                    room(all, 2 * size_of::<Item>() + 16)?;
                    faces.extend(read.iter().flat_map(|f| strips(&f.corners)));
                }
            }
            _ => {
                if kind == "edge" && element.count > 0 {
                    out.skipped.push("lines");
                }
                Parser::<Item>::new()
                    .read_payload_for_element(&mut reader, element, &header)
                    .map_err(failure)?;
            }
        }
    }
    let points = faces.iter().all(|f| f.corners.len() < 3);
    if points {
        vertices.retain(|v| v.position.iter().all(|p| p.is_finite()));
    }
    if vertices.is_empty() {
        return Err(Failure::empty("the PLY has no vertices"));
    }

    let corners = |f: &Item| -> Option<Vec<u32>> {
        let there = |i: &i32| usize::try_from(*i).is_ok_and(|i| i < vertices.len());
        let all = f.corners.iter().all(there);
        all.then(|| f.corners.iter().map(|i| *i as u32).collect())
    };
    let lost = || Failure::broken("a face of the PLY has a vertex that does not exist");
    let mut indices = vec![];
    let all: usize = faces.iter().map(|f| f.corners.len()).sum();
    room(all, 40)?;
    if faces.iter().any(|f| !f.uvs.is_empty()) {
        room(all, 2 * size_of::<Item>())?;
        // A vertex can have another place on the image in every face, so none is shared.
        uvs = true;
        let mut own = vec![];
        for f in &mut faces {
            let start = own.len() as u32;
            for (k, i) in corners(f).ok_or_else(lost)?.into_iter().enumerate() {
                let mut v = vertices[i as usize].clone();
                if let Some(uv) = f.uvs.get(k * 2..k * 2 + 2) {
                    v.uv = [uv[0], uv[1]];
                }
                own.push(v);
            }
            f.corners = (start as i32..own.len() as i32).collect();
        }
        vertices = own;
    }
    let positions: Vec<[f32; 3]> = vertices.iter().map(|v| v.position).collect();
    for f in &faces {
        let there = |i: &i32| usize::try_from(*i).is_ok_and(|i| i < positions.len());
        if !f.corners.iter().all(there) {
            return Err(lost());
        }
        let corners: Vec<u32> = f.corners.iter().map(|i| *i as u32).collect();
        triangulate(&positions, &corners, &mut indices);
    }

    let mut glb = Glb::default();
    let images: Vec<&str> = header
        .comments
        .iter()
        .filter_map(|c| c.trim().strip_prefix("TextureFile "))
        .collect();
    let material = match images[..] {
        [image] if uvs && !points => {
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
            if colors {
                glb.material(&Material {
                    color: [1.0; 4],
                    ..Material::default()
                })
            } else {
                glb.plain()
            }
        }
    };
    let list = |on: bool, f: fn(&Item) -> Vec<f32>| -> Vec<f32> {
        if !on {
            return vec![];
        }
        vertices.iter().flat_map(f).collect()
    };
    let normals = list(normals, |v| v.normal.to_vec());
    let colors = list(colors, |v| {
        let [r, g, b] = v.color.map(to_linear);
        vec![r, g, b, 1.0]
    });
    let uvs = list(uvs, |v| vec![v.uv[0], 1.0 - v.uv[1]]);
    let primitive = Primitive {
        shape: if points {
            Shape::Points
        } else {
            Shape::Triangles
        },
        positions: positions.as_flattened(),
        normals: &normals,
        uvs: &[uvs],
        colors: &colors,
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
fn strips(all: &[i32]) -> Vec<Item> {
    let mut out = vec![];
    for strip in all.split(|i| *i == -1) {
        for (i, t) in strip.windows(3).enumerate() {
            let corners = if i % 2 == 0 {
                vec![t[0], t[1], t[2]]
            } else {
                vec![t[1], t[0], t[2]]
            };
            out.push(Item {
                corners,
                ..Item::default()
            });
        }
    }
    out
}

/// The reader takes only ASCII in the header, and only digits in a body of text. A number that is
/// none becomes one that is too large, which `convert` leaves out.
fn tidy(bytes: &[u8]) -> Vec<u8> {
    let end = b"end_header";
    let body = bytes
        .windows(end.len())
        .position(|w| w == end)
        .map_or(bytes.len(), |i| i + end.len());
    let (header, body) = bytes.split_at(body);
    let ascii = |b: &u8| if b.is_ascii() { *b } else { b'?' };
    let mut out: Vec<u8> = header.iter().map(ascii).collect();
    out.reserve(body.len());
    let text = header
        .split(|b| *b == b'\n')
        .any(|l| l.starts_with(b"format ascii"));
    let mut at = 0;
    while let (true, Some(next)) = (text, body.get(at..at + 3)) {
        if next.eq_ignore_ascii_case(b"nan") || next.eq_ignore_ascii_case(b"inf") {
            out.extend(b"9e99");
            at += 3;
        } else {
            out.push(next[0]);
            at += 1;
        }
    }
    out.extend(&body[at..]);
    out
}

/// Whether the file can be told to be one by its bytes
pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ply\n") || bytes.starts_with(b"ply\r")
}
