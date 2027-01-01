//! Turns X3D and VRML into GLB. Both have the same nodes, and only write them in other ways.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.x3d");
//! // `path` is an X3D or VRML file.
//! let done = miru3d_import_x3d::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod motion;
mod shape;
mod tree;
mod vrml;
mod xml;

use glam::{Mat4, Quat, Vec3};
use miru3d_glb_writer::{
    Corner, Corners, Glb, Material, Node, Primitive, Texture, beside, check, importer, most, room,
    to_linear,
};
use miru3d_uri as uri;
use motion::Placed;
use shape::{Lists, Solid, Strokes};
use std::collections::HashMap;
use std::rc::Rc;
use tree::{DEPTH, Id, Tree};

importer!(deps, convert);

/// The viewer looks for the images.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// How many nodes are placed at most. One that is used in two places counts twice.
const PLACES: usize = 200_000;

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let text = miru3d_packed_text::text(bytes, &["x3d", "x3dv", "wrl"])?;
    let doc;
    let tree = if text.trim_start().starts_with('<') {
        doc = miru3d_packed_text::xml(&text)?;
        xml::read(&doc)?
    } else {
        vrml::read(&text)?
    };
    let mut file = File {
        main,
        tree: &tree,
        glb: Glb::default(),
        lists: Lists::default(),
        meshes: HashMap::new(),
        materials: HashMap::new(),
        images: HashMap::new(),
        placed: HashMap::new(),
        joints: vec![],
        skin: None,
        places: PLACES,
        depth: 0,
        corners: most(shape::MOST, 16),
        skipped: vec![],
    };
    let mut children = vec![];
    for id in &tree.tops {
        children.extend(file.place(*id)?);
    }
    if children.is_empty() {
        return Err(Failure::empty("there is no shape in the file"));
    }
    if motion::animations(&tree, &file.placed, &mut file.glb)? {
        file.skipped.push("animations");
    }
    file.glb.node(Node {
        name: "Scene".into(),
        scale: [tree.unit; 3],
        children,
        ..Node::default()
    });
    file.skipped.sort_unstable();
    file.skipped.dedup();
    Ok(Converted {
        glb: file.glb.finish(),
        format: tree.format.clone(),
        unit: true,
        skipped: file.skipped,
    })
}

struct File<'a> {
    main: &'a str,
    tree: &'a Tree<'a>,
    glb: Glb,
    lists: Lists,
    /// By geometry and appearance
    meshes: HashMap<(Id, Option<Id>), Option<usize>>,
    materials: HashMap<(Option<Id>, Look), usize>,
    images: HashMap<Id, Option<usize>>,
    placed: HashMap<Id, Vec<Placed>>,
    /// Those of the humanoid that is being put together, with what goes before them
    joints: Vec<(Id, usize, Mat4)>,
    skin: Option<Rc<Skin>>,
    places: usize,
    /// How many nodes are around the one that is being placed
    depth: usize,
    corners: usize,
    skipped: Vec<&'static str>,
}

/// What a material has to know about the shape
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Look {
    colored: bool,
    clear: bool,
    strokes: bool,
}

struct Skin {
    /// From `Glb::skin`
    skin: usize,
    /// The node with the places that the joints move
    coordinates: Id,
    /// For each place, which joints do and how much
    weights: Vec<([u16; 4], [f32; 4])>,
}

