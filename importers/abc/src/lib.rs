//! Turns Alembic into GLB: the shapes as they are at the start.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.abc");
//! // `path` is an Alembic file.
//! let done = miru3d_import_abc::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod ogawa;

use glam::{Mat4, Vec3};
use miru3d_glb_writer::{
    Corner, Corners, Glb, Material, Node, Primitive, Shape, check, importer, most, poly, room,
    smooth,
};
use ogawa::{Archive, Object, Property};
use std::collections::HashMap;

importer!(deps, convert);

/// Alembic does not know images.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// How many objects are placed at most, and how deep in each other. Those that are used again
/// count again.
const PLACES: usize = 500_000;
const DEPTH: usize = 250;
/// How many corners and points all shapes may have together
const MOST: usize = 30_000_000;

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let archive = Archive::open(bytes)?;
    let paths = archive.objects.iter().enumerate();
    let mut file = File {
        paths: paths.map(|(i, o)| (&o.path[..], i)).collect(),
        archive: &archive,
        glb: Glb::default(),
        meshes: HashMap::new(),
        paints: [None; 3],
        places: most(PLACES, 800),
        corners: most(MOST, 16),
        roots: vec![],
        skipped: vec![],
    };
    let top = file.inside(0, 0)?;
    file.roots.extend(top);
    if file.roots.is_empty() {
        return Err(Failure::empty("there is no shape in the Alembic"));
    }
    file.glb.node(Node {
        name: "Alembic".into(),
        children: file.roots,
        ..Node::default()
    });
    file.skipped.sort_unstable();
    file.skipped.dedup();
    Ok(Converted {
        glb: file.glb.finish(),
        format: "Alembic".into(),
        skipped: file.skipped,
        ..Converted::default()
    })
}

struct File<'a> {
    archive: &'a Archive<'a>,
    paths: HashMap<&'a str, usize>,
    glb: Glb,
    /// By the place of the shape in the file
    meshes: HashMap<u64, Option<usize>>,
    /// Without colors, with them, and with some that are clear
    paints: [Option<usize>; 3],
    places: usize,
    corners: usize,
    /// What does not follow the objects around it
    roots: Vec<usize>,
    skipped: Vec<&'static str>,
}

/// Something that the corners of faces have
struct Param {
    values: Vec<f64>,
    size: usize,
    indices: Option<Vec<u32>>,
    scope: Scope,
}

#[derive(Clone, Copy)]
enum Scope {
    All,
    Face,
    Vertex,
    Corner,
}

impl Param {
    fn at<const N: usize>(&self, face: usize, corner: usize, vertex: usize) -> Option<[f32; N]> {
        let i = match self.scope {
            Scope::All => 0,
            Scope::Face => face,
            Scope::Vertex => vertex,
            Scope::Corner => corner,
        };
        let i = match &self.indices {
            Some(all) => *all.get(i)? as usize,
            None => i,
        };
        let from = i.checked_mul(self.size)?;
        let own = self.values.get(from..from.checked_add(self.size)?)?;
        let mut out = [1.0; N];
        for (o, v) in out.iter_mut().zip(own) {
            *o = *v as f32;
        }
        Some(out)
    }
}

fn find<'a, 'b>(all: &'b [Property<'a>], name: &str) -> Option<&'b Property<'a>> {
    all.iter().find(|p| p.name == name)
}

impl<'a> File<'a> {
    fn inside(&mut self, id: usize, depth: usize) -> Result<Vec<usize>, Failure> {
        let mut out = vec![];
        for child in &self.archive.objects[id].children {
            out.extend(self.place(*child, depth + 1)?);
        }
        Ok(out)
    }

