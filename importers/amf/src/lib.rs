//! Turns AMF, a format for 3D printing, into GLB.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.amf");
//! // `path` is an AMF file.
//! let done = miru3d_import_amf::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

use miru3d_glb_writer::{Corner, Corners, Glb, Material, Node, check, importer, to_linear};
use roxmltree::Node as Element;
use std::collections::{BTreeMap, HashMap, HashSet};

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// How many objects are placed at most, and how deep constellations lie in each other
const PLACES: usize = 100_000;
const DEPTH: usize = 50;

type Color = [f32; 4];
/// Of what has none: as gray as a model without any
const GRAY: Color = [0.8, 0.8, 0.8, 1.0];

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let text = miru3d_packed_text::text(bytes, &["amf", "xml"])?;
    let doc = miru3d_packed_text::xml(&text)?;
    let root = doc.root_element();
    if !root.has_tag_name("amf") {
        return Err(Failure::format("the XML is not an AMF"));
    }
    let unit = root.attribute("unit").unwrap_or("millimeter");
    let size = match &unit.to_ascii_lowercase()[..] {
        "inch" => 0.0254,
        "meter" => 1.0,
        "feet" | "foot" => 0.3048,
        "micron" | "micrometer" => 1e-6,
        _ => 0.001,
    };

    let mut file = Amf {
        glb: Glb::default(),
        materials: HashMap::new(),
        paints: [None; 3],
        meshes: BTreeMap::new(),
        groups: HashMap::new(),
        placed: 0,
        skipped: vec![],
    };
    for e in all(root, "material") {
        if let (Some(id), Some(color)) = (e.attribute("id"), file.color(e)) {
            file.materials.insert(id, color);
        }
        if child(e, "composite").is_some() {
            file.skipped.push("materials");
        }
    }
    let mut order = vec![];
    for e in all(root, "object") {
        let id = e.attribute("id").unwrap_or_default();
        if let Some(mesh) = file.object(e)? {
            file.meshes.insert(id, (mesh, name(e, id)));
            order.push(id);
        }
    }
    let mut within = HashSet::new();
    let mut groups = vec![];
    for e in all(root, "constellation") {
        let id = e.attribute("id").unwrap_or_default();
        groups.push(id);
        file.groups.insert(id, e);
        within.extend(all(e, "instance").filter_map(|i| i.attribute("objectid")));
    }
    // Objects are where a constellation puts them, and those that none has are where they are.
    groups.retain(|id| !within.contains(id));
    if !groups.is_empty() {
        order.retain(|id| !within.contains(id));
    }
    let tops = groups.into_iter().chain(order);
    let mut children = vec![];
    for id in tops {
        children.extend(file.place(id, 0)?);
    }
    if children.is_empty() {
        return Err(Failure::empty("the AMF has nothing to show"));
    }
    let half = std::f32::consts::FRAC_1_SQRT_2;
    file.glb.node(Node {
        name: "AMF".into(),
        // Z is up in the file.
        rotation: [-half, 0.0, 0.0, half],
        scale: [size; 3],
        children,
        ..Node::default()
    });
    file.skipped.sort_unstable();
    file.skipped.dedup();
    Ok(Converted {
        glb: file.glb.finish(),
        format: "AMF".into(),
        unit: true,
        skipped: file.skipped,
    })
}

struct Amf<'a> {
    glb: Glb,
    materials: HashMap<&'a str, Color>,
    /// Without colors, with them, and with some that are clear
    paints: [Option<usize>; 3],
    /// By the number of the object, with the name of it
    meshes: BTreeMap<&'a str, (usize, String)>,
    /// The constellations
    groups: HashMap<&'a str, Element<'a, 'a>>,
    placed: usize,
    skipped: Vec<&'static str>,
}