impl File<'_> {
    /// The node for one of the file, if there is something to see in it
    fn place(&mut self, id: Id) -> Result<Option<usize>, Failure> {
        self.places = (self.places.checked_sub(1))
            .ok_or_else(|| Failure::too_large("too many nodes are placed"))?;
        check()?;
        if self.depth >= DEPTH {
            return Err(Failure::too_large("the nodes lie too deep in each other"));
        }
        let item = &self.tree.items[id];
        // Its text is read again wherever it is used.
        self.spend(item.weight())?;
        // The skin still follows a joint that is not to be seen.
        if item.kind != "HAnimJoint" && !item.flag("visible", true) {
            self.skipped.push("hidden");
            return Ok(None);
        }
        self.depth += 1;
        let out = self.node(id);
        self.depth -= 1;
        out
    }

    fn node(&mut self, id: Id) -> Result<Option<usize>, Failure> {
        let item = &self.tree.items[id];
        match item.kind {
            "Shape" => {
                let mesh = self.shape(id)?;
                return Ok(mesh.map(|(mesh, skin)| {
                    self.glb.node(Node {
                        name: item.name.into(),
                        mesh: Some(mesh),
                        skin,
                        ..Node::default()
                    })
                }));
            }
            "Group" | "StaticGroup" | "Anchor" | "Collision" | "Billboard" | "CADLayer"
            | "CADAssembly" | "CADFace" | "HAnimSegment" | "ViewpointGroup" | "PickableGroup"
            | "LayerSet" | "Layer" => {
                let children = self.inside(id, |_, _| true)?;
                return Ok(self.group(item.name, children));
            }
            "Transform" | "CADPart" | "HAnimSite" => {
                let children = self.inside(id, |_, _| true)?;
                if children.is_empty() {
                    return Ok(None);
                }
                return self.transform(id, children).map(Some);
            }
            "HAnimJoint" => {
                let children = self.inside(id, |_, _| true)?;
                return self.transform(id, children).map(Some);
            }
            "HAnimHumanoid" => return self.humanoid(id),
            "Switch" => {
                let choice = item.list::<i32>("whichChoice")?.first().copied();
                let choice = choice.and_then(|i| usize::try_from(i).ok());
                let children = self.choices(id);
                if children.len() > usize::from(choice.is_some()) {
                    self.skipped.push("hidden");
                }
                let child = choice.and_then(|i| children.get(i));
                let child = child.map(|child| self.place(*child)).transpose()?;
                return Ok(self.group(item.name, child.flatten().into_iter().collect()));
            }
            "LOD" => {
                // The first is the finest.
                let children = self.choices(id);
                if children.len() > 1 {
                    self.skipped.push("lods");
                }
                let child = children.first().map(|child| self.place(*child));
                let child = child.transpose()?.flatten();
                return Ok(self.group(item.name, child.into_iter().collect()));
            }
            "PROTO" | "Inline" | "ParticleSystem" | "LayoutLayer" | "ScreenGroup" => {
                self.skipped.push("parts");
            }
            "DirectionalLight" | "PointLight" | "SpotLight" => self.skipped.push("lights"),
            kind if kind.starts_with("Geo") => self.skipped.push("parts"),
            kind if kind.starts_with("Nurbs") => self.skipped.push("curves"),
            // Clocks, cameras, sounds and so on
            _ => {}
        }
        Ok(None)
    }

    /// The children that a Switch or an LOD counts, also those that are not there
    fn choices(&self, id: Id) -> Vec<Id> {
        let nodes = self.tree.items[id].nodes.iter();
        let counts = |(field, child): &&(&str, Id)| {
            ["", "children", "choice", "level"].contains(field)
                && !self.tree.items[*child].kind.starts_with("Metadata")
        };
        nodes.filter(counts).map(|n| n.1).collect()
    }

    fn inside(
        &mut self,
        id: Id,
        which: impl Fn(&str, &str) -> bool,
    ) -> Result<Vec<usize>, Failure> {
        let mut out = vec![];
        for (field, child) in &self.tree.items[id].nodes {
            // These are not to be seen, or are there a second time.
            let other = ["proxy", "joints", "segments", "sites", "viewpoints"].contains(field);
            if !other && which(field, self.tree.items[*child].kind) {
                out.extend(self.place(*child)?);
            }
        }
        Ok(out)
    }

    fn group(&mut self, name: &str, children: Vec<usize>) -> Option<usize> {
        let node = Node {
            name: name.into(),
            children,
            ..Node::default()
        };
        (!node.children.is_empty()).then(|| self.glb.node(node))
    }

    fn transform(&mut self, id: Id, mut children: Vec<usize>) -> Result<usize, Failure> {
        let item = &self.tree.items[id];
        let center = Vec3::from(item.some("center", [0.0; 3])?);
        let after = shape::turn(item.some("scaleOrientation", [0.0; 4])?);
        // It turns around the center, and gets larger along other axes.
        let before = Mat4::from_quat(after.inverse()) * Mat4::from_translation(-center);
        if center != Vec3::ZERO || after != Quat::IDENTITY {
            children = vec![self.glb.node(Node {
                translation: (after.inverse() * -center).into(),
                rotation: after.inverse().into(),
                children,
                ..Node::default()
            })];
        }
        let translation = center + Vec3::from(item.some("translation", [0.0; 3])?);
        let node = self.glb.node(Node {
            name: item.name.into(),
            translation: translation.into(),
            rotation: (shape::turn(item.some("rotation", [0.0; 4])?) * after).into(),
            scale: item.some("scale", [1.0; 3])?,
            children,
            ..Node::default()
        });
        if item.kind == "HAnimJoint" {
            self.joints.push((id, node, before));
        }
        self.placed.entry(id).or_default().push(Placed {
            node,
            center,
            after,
        });
        Ok(node)
    }

    /// A body, whose skin follows its joints
    fn humanoid(&mut self, id: Id) -> Result<Option<usize>, Failure> {
        let outside = std::mem::take(&mut self.joints);
        let is_skin =
            |field: &str, kind: &str| field == "skin" || field.is_empty() && kind == "Shape";
        let mut children = self.inside(id, |field, kind| !is_skin(field, kind))?;
        let joints = std::mem::replace(&mut self.joints, outside);
        let of = &self.tree.items[id].nodes;
        let coordinates = of.iter().find(|n| n.0 == "skinCoord").map(|n| n.1);
        let coordinates = coordinates.or_else(|| shape::coordinates(self.tree, id));
        let skin = match coordinates {
            Some(c) => self.bind(c, &joints, &mut children)?,
            None => None,
        };
        let outside = std::mem::replace(&mut self.skin, skin);
        let skins = self.inside(id, is_skin);
        self.skin = outside;
        children.extend(skins?);
        if children.is_empty() {
            return Ok(None);
        }
        self.transform(id, children).map(Some)
    }

    fn bind(
        &mut self,
        coordinates: Id,
        joints: &[(Id, usize, Mat4)],
        children: &mut Vec<usize>,
    ) -> Result<Option<Rc<Skin>>, Failure> {
        self.spend(self.tree.items[coordinates].weight())?;
        let count = self.tree.items[coordinates].numbers("point")?.len() / 3;
        let mut weights = vec![([0; 4], [0.0f32; 4]); count];
        let mut some = false;
        for (i, (id, ..)) in joints.iter().enumerate() {
            let item = &self.tree.items[*id];
            let shares = item.numbers("skinCoordWeight")?;
            let i =
                u16::try_from(i).map_err(|_| Failure::too_large("a body has too many joints"))?;
            for (at, vertex) in item.list::<i32>("skinCoordIndex")?.into_iter().enumerate() {
                let place = usize::try_from(vertex).ok();
                let Some((ids, all)) = place.and_then(|v| weights.get_mut(v)) else {
                    continue;
                };
                let share = shares.get(at).copied().unwrap_or(1.0);
                // The four that count most
                let least = (0..4)
                    .min_by(|a, b| all[*a].total_cmp(&all[*b]))
                    .unwrap_or(0);
                if share > all[least] {
                    (ids[least], all[least]) = (i, share);
                    some = true;
                }
            }
        }
        if !some {
            return Ok(None);
        }
        let mut nodes: Vec<usize> = joints.iter().map(|j| j.1).collect();
        let mut inverse: Vec<[f32; 16]> = joints.iter().map(|j| j.2.to_cols_array()).collect();
        // What no joint moves stays with the body.
        let still = nodes.len();
        for (ids, all) in &mut weights {
            let sum: f32 = all.iter().sum();
            if sum > 0.0 {
                all.iter_mut().for_each(|w| *w /= sum);
                continue;
            }
            if nodes.len() == still {
                let node = self.glb.node(Node::default());
                children.push(node);
                nodes.push(node);
                inverse.push(Mat4::IDENTITY.to_cols_array());
            }
            let still = u16::try_from(still)
                .map_err(|_| Failure::too_large("a body has too many joints"))?;
            (*ids, *all) = ([still, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
        }
        Ok(Some(Rc::new(Skin {
            skin: self.glb.skin(&nodes, &inverse),
            coordinates,
            weights,
        })))
    }

    /// The mesh of a shape, with its skin
    fn shape(&mut self, id: Id) -> Result<Option<(usize, Option<usize>)>, Failure> {
        let item = &self.tree.items[id];
        let appearance = self.tree.child(id, &["Appearance"]);
        let geometry = item.nodes.iter().find(|(field, node)| {
            let kind = self.tree.items[*node].kind;
            *field == "geometry"
                || field.is_empty() && kind != "Appearance" && !kind.starts_with("Metadata")
        });
        let Some((_, geometry)) = geometry else {
            return Ok(None);
        };
        let skin = self.skin.clone();
        let skin = skin.filter(|s| shape::coordinates(self.tree, *geometry) == Some(s.coordinates));
        if skin.is_none()
            && let Some(mesh) = self.meshes.get(&(*geometry, appearance))
        {
            return Ok(mesh.map(|m| (m, None)));
        }
        // Its text is read again for every appearance.
        self.spend(self.tree.items[*geometry].weight())?;
        let name = if item.name.is_empty() {
            self.tree.items[*geometry].name
        } else {
            item.name
        };
        let mesh = if let Some(solid) = shape::solid(self.tree, *geometry, &mut self.lists)? {
            self.solid(name, solid, appearance, skin.as_deref())?
        } else if let Some(s) = shape::strokes(self.tree, *geometry, &mut self.lists)? {
            self.strokes(name, &s, appearance)?
        } else {
            let curved = self.tree.items[*geometry].kind.starts_with("Nurbs");
            self.skipped.push(if curved { "curves" } else { "parts" });
            None
        };
        if let Some(skin) = skin {
            return Ok(mesh.map(|m| (m, Some(skin.skin))));
        }
        self.meshes.insert((*geometry, appearance), mesh);
        Ok(mesh.map(|m| (m, None)))
    }

    fn spend(&mut self, corners: usize) -> Result<(), Failure> {
        let left = self.corners.checked_sub(corners);
        self.corners =
            left.ok_or_else(|| Failure::too_large("the shapes have too many corners"))?;
        Ok(())
    }

    fn solid(
        &mut self,
        name: &str,
        mut solid: Solid,
        appearance: Option<Id>,
        skin: Option<&Skin>,
    ) -> Result<Option<usize>, Failure> {
        if solid.corners.is_empty() {
            return Ok(None);
        }
        self.spend(solid.corners.len())?;
        room(solid.corners.len(), 100)?;
        let look = Look {
            colored: !solid.colors.is_empty(),
            clear: solid.colors.iter().any(|c| c[3] < 1.0),
            strokes: false,
        };
        let (material, mapped) = self.material(appearance, look)?;
        if mapped {
            solid.cover();
        }
        let corner = |c: &[u32; 4]| {
            let [v, n, t, color] = c.map(|i| i as usize);
            let uv = solid.uvs.get(t).filter(|_| mapped);
            Corner {
                position: solid.positions[v],
                normal: solid.normals.get(n).copied().unwrap_or_default(),
                uv: uv.map_or([0.0; 2], |[u, v]| [*u, 1.0 - v]),
                color: solid.colors.get(color).copied().unwrap_or([1.0; 4]),
            }
        };
        let Some(skin) = skin else {
            let mut corners = Corners::default();
            solid.corners.iter().for_each(|c| corners.add(&corner(c)));
            return Ok(Some(self.glb.mesh(
                name,
                &[corners.primitive(material)],
                &[],
            )));
        };
        // Here the same place may follow other joints, so every corner is a vertex.
        let corners: Vec<Corner> = solid.corners.iter().map(corner).collect();
        let normals = corners.iter().any(|c| c.normal != [0.0; 3]);
        let bound = |c: &[u32; 4]| skin.weights[c[0] as usize];
        let flat = |of: fn(&Corner) -> [f32; 3]| corners.iter().flat_map(of).collect::<Vec<_>>();
        let colors: Vec<f32> = corners.iter().flat_map(|c| c.color).collect();
        let primitive = Primitive {
            positions: &flat(|c| c.position),
            normals: &if normals { flat(|c| c.normal) } else { vec![] },
            uvs: &if mapped {
                vec![corners.iter().flat_map(|c| c.uv).collect()]
            } else {
                vec![]
            },
            colors: if look.colored { &colors } else { &[] },
            joints: &(solid.corners.iter().flat_map(|c| bound(c).0)).collect::<Vec<_>>(),
            weights: &(solid.corners.iter().flat_map(|c| bound(c).1)).collect::<Vec<_>>(),
            material: Some(material),
            ..Primitive::default()
        };
        Ok(Some(self.glb.mesh(name, &[primitive], &[])))
    }

    fn strokes(
        &mut self,
        name: &str,
        strokes: &Strokes,
        appearance: Option<Id>,
    ) -> Result<Option<usize>, Failure> {
        if strokes.positions.is_empty() {
            return Ok(None);
        }
        self.spend(strokes.positions.len() / 3)?;
        let look = Look {
            colored: !strokes.colors.is_empty(),
            clear: strokes.colors.as_chunks::<4>().0.iter().any(|c| c[3] < 1.0),
            strokes: true,
        };
        let primitive = Primitive {
            shape: strokes.shape,
            positions: &strokes.positions,
            colors: &strokes.colors,
            material: Some(self.material(appearance, look)?.0),
            ..Primitive::default()
        };
        Ok(Some(self.glb.mesh(name, &[primitive], &[])))
    }

    /// Also tells whether it has images.
    fn material(&mut self, id: Option<Id>, look: Look) -> Result<(usize, bool), Failure> {
        let own = id.and_then(|id| self.appearance(id));
        let mapped = own.is_some_and(|[_, texture]| texture.is_some()) && !look.strokes
            || own.is_some_and(|[material, _]| material.is_some_and(|m| self.has_images(m)));
        if let Some(i) = self.materials.get(&(id, look)) {
            return Ok((*i, mapped));
        }
        let mut out = Material {
            // Without a material, a shape is as bright as it can be.
            color: [1.0; 4],
            blend: look.clear,
            ..Material::default()
        };
        if let Some(id) = id {
            let [material, texture] = own.unwrap_or_default();
            out.name = self.tree.items[id].name.into();
            if let Some(m) = material {
                self.paint(m, look, &mut out)?;
            }
            if let Some(t) = texture.filter(|_| !look.strokes) {
                out.map = self.texture(t)?;
                // Until X3D 4, an image was there instead of the color.
                let modern = self.tree.format.starts_with("X3D 4");
                if out.map.is_some() && !modern {
                    out.color = [1.0, 1.0, 1.0, out.color[3]];
                }
            }
            self.turn_images(id, &mut out)?;
            // Many images leave out a part of the surface, and nothing in the file tells.
            out.cutout = out.map.is_some().then_some(0.5);
        }
        if look.colored {
            out.color = [1.0, 1.0, 1.0, out.color[3]];
        }
        let i = self.glb.material(&out);
        self.materials.insert((id, look), i);
        Ok((i, mapped))
    }

    /// The material and the image of an appearance
    fn appearance(&self, id: Id) -> Option<[Option<Id>; 2]> {
        let kinds = [
            "Material",
            "PhysicalMaterial",
            "UnlitMaterial",
            "TwoSidedMaterial",
        ];
        let texture = self.tree.items[id].nodes.iter().find(|(field, node)| {
            let kind = self.tree.items[*node].kind;
            *field == "texture" || field.is_empty() && kind.ends_with("Texture")
        });
        Some([self.tree.child(id, &kinds), texture.map(|t| t.1)])
    }

    fn has_images(&self, material: Id) -> bool {
        let mut nodes = self.tree.items[material].nodes.iter();
        nodes.any(|(field, _)| field.ends_with("Texture"))
    }

    fn paint(&mut self, id: Id, look: Look, out: &mut Material) -> Result<(), Failure> {
        let item = &self.tree.items[id];
        if out.name.is_empty() {
            out.name = item.name.into();
        }
        let color = |field: &str, other: f32| -> Result<[f32; 3], Failure> {
            Ok(item.some(field, [other; 3])?.map(|c| c.clamp(0.0, 1.0)))
        };
        let linear = |c: [f32; 3]| c.map(to_linear);
        let alpha = 1.0 - item.number("transparency", 0.0)?.clamp(0.0, 1.0);
        let glow = color("emissiveColor", 0.0)?;
        let physical = item.kind == "PhysicalMaterial";
        let base = if physical {
            color("baseColor", 1.0)?
        } else if item.kind == "UnlitMaterial" {
            linear(color("emissiveColor", 1.0)?)
        } else if look.strokes && glow != [0.0; 3] {
            // Lines and points do not reflect light, they glow.
            linear(glow)
        } else {
            linear(color("diffuseColor", 0.8)?)
        };
        out.color = [base[0], base[1], base[2], alpha];
        if physical {
            out.metalness = item.number("metallic", 1.0)?.clamp(0.0, 1.0);
            out.roughness = item.number("roughness", 1.0)?.clamp(0.0, 1.0);
            out.emissive = glow;
        } else if item.kind == "UnlitMaterial" || item.kind == "TwoSidedMaterial" {
            self.skipped.push("materials");
        } else if !look.strokes {
            out.emissive = linear(glow);
            // How large the shine is, as far as there is one
            let shine = color("specularColor", 0.0)?.into_iter().fold(0.0, f32::max);
            let width =
                (2.0 / (item.number("shininess", 0.2)?.clamp(0.0, 1.0) * 128.0 + 2.0)).sqrt();
            out.roughness = 0.8 + (width.min(0.8) - 0.8) * shine;
        }
        for (field, node) in &item.nodes {
            let map = match *field {
                "diffuseTexture" | "baseTexture" => &mut out.map,
                "normalTexture" => &mut out.normal_map,
                "emissiveTexture" if item.kind == "UnlitMaterial" => &mut out.map,
                "emissiveTexture" => &mut out.emissive_map,
                "metallicRoughnessTexture" => &mut out.metal_rough_map,
                "occlusionTexture" => &mut out.occlusion_map,
                field if field.ends_with("Texture") => {
                    self.skipped.push("texture-layers");
                    continue;
                }
                _ => continue,
            };
            *map = self.texture(*node)?;
        }
        Ok(())
    }

    /// Images may be moved, and turned around a center.
    fn turn_images(&mut self, appearance: Id, out: &mut Material) -> Result<(), Failure> {
        let kinds = ["TextureTransform", "MultiTextureTransform"];
        let Some(mut id) = self.tree.child(appearance, &kinds) else {
            return Ok(());
        };
        if let Some(first) = self.tree.child(id, &["TextureTransform"]) {
            id = first;
        }
        let item = &self.tree.items[id];
        let [cx, cy] = item.some("center", [0.0; 2])?.map(f64::from);
        let [tx, ty] = item.some("translation", [0.0; 2])?.map(f64::from);
        let [sx, sy] = item.some("scale", [1.0; 2])?.map(f64::from);
        let (sin, cos) = f64::from(item.number("rotation", 0.0)?).sin_cos();
        let (a, b, c, d) = (sx * cos, -sx * sin, sy * sin, sy * cos);
        let (x, y) = (tx + cx, ty + cy);
        let place = [[a, b, a * x + b * y - cx], [c, d, c * x + d * y - cy]];
        for map in [
            &mut out.map,
            &mut out.normal_map,
            &mut out.emissive_map,
            &mut out.metal_rough_map,
            &mut out.occlusion_map,
        ] {
            *map = map.take().map(|t| t.placed(place));
        }
        Ok(())
    }

    fn texture(&mut self, id: Id) -> Result<Option<Texture>, Failure> {
        let mut id = id;
        if self.tree.items[id].kind == "MultiTexture" {
            if self.tree.items[id].nodes.len() > 1 {
                self.skipped.push("texture-layers");
            }
            let Some(first) = self.tree.child(id, &["ImageTexture"]) else {
                return Ok(None);
            };
            id = first;
        }
        let item = &self.tree.items[id];
        let image = match self.images.get(&id) {
            Some(image) => *image,
            None => {
                let urls = item.strings("url");
                let image = if item.kind == "ImageTexture" {
                    self.image(&urls)
                } else {
                    None
                };
                if image.is_none() {
                    self.skipped.push("images");
                }
                self.images.insert(id, image);
                image
            }
        };
        Ok(image.map(|image| Texture {
            clamp: [!item.flag("repeatS", true), !item.flag("repeatT", true)],
            ..Texture::new(image)
        }))
    }

    /// The first of the places that is not on the internet
    fn image(&mut self, urls: &[String]) -> Option<usize> {
        let far = |u: &&String| u.contains("://");
        let url = urls.iter().find(|u| !far(u)).or(urls.first())?;
        if url.starts_with("data:") {
            let (_, bytes) = uri::data(url)?;
            return Some(self.glb.image("image", &bytes));
        }
        // One from there may lie next to the model too.
        let file = if far(&url) {
            url.rsplit('/').next()?
        } else {
            url
        };
        let file = uri::file(file);
        (!file.is_empty()).then(|| self.glb.image_file(&beside(self.main, &file)))
    }
}