    /// The node of an object, if there is something to see in it
    fn place(&mut self, id: usize, depth: usize) -> Result<Option<usize>, Failure> {
        self.places = self.places.saturating_sub(1);
        if self.places == 0 || depth > DEPTH {
            return Err(Failure::too_large(
                "the Alembic puts too many objects into each other",
            ));
        }
        check()?;
        let archive = self.archive;
        let object = &archive.objects[id];
        let properties = archive.properties(object)?;
        if let Some(visible) = find(&properties, "visible") {
            self.watch(visible);
            if archive.numbers(visible)?.first() == Some(&0.0) {
                self.skipped.push("hidden");
                return Ok(None);
            }
        }
        // It is another object, seen here too.
        if let Some(source) = find(&properties, ".instanceSource") {
            let source = archive.text(source)?;
            return match self.paths.get(&source[..]) {
                Some(source) => self.place(*source, depth + 1),
                None => Ok(None),
            };
        }
        let kind = object.said("schema").trim_start_matches("AbcGeom_");
        let kind = kind.split('_').next().unwrap_or("");
        let mut node = Node {
            name: object.name.clone(),
            ..Node::default()
        };
        let mut inherits = true;
        match kind {
            "Xform" => {
                let own = self.of(&properties, ".xform")?;
                node.matrix = self.matrix(&own)?.map(|m| m.to_cols_array());
                if let Some(p) = find(&own, ".inherits") {
                    inherits = archive.numbers(p)?.first() != Some(&0.0);
                }
            }
            "PolyMesh" | "SubD" | "Curve" | "Points" => {
                let at = find(&properties, ".geom").map_or(0, |p| p.at);
                let known = self.meshes.get(&at).copied();
                node.mesh = match known {
                    Some(mesh) => mesh,
                    None => {
                        let own = self.of(&properties, ".geom")?;
                        let mesh = match kind {
                            "Curve" => self.curves(object, &own)?,
                            "Points" => self.points(object, &own)?,
                            _ => self.mesh(object, &own)?,
                        };
                        self.meshes.insert(at, mesh);
                        mesh
                    }
                };
                if kind == "SubD" {
                    self.skipped.push("subdivision");
                }
            }
            "Light" => self.skipped.push("lights"),
            "NuPatch" => self.skipped.push("curves"),
            // Cameras, and groups of faces, which only have a name
            _ => {}
        }
        node.children = self.inside(id, depth)?;
        if node.mesh.is_none() && node.children.is_empty() {
            return Ok(None);
        }
        let node = self.glb.node(node);
        if !inherits {
            self.roots.push(node);
            return Ok(None);
        }
        Ok(Some(node))
    }