impl<'a> Amf<'a> {
    /// The color that `e` itself has
    fn color(&mut self, e: Element) -> Option<Color> {
        let color = child(e, "color")?;
        let mut out = [0.0, 0.0, 0.0, 1.0];
        for (v, name) in out.iter_mut().zip(["r", "g", "b", "a"]) {
            let Some(part) = child(color, name) else {
                continue;
            };
            let Some(part) = value(part) else {
                // A formula, which gives every place another color
                self.skipped.push("materials");
                return None;
            };
            *v = part.clamp(0.0, 1.0);
        }
        let [r, g, b, a] = out;
        Some([to_linear(r), to_linear(g), to_linear(b), a])
    }

    fn object(&mut self, object: Element<'a, 'a>) -> Result<Option<usize>, Failure> {
        let own = self.color(object);
        // Opaque and clear
        let mut parts = [Corners::default(), Corners::default()];
        let mut colored = false;
        for mesh in all(object, "mesh") {
            let mut vertices = vec![];
            for list in all(mesh, "vertices") {
                for v in all(list, "vertex") {
                    let place = child(v, "coordinates").and_then(|c| three(c, ["x", "y", "z"]));
                    let place =
                        place.ok_or_else(|| Failure::broken("a vertex of the AMF has no place"))?;
                    let normal = child(v, "normal").and_then(|n| three(n, ["nx", "ny", "nz"]));
                    vertices.push((place, normal.unwrap_or_default(), self.color(v)));
                }
                if child(list, "edge").is_some() {
                    self.skipped.push("curves");
                }
            }
            for volume in all(mesh, "volume") {
                let material = volume.attribute("materialid");
                let material = material.and_then(|id| self.materials.get(id).copied());
                let color = self.color(volume).or(own).or(material);
                for t in all(volume, "triangle") {
                    if child(t, "texmap").or_else(|| child(t, "map")).is_some() {
                        self.skipped.push("images");
                    }
                    let face = self.color(t);
                    let mut corners = [Corner::default(); 3];
                    for (corner, name) in corners.iter_mut().zip(["v1", "v2", "v3"]) {
                        let i = child(t, name).and_then(|v| v.text()?.trim().parse().ok());
                        let v = i.and_then(|i: usize| vertices.get(i));
                        let lost = || {
                            Failure::broken(
                                "a triangle of the AMF has a vertex that does not exist",
                            )
                        };
                        let (position, normal, own) = *v.ok_or_else(lost)?;
                        let color = face.or(own).or(color);
                        colored |= color.is_some();
                        *corner = Corner {
                            position,
                            normal,
                            color: color.unwrap_or(GRAY),
                            ..Corner::default()
                        };
                    }
                    let clear = corners.iter().any(|c| c.color[3] < 1.0);
                    for c in &corners {
                        parts[usize::from(clear)].add(c);
                    }
                }
            }
        }
        let mut primitives = vec![];
        for (part, clear) in parts.iter().zip([false, true]) {
            if part.is_empty() {
                continue;
            }
            let kind = usize::from(colored) + usize::from(clear);
            let paint = *self.paints[kind].get_or_insert_with(|| {
                self.glb.material(&Material {
                    color: [1.0; 4],
                    blend: clear,
                    ..Material::default()
                })
            });
            primitives.push(part.primitive(paint));
        }
        let name = name(object, object.attribute("id").unwrap_or_default());
        Ok((!primitives.is_empty()).then(|| self.glb.mesh(&name, &primitives, &[])))
    }

