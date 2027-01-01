//! Turns VOX, the voxels of MagicaVoxel, into GLB.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/house.vox");
//! // `path` is a VOX file.
//! let done = miru3d_import_vox::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod mesh;
mod scene;

use miru3d_glb_writer::{Glb, Material, Node, Primitive, charge, check, importer, most, to_linear};
use scene::{Dict, Vox};

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// How many models are placed at most, and how deep they lie in each other
const PLACES: usize = 100_000;
const DEPTH: usize = 100;
/// Groups can share their children, so a small file can stand for very many.
const VISITS: usize = 1_000_000;
/// How many voxels all models together have room for
const ROOM: u64 = 2_000_000_000;

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let vox = scene::read(bytes)?;
    let mut skipped = vec![];
    if vox.old_materials {
        skipped.push("materials");
    }
    let room = |size: [usize; 3]| size.iter().fold(1u64, |n, s| n.saturating_mul(*s as u64));
    let all = vox.models.iter().map(|m| room(m.size));
    if all.clone().any(|n| n > most(usize::MAX, 1) as u64)
        || all.fold(0, u64::saturating_add) > ROOM
    {
        return Err(Failure::too_large("the VOX has too much room for voxels"));
    }

    let mut glb = Glb::default();
    let paints = paints(&vox, &mut skipped);
    let mut materials = vec![None; paints.all.len()];
    let mut meshes = vec![];
    for (i, model) in vox.models.iter().enumerate() {
        let surfaces = mesh::surfaces(model, &vox.palette, &paints.of, &paints.clear)?;
        let mut primitives = vec![];
        for (k, s) in surfaces.iter().enumerate() {
            if s.indices.is_empty() {
                continue;
            }
            let material = *materials[k].get_or_insert_with(|| glb.material(&paints.all[k]));
            primitives.push(Primitive {
                positions: &s.positions,
                colors: &s.colors,
                indices: &s.indices,
                material: Some(material),
                ..Primitive::default()
            });
        }
        let name = format!("Model {}", i + 1);
        meshes.push((!primitives.is_empty()).then(|| glb.mesh(&name, &primitives, &[])));
        check()?;
    }

    let mut scene = Scene {
        vox: &vox,
        meshes: &meshes,
        visits: 0,
        nodes: vec![],
        skipped,
    };
    if vox.nodes.is_empty() {
        // Files from before there were scenes. All models but the first are later steps.
        if meshes.len() > 1 {
            scene.skipped.push("animations");
        }
        if let (Some(Some(mesh)), Some(model)) = (meshes.first(), vox.models.first()) {
            let [x, y, _] = middle(model.size);
            scene.nodes.push(Node {
                name: "Model 1".into(),
                translation: [x, y, 0.0],
                mesh: Some(*mesh),
                ..Node::default()
            });
        }
    } else {
        scene.place(0, "", IDENTITY, 0)?;
    }
    if scene.nodes.is_empty() {
        return Err(Failure::empty("the VOX has no voxels to show"));
    }
    let children = scene.nodes.into_iter().map(|n| glb.node(n)).collect();
    let half = std::f32::consts::FRAC_1_SQRT_2;
    glb.node(Node {
        name: "VOX".into(),
        // Z is up in the file.
        rotation: [-half, 0.0, 0.0, half],
        children,
        ..Node::default()
    });
    let mut skipped = scene.skipped;
    skipped.sort_unstable();
    skipped.dedup();
    Ok(Converted {
        glb: glb.finish(),
        format: format!("VOX {}", vox.version),
        unit: false,
        skipped,
    })
}

/// Three columns that turn, and where it is
type Place = [[f32; 3]; 4];
const IDENTITY: Place = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, 0.0],
];

fn turned(m: &Place, [x, y, z]: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| m[0][k] * x + m[1][k] * y + m[2][k] * z)
}

fn placed(m: &Place, v: [f32; 3]) -> [f32; 3] {
    let v = turned(m, v);
    [0, 1, 2].map(|k| v[k] + m[3][k])
}

/// From the point a model turns around to its first corner
fn middle(size: [usize; 3]) -> [f32; 3] {
    size.map(|s| -((s / 2) as f32))
}

struct Scene<'a> {
    vox: &'a Vox,
    meshes: &'a [Option<usize>],
    visits: usize,
    nodes: Vec<Node>,
    skipped: Vec<&'static str>,
}