    fn of(&self, all: &[Property<'a>], name: &str) -> Result<Vec<Property<'a>>, Failure> {
        find(all, name).map_or(Ok(vec![]), |p| self.archive.inside(p))
    }

    /// Only the start is shown.
    fn watch(&mut self, p: &Property) {
        if p.moves {
            self.skipped.push("animations");
        }
    }

    /// Steps, of which the last comes first
    fn matrix(&mut self, own: &[Property]) -> Result<Option<Mat4>, Failure> {
        let (Some(steps), Some(values)) = (find(own, ".ops"), find(own, ".vals")) else {
            return Ok(None);
        };
        self.watch(values);
        let steps = self.archive.numbers(steps)?;
        let values = self.archive.numbers(values)?;
        let mut values = values.into_iter();
        let mut out = Mat4::IDENTITY;
        for step in steps {
            let mut next = || {
                let v = values.next().map(|v| v as f32);
                v.ok_or_else(|| Failure::broken("a transform of the Alembic has too few numbers"))
            };
            // The lower half says what it is for in the program that wrote it.
            let step = step as u8 >> 4;
            out *= match step {
                0..=2 => {
                    let v = Vec3::new(next()?, next()?, next()?);
                    match step {
                        0 => Mat4::from_scale(v),
                        1 => Mat4::from_translation(v),
                        _ => {
                            let angle = next()?.to_radians();
                            v.try_normalize()
                                .map_or(Mat4::IDENTITY, |v| Mat4::from_axis_angle(v, angle))
                        }
                    }
                }
                3 => {
                    let mut m = [0.0; 16];
                    for v in &mut m {
                        *v = next()?;
                    }
                    Mat4::from_cols_array(&m)
                }
                4 => Mat4::from_rotation_x(next()?.to_radians()),
                5 => Mat4::from_rotation_y(next()?.to_radians()),
                6 => Mat4::from_rotation_z(next()?.to_radians()),
                _ => {
                    return Err(Failure::broken(
                        "the Alembic has a transform of an unknown kind",
                    ));
                }
            };
        }
        if !out.is_finite() {
            return Err(Failure::broken("a transform of the Alembic has no end"));
        }
        Ok(Some(out))
    }

    fn spend(&mut self, corners: usize) -> Result<(), Failure> {
        let left = self.corners.checked_sub(corners);
        self.corners = left
            .ok_or_else(|| Failure::too_large("the shapes of the Alembic have too many corners"))?;
        Ok(())
    }

    fn places(&mut self, own: &[Property]) -> Result<Vec<[f32; 3]>, Failure> {
        let Some(p) = find(own, "P") else {
            return Ok(vec![]);
        };
        self.watch(p);
        let all = self.archive.numbers(p)?;
        self.spend(all.len() / 3)?;
        let all = all.as_chunks::<3>().0.iter();
        Ok(all.map(|p| p.map(|v| v as f32)).collect())
    }

    fn param(&mut self, p: &Property, size: usize) -> Result<Option<Param>, Failure> {
        self.watch(p);
        let parts = self.archive.inside(p)?;
        let values = find(&parts, ".vals").unwrap_or(p);
        let indices = find(&parts, ".indices");
        let indices = indices.map(|i| self.archive.indices(i)).transpose()?;
        if values.extent != size {
            return Ok(None);
        }
        let mut numbers = self.archive.numbers_or_0(values)?;
        if Archive::is_bytes(values) {
            numbers.iter_mut().for_each(|v| *v /= 255.0);
        }
        let scope = match (p.said("geoScope"), values.said("geoScope")) {
            ("", scope) | (scope, _) => scope,
        };
        Ok((!numbers.is_empty()).then_some(Param {
            values: numbers,
            size,
            indices,
            scope: match scope {
                "con" => Scope::All,
                "uni" => Scope::Face,
                "fvr" => Scope::Corner,
                _ => Scope::Vertex,
            },
        }))
    }

    /// The first colors among the values that a program added to a shape
    fn colors(&mut self, own: &[Property<'a>]) -> Result<Option<Param>, Failure> {
        for p in self.of(own, ".arbGeomParams")? {
            let parts = self.archive.inside(&p)?;
            let values = find(&parts, ".vals").unwrap_or(&p);
            let kind =
                |kind| [p.said("interpretation"), values.said("interpretation")].contains(&kind);
            let size = if kind("rgba") {
                4
            } else if kind("rgb") {
                3
            } else {
                continue;
            };
            return self.param(&p, size);
        }
        Ok(None)
    }

    fn mesh(&mut self, object: &Object, own: &[Property<'a>]) -> Result<Option<usize>, Failure> {
        let positions = self.places(own)?;
        let (Some(counts), Some(indices)) = (find(own, ".faceCounts"), find(own, ".faceIndices"))
        else {
            return Ok(None);
        };
        self.watch(indices);
        let counts = self.archive.indices(counts)?;
        let indices = self.archive.indices(indices)?;
        self.spend(indices.len())?;
        room(indices.len(), 60)?;
        let mut one = |name: &str, size: usize| match find(own, name) {
            Some(p) => self.param(p, size),
            None => Ok(None),
        };
        let normals = one("N", 3)?;
        let uvs = one("uv", 2)?;
        let colors = self.colors(own)?;

        let lost = || Failure::broken("a face of the Alembic has a vertex that does not exist");
        // Of each triangle: its face, its corners, and their vertices
        let (mut parts, mut triangles) = (vec![], vec![]);
        let (mut places, mut cut) = (vec![], vec![]);
        let mut start = 0usize;
        for (face, count) in counts.iter().enumerate() {
            let end = start.checked_add(*count as usize);
            let own = end
                .and_then(|end| indices.get(start..end))
                .ok_or_else(lost)?;
            places.clear();
            for i in own {
                places.push(*positions.get(*i as usize).ok_or_else(lost)?);
            }
            cut.clear();
            let all: Vec<u32> = (0..*count).collect();
            poly::triangulate(&places, &all, &mut cut);
            for t in cut.as_chunks::<3>().0 {
                // Faces go around clockwise here.
                let t = [t[0], t[2], t[1]].map(|k| k as usize);
                parts.push((face, t.map(|k| start + k)));
                triangles.push(t.map(|k| own[k]));
            }
            start += *count as usize;
        }
        if triangles.is_empty() {
            return Ok(None);
        }
        room(triangles.len(), 250)?;
        // Without normals, it is smooth wherever faces share a vertex.
        let round = match normals {
            Some(_) => vec![],
            None => smooth(&positions, &triangles, |a, b, _| {
                triangles[a].iter().any(|i| triangles[b].contains(i))
            }),
        };
        let mut corners = Corners::default();
        let mut clear = false;
        for (i, (face, t)) in parts.iter().enumerate() {
            for (k, corner) in t.iter().enumerate() {
                let vertex = triangles[i][k] as usize;
                let uv = uvs.as_ref().and_then(|p| p.at(*face, *corner, vertex));
                let normal = match &normals {
                    Some(p) => p.at(*face, *corner, vertex).unwrap_or_default(),
                    None => round[i][k],
                };
                let color = colors.as_ref().and_then(|p| p.at(*face, *corner, vertex));
                let color: [f32; 4] = color.unwrap_or([1.0; 4]).map(|c| c.clamp(0.0, 1.0));
                clear |= color[3] < 1.0;
                corners.add(&Corner {
                    position: positions[vertex],
                    normal,
                    uv: uv.map_or([0.0; 2], |[u, v]| [u, 1.0 - v]),
                    color,
                });
            }
        }
        let paint = self.paint(colors.is_some(), clear);
        Ok(Some(self.glb.mesh(
            &object.name,
            &[corners.primitive(paint)],
            &[],
        )))
    }

    fn paint(&mut self, colored: bool, clear: bool) -> usize {
        let glb = &mut self.glb;
        *self.paints[usize::from(colored) + usize::from(colored && clear)].get_or_insert_with(
            || {
                if !colored {
                    return glb.plain();
                }
                glb.material(&Material {
                    color: [1.0; 4],
                    blend: clear,
                    ..Material::default()
                })
            },
        )
    }

    fn points(&mut self, object: &Object, own: &[Property]) -> Result<Option<usize>, Failure> {
        let positions = self.places(own)?.into_flattened();
        self.strokes(object, Shape::Points, &positions)
    }

    fn curves(&mut self, object: &Object, own: &[Property]) -> Result<Option<usize>, Failure> {
        let kind = find(own, "curveBasisAndType");
        let kind = kind.map(|p| self.archive.numbers(p)).transpose()?;
        let kind = kind.unwrap_or_default();
        if kind.first() != Some(&1.0) {
            // Not straight from point to point
            self.skipped.push("curves");
            return Ok(None);
        }
        let around = kind.get(1) == Some(&1.0);
        let positions = self.places(own)?;
        let counts = find(own, "nVertices").map(|p| self.archive.indices(p));
        let mut lines: Vec<f32> = vec![];
        let mut start = 0usize;
        for count in counts.transpose()?.unwrap_or_default() {
            let end = start.checked_add(count as usize);
            let own = end.and_then(|end| positions.get(start..end));
            let own = own.ok_or_else(|| {
                Failure::broken("a curve of the Alembic has points that do not exist")
            })?;
            for pair in own.windows(2) {
                lines.extend(pair.as_flattened());
            }
            if let (true, [first, .., last]) = (around, own) {
                lines.extend([*last, *first].as_flattened());
            }
            start += count as usize;
        }
        self.strokes(object, Shape::Lines, &lines)
    }

    fn strokes(
        &mut self,
        object: &Object,
        shape: Shape,
        positions: &[f32],
    ) -> Result<Option<usize>, Failure> {
        if positions.is_empty() {
            return Ok(None);
        }
        let primitive = Primitive {
            shape,
            positions,
            material: Some(self.paint(false, false)),
            ..Primitive::default()
        };
        Ok(Some(self.glb.mesh(&object.name, &[primitive], &[])))
    }
}
