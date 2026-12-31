//! The shape of one body: triangles, gathered by how they look

use std::collections::{BTreeMap, HashMap};

use cadmpeg_ir::math::{Point3, Vector3};
use cadmpeg_ir::tessellation::{ColorAddressing, Tessellation};
use cadmpeg_ir::topology::Color;
use cadmpeg_ir::transform::Transform;
use cadmpeg_tessellate::FaceMesh;
use lens3_glb_writer::{Glb, Material, Primitive, Shape, to_linear};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Look {
    /// RGBA in sRGB. Without it, the surface is gray.
    color: Option<[u8; 4]>,
    normals: bool,
    points: bool,
}

impl Look {
    pub fn of(color: Option<Color>) -> Look {
        Look {
            color: color.map(Color::to_rgba8),
            ..Look::default()
        }
    }
}

#[derive(Default)]
struct Part {
    positions: Vec<f32>,
    normals: Vec<f32>,
    indices: Vec<u32>,
}

/// Everything of one body, in the coordinates of the part that it belongs to
#[derive(Default)]
pub struct Body {
    parts: BTreeMap<Look, Part>,
    at: Option<Transform>,
    /// Whether `at` is a mirror, which turns the triangles over
    turned: bool,
}

/// The materials that were made already
pub type Materials = BTreeMap<Option<[u8; 4]>, usize>;

impl Body {
    pub fn new(at: Option<Transform>) -> Body {
        Body {
            turned: at.and_then(Transform::orientation).is_some_and(|o| o < 0.0),
            at,
            ..Body::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn face(&mut self, look: Look, mesh: &FaceMesh) {
        if mesh.triangles.is_empty() {
            return;
        }
        let normals = true;
        let part = self.parts.entry(Look { normals, ..look }).or_default();
        let first = (part.positions.len() / 3) as u32;
        for (point, normal) in mesh.positions.iter().zip(&mesh.normals) {
            part.positions.extend(place(self.at, *point));
            part.normals.extend(turn(self.at, *normal));
        }
        for t in &mesh.triangles {
            let t = t.map(|i| first + i as u32);
            part.indices.extend(wound(t, self.turned));
        }
    }

    /// A mesh that the file holds itself. `look` tells how a triangle looks.
    pub fn mesh(&mut self, mesh: &Tessellation, look: impl Fn(usize) -> Look) {
        let at = self.at;
        let points = mesh.vertices();
        let smooth = mesh.vertex_normals();
        let sharp = mesh.per_corner_normals();
        let own = mesh.colors();
        let normals = !smooth.is_empty() || !sharp.is_empty();
        let mut places: HashMap<(Look, u32), u32> = HashMap::new();
        for (t, corners) in mesh.triangles().into_iter().enumerate() {
            let mut look = Look { normals, ..look(t) };
            if let Some(own) = own {
                let i = match own.addressing {
                    ColorAddressing::Vertex => corners[0] as usize,
                    ColorAddressing::Corner => t * 3,
                    ColorAddressing::Triangle => t,
                };
                look.color = own.values.get(i).map(|c| c.to_rgba8());
            }
            let part = self.parts.entry(look).or_default();
            let mut triangle = [0; 3];
            for (k, &v) in corners.iter().enumerate() {
                let mut add = || {
                    part.positions.extend(place(at, points[v as usize].get()));
                    let normal = sharp.get(t * 3 + k).or(smooth.get(v as usize));
                    if let Some(n) = normal {
                        part.normals.extend(turn(at, n.get()));
                    }
                    (part.positions.len() / 3 - 1) as u32
                };
                triangle[k] = if sharp.is_empty() {
                    *places.entry((look, v)).or_insert_with(add)
                } else {
                    add()
                };
            }
            part.indices.extend(wound(triangle, self.turned));
        }
    }

    /// A flat side of the cage of a subdivision surface
    pub fn polygon(&mut self, look: Look, points: &[Point3]) {
        let part = self.parts.entry(look).or_default();
        let first = (part.positions.len() / 3) as u32;
        let corners: Vec<[f32; 3]> = points.iter().map(|p| place(self.at, *p)).collect();
        let all: Vec<u32> = (0..corners.len() as u32).collect();
        let mut triangles = vec![];
        lens3_glb_writer::poly::triangulate(&corners, &all, &mut triangles);
        part.positions.extend(corners.as_flattened());
        for t in triangles.as_chunks::<3>().0 {
            part.indices
                .extend(wound(t.map(|i| first + i), self.turned));
        }
    }

    pub fn points(&mut self, look: Look, points: impl Iterator<Item = Point3>) {
        let points = points.flat_map(|p| place(self.at, p)).collect::<Vec<_>>();
        if !points.is_empty() {
            let look = Look {
                points: true,
                ..look
            };
            self.parts.entry(look).or_default().positions.extend(points);
        }
    }

    /// Returns the number of the mesh.
    pub fn write(&self, glb: &mut Glb, name: &str, materials: &mut Materials) -> usize {
        let primitives: Vec<Primitive> = (self.parts.iter())
            .map(|(look, part)| Primitive {
                shape: match look.points {
                    true => Shape::Points,
                    false => Shape::Triangles,
                },
                positions: &part.positions,
                normals: &part.normals,
                indices: &part.indices,
                material: Some(material(glb, look.color, materials)),
                ..Primitive::default()
            })
            .collect();
        glb.mesh(name, &primitives, &[])
    }
}

fn wound([a, b, c]: [u32; 3], turned: bool) -> [u32; 3] {
    if turned { [a, c, b] } else { [a, b, c] }
}

fn material(glb: &mut Glb, color: Option<[u8; 4]>, made: &mut Materials) -> usize {
    *made.entry(color).or_insert_with(|| {
        let Some(rgba) = color else {
            return glb.plain();
        };
        let [r, g, b, a] = rgba.map(|c| f32::from(c) / 255.0);
        let shown = if rgba[3] == 255 { 3 } else { 4 };
        let hex: String = rgba[..shown].iter().map(|c| format!("{c:02x}")).collect();
        glb.material(&Material {
            name: format!("#{hex}"),
            color: [to_linear(r), to_linear(g), to_linear(b), a],
            roughness: 0.6,
            ..Material::default()
        })
    })
}

fn place(at: Option<Transform>, p: Point3) -> [f32; 3] {
    let placed = at.and_then(|t| t.apply_point(p)).map(|p| p.get());
    let p = placed.unwrap_or(p);
    [p.x as f32, p.y as f32, p.z as f32]
}

fn turn(at: Option<Transform>, n: Vector3) -> [f32; 3] {
    let turned = at.and_then(|t| t.apply_normal(n)).map(Vector3::from);
    let n = turned.unwrap_or(n);
    [n.x as f32, n.y as f32, n.z as f32]
}