impl Scene<'_> {
    fn place(&mut self, id: u32, name: &str, at: Place, depth: usize) -> Result<(), Failure> {
        if depth > DEPTH {
            return Err(Failure::broken(
                "the parts of the VOX are inside of each other",
            ));
        }
        self.visits += 1;
        if self.nodes.len() > PLACES || self.visits > VISITS {
            return Err(Failure::too_large("the VOX has too many parts"));
        }
        match self.vox.nodes.get(&id) {
            None => {}
            Some(scene::Node::Place {
                about,
                child,
                layer,
                frames,
            }) => {
                let layer = self.vox.layers.get(layer);
                if [Some(about), layer].into_iter().flatten().any(is_hidden) {
                    self.skipped.push("hidden");
                    return Ok(());
                }
                if frames.len() > 1 {
                    self.skipped.push("animations");
                }
                let own = frames.first().map_or(Ok(IDENTITY), from_dict)?;
                let at = [
                    turned(&at, own[0]),
                    turned(&at, own[1]),
                    turned(&at, own[2]),
                    placed(&at, own[3]),
                ];
                let name = about.get("_name").map_or(name, |n| n);
                self.place(*child, name, at, depth + 1)?;
            }
            Some(scene::Node::Group(children)) => {
                for c in children {
                    self.place(*c, name, at, depth + 1)?;
                }
            }
            Some(scene::Node::Shape(models)) => {
                if models.len() > 1 {
                    self.skipped.push("animations");
                }
                let Some(first) = models.first().map(|m| *m as usize) else {
                    return Ok(());
                };
                let (Some(mesh), Some(model)) =
                    (self.meshes.get(first), self.vox.models.get(first))
                else {
                    return Err(Failure::broken(format!(
                        "there is no model {first} in the VOX"
                    )));
                };
                if mesh.is_none() {
                    return Ok(());
                }
                let [x, y, z] = [at[0], at[1], at[2]];
                let t = placed(&at, middle(model.size));
                charge(name.len() + 250)?;
                self.nodes.push(Node {
                    name: if name.is_empty() {
                        format!("Model {}", first + 1)
                    } else {
                        name.into()
                    },
                    matrix: Some([
                        x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, t[0],
                        t[1], t[2], 1.0,
                    ]),
                    mesh: *mesh,
                    ..Node::default()
                });
            }
        }
        Ok(())
    }
}

fn is_hidden(about: &Dict) -> bool {
    about.get("_hidden").is_some_and(|h| h == "1")
}

/// `_t` has three whole numbers. `_r` has, in its bits, the column of the 1 in the first two rows of
/// the matrix, and then the signs of the three rows.
fn from_dict(frame: &Dict) -> Result<Place, Failure> {
    let mut out = IDENTITY;
    if let Some(r) = frame.get("_r") {
        let r: u8 = r.trim().parse().unwrap_or(4);
        let rows = [r & 3, r >> 2 & 3];
        if rows[0] == rows[1] || rows.contains(&3) {
            return Err(Failure::broken(format!(
                "a part of the VOX is turned by {r}"
            )));
        }
        let rows = [rows[0], rows[1], 3 - rows[0] - rows[1]];
        out = [[0.0; 3]; 4];
        for (k, column) in rows.into_iter().enumerate() {
            out[column as usize][k] = if r >> (4 + k) & 1 == 1 { -1.0 } else { 1.0 };
        }
    }
    if let Some(t) = frame.get("_t") {
        for (part, v) in out[3].iter_mut().zip(t.split_whitespace()) {
            *part = v.parse::<i32>().unwrap_or(0) as f32;
        }
    }
    Ok(out)
}

struct Paints {
    all: Vec<Material>,
    /// Which one a color has
    of: [usize; 256],
    clear: [bool; 256],
}

/// Colors with the same look share a material, because the vertices have the color. Only those that
/// shine have one of their own.
fn paints(vox: &Vox, skipped: &mut Vec<&'static str>) -> Paints {
    let mut used = [false; 256];
    for [.., color] in vox.models.iter().flat_map(|m| &m.voxels) {
        used[*color as usize] = true;
    }
    let mut out = Paints {
        all: vec![],
        of: [0; 256],
        clear: [false; 256],
    };
    for i in (1..256).filter(|i| used[*i]) {
        let mut paint = Material {
            name: "Voxels".into(),
            color: [1.0; 4],
            ..Material::default()
        };
        if let Some(m) = vox.materials.get(&(i as u32)) {
            let number = |names: &[&str]| {
                let mut found = names.iter().filter_map(|n| m.get(*n)?.trim().parse().ok());
                found.next().filter(|v: &f32| v.is_finite())
            };
            let part = |names: &[&str], or: f32| number(names).unwrap_or(or).clamp(0.0, 1.0);
            match m.get("_type").map_or("", |t| t) {
                "_metal" => {
                    paint.name = "Metal".into();
                    paint.metalness = part(&["_metal", "_weight"], 1.0);
                    paint.roughness = part(&["_rough"], 0.1);
                }
                "_glass" => {
                    paint.name = "Glass".into();
                    paint.roughness = part(&["_rough"], 0.1);
                    // Something of it has to be left to see.
                    let through = part(&["_trans", "_weight"], 0.5);
                    paint.color[3] = 1.0 - through.min(0.8);
                }
                "_emit" => {
                    paint.name = format!("Light {i}");
                    let strength = part(&["_emit", "_weight"], 1.0);
                    let [r, g, b, _] = vox.palette[i];
                    paint.emissive = [r, g, b].map(|c| strength * to_linear(f32::from(c) / 255.0));
                }
                "_blend" | "_media" => skipped.push("materials"),
                _ => {}
            }
        }
        let look = |p: &Material| {
            (
                p.name.clone(),
                [p.metalness, p.roughness, p.color[3]].map(f32::to_bits),
            )
        };
        let known = out.all.iter().position(|p| look(p) == look(&paint));
        out.clear[i] = paint.color[3] < 1.0;
        out.of[i] = known.unwrap_or(out.all.len());
        if known.is_none() {
            out.all.push(paint);
        }
    }
    out
}