    /// The node of an object or a constellation, if there is something in it
    fn place(&mut self, id: &str, depth: usize) -> Result<Option<usize>, Failure> {
        check()?;
        self.placed += 1;
        if depth > DEPTH || self.placed > PLACES {
            return Err(Failure::too_large(
                "the AMF puts too many objects into each other",
            ));
        }
        if let Some((mesh, name)) = self.meshes.get(id) {
            let node = Node {
                name: name.clone(),
                mesh: Some(*mesh),
                ..Node::default()
            };
            return Ok(Some(self.glb.node(node)));
        }
        let Some(&group) = self.groups.get(id) else {
            return Ok(None);
        };
        let mut children = vec![];
        for i in all(group, "instance") {
            let Some(child) = self.place(i.attribute("objectid").unwrap_or_default(), depth + 1)?
            else {
                continue;
            };
            let number = |name: &str| crate::child(i, name).and_then(value);
            let turn = ["rx", "ry", "rz"].map(|n| number(n).unwrap_or(0.0));
            let every = number("scale").unwrap_or(1.0);
            // PrusaSlicer adds the last two kinds.
            let axis = |scale: &str, mirror: &str| {
                let turned = number(mirror).is_some_and(|m| m != 0.0);
                every * number(scale).unwrap_or(1.0) * if turned { -1.0 } else { 1.0 }
            };
            children.push(self.glb.node(Node {
                name: String::new(),
                translation: ["deltax", "deltay", "deltaz"].map(|n| number(n).unwrap_or(0.0)),
                rotation: turned(turn),
                scale: [
                    axis("scalex", "mirrorx"),
                    axis("scaley", "mirrory"),
                    axis("scalez", "mirrorz"),
                ],
                children: vec![child],
                ..Node::default()
            }));
        }
        if children.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.glb.node(Node {
            name: name(group, id),
            children,
            ..Node::default()
        })))
    }
}

/// Turned around X, then Y, then Z, by degrees
fn turned(degrees: [f32; 3]) -> [f32; 4] {
    let [(a, d), (b, e), (c, f)] = degrees.map(|v| (v.to_radians() / 2.0).sin_cos());
    [
        a * e * f - d * b * c,
        d * b * f + a * e * c,
        d * e * c - a * b * f,
        d * e * f + a * b * c,
    ]
}

fn all<'a, 'b: 'a>(
    e: Element<'a, 'b>,
    name: &'static str,
) -> impl Iterator<Item = Element<'a, 'b>> {
    e.children().filter(move |c| c.has_tag_name(name))
}

fn child<'a, 'b>(e: Element<'a, 'b>, name: &str) -> Option<Element<'a, 'b>> {
    e.children().find(|c| c.has_tag_name(name))
}

fn value(e: Element) -> Option<f32> {
    let v: f32 = e.text()?.trim().parse().ok()?;
    v.is_finite().then_some(v)
}

fn three(e: Element, names: [&str; 3]) -> Option<[f32; 3]> {
    let mut out = [0.0; 3];
    for (v, name) in out.iter_mut().zip(names) {
        *v = child(e, name).and_then(value)?;
    }
    Some(out)
}

fn name(e: Element, id: &str) -> String {
    let own = all(e, "metadata").find(|m| m.attribute("type") == Some("name"));
    let own = own.and_then(|m| m.text()).map(str::trim);
    own.filter(|n| !n.is_empty()).unwrap_or(id).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_around_x_first() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let near = |a: [f32; 4], b: [f32; 4]| (0..4).all(|k| (a[k] - b[k]).abs() < 1e-6);
        assert!(near(turned([90.0, 0.0, 0.0]), [half, 0.0, 0.0, half]));
        assert!(near(turned([0.0, 90.0, 0.0]), [0.0, half, 0.0, half]));
        assert!(near(turned([0.0, 0.0, 90.0]), [0.0, 0.0, half, half]));
        // Y goes to Z, and stays there when it is turned around that.
        assert!(near(turned([90.0, 0.0, 90.0]), [0.5, 0.5, 0.5, 0.5]));
    }

    #[test]
    fn says_what_is_wrong() {
        let code = |t: &str| {
            let e = convert("a.amf", &Files::from([("a.amf".into(), t.into())]));
            e.err().unwrap().code
        };
        assert_eq!(code("<svg/>"), Code::Format);
        assert_eq!(code("<amf/>"), Code::Empty);
        let round = r#"<amf><constellation id="1"><instance objectid="2"/></constellation>
            <constellation id="2"><instance objectid="2"/></constellation></amf>"#;
        assert_eq!(code(round), Code::TooLarge);
        let face = r#"<amf><object id="1"><mesh><vertices/><volume><triangle><v1>0</v1>
            <v2>0</v2><v3>0</v3></triangle></volume></mesh></object></amf>"#;
        assert_eq!(code(face), Code::Broken);
    }
}
