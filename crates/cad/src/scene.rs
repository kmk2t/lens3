//! The parts of a model, put where the assembly has them

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use cadmpeg_ir::CadIr;
use cadmpeg_ir::design::selection::{PathStep, StepRef};
use cadmpeg_ir::display::DisplayIndex;
use cadmpeg_ir::ids::{BodyId, FaceId, OccurrenceId, ProductDefinitionId};
use cadmpeg_ir::products::{Occurrence, ProductDefinition, Storage};
use cadmpeg_ir::tessellation::{Meshed, Tessellation};
use cadmpeg_ir::topology::{self, ChildLists};
use cadmpeg_ir::transform::Transform;
use cadmpeg_ir::up_axis::UpAxis;
use cadmpeg_tessellate::{Options, Tessellator};
use lens3_glb_writer::{Converted, Failure, Glb, Node, beside, check, over, room};

use crate::shape::{Body, Look, Materials};

/// Lengths are in millimeters in every model that cadmpeg reads.
const METER: f32 = 0.001;
/// How deep assemblies may be nested, and how many parts they may place
const DEPTH: usize = 64;
const NODES: usize = 200_000;

pub fn build(main: &str, models: &BTreeMap<String, CadIr>) -> Result<Converted, Failure> {
    let mut scene = Scene {
        models: (models.iter())
            .map(|(name, ir)| (name.as_str(), Model::new(ir)))
            .collect(),
        glb: Glb::default(),
        materials: Materials::new(),
        skipped: BTreeSet::new(),
        unread: 0,
        nodes: 0,
        drawn: false,
        placed: HashSet::new(),
        hidden: HashSet::new(),
    };
    let children = scene.file(main, 0)?;
    if !scene.drawn {
        return Err(match scene.unread {
            0 if scene.skipped.contains("parts") => Failure::empty("the parts are in other files"),
            0 => Failure::empty("the model has no surfaces"),
            n => Failure::empty(format!("none of the {n} surfaces can be drawn")),
        });
    }
    let images = models.values().any(|ir| {
        let mut looks = ir.model.appearances.iter();
        let mut meshes = ir.model.tessellations.iter();
        looks.any(|a| !a.textures.is_empty()) || meshes.any(|m| !m.texture_assignments().is_empty())
    });
    if images {
        scene.skipped.insert("images");
    }
    if !scene.hidden.is_subset(&scene.placed) {
        scene.skipped.insert("hidden");
    }
    let m = METER;
    #[rustfmt::skip]
    let matrix = match models.get(main).and_then(|ir| ir.up_axis) {
        Some(UpAxis::Y) => [m, 0., 0., 0.,  0., m, 0., 0.,  0., 0., m, 0.,  0., 0., 0., 1.],
        _ => [m, 0., 0., 0.,  0., 0., -m, 0.,  0., m, 0., 0.,  0., 0., 0., 1.],
    };
    scene.glb.node(Node {
        name: main.rsplit('/').next().unwrap_or(main).into(),
        matrix: Some(matrix),
        children,
        ..Node::default()
    });
    Ok(Converted {
        glb: scene.glb.finish(),
        unit: true,
        skipped: scene.skipped.into_iter().collect(),
        unread_faces: scene.unread,
        ..Converted::default()
    })
}

struct Scene<'a> {
    models: HashMap<&'a str, Model<'a>>,
    glb: Glb,
    materials: Materials,
    skipped: BTreeSet<&'static str>,
    /// Surfaces that could not be cut into triangles
    unread: usize,
    nodes: usize,
    drawn: bool,
    /// The parts that were placed, and those that a hidden instance stands for. FreeCAD hides the
    /// original of what its links show.
    placed: HashSet<(&'a str, &'a str)>,
    hidden: HashSet<(&'a str, &'a str)>,
}

/// One file, with what is asked of it often
struct Model<'a> {
    ir: &'a CadIr,
    definitions: HashMap<&'a ProductDefinitionId, &'a ProductDefinition>,
    occurrences: HashMap<&'a OccurrenceId, &'a Occurrence>,
    bodies: HashMap<&'a BodyId, &'a topology::Body>,
    lists: ChildLists<'a>,
    display: DisplayIndex<'a>,
    tessellator: Tessellator<'a>,
    /// The meshes of bodies and of definitions that were made already
    made: HashMap<&'a str, Vec<usize>>,
}

/// Bodies that one instance shows in place of those of its part, and the way to that instance
type Instead<'a> = (&'a [PathStep], &'a [BodyId]);

impl<'a> Model<'a> {
    fn new(ir: &'a CadIr) -> Model<'a> {
        let (g, m) = (&ir.geometry, &ir.model);
        Model {
            ir,
            definitions: m.product_definitions.iter().map(|d| (&d.id, d)).collect(),
            occurrences: m.occurrences.iter().map(|o| (&o.id, o)).collect(),
            bodies: g.bodies.iter().map(|b| (&b.id, b)).collect(),
            lists: ChildLists::last_wins(&g.bodies, &g.regions, &g.shells, &g.faces),
            display: DisplayIndex::of(ir),
            tessellator: Tessellator::new(ir, fineness(ir)),
            made: HashMap::new(),
        }
    }

    /// The definitions that nothing places
    fn tops(&self) -> Vec<&'a ProductDefinition> {
        let model = &self.ir.model;
        let placed: HashSet<_> = model.occurrences.iter().map(|o| &o.prototype).collect();
        (model.product_definitions.iter())
            .filter(|d| !matches!(d.storage, Storage::External(_)))
            .filter(|d| d.is_root() || !placed.contains(&d.id))
            .collect()
    }

    /// The bodies that no definition has
    fn loose(&self) -> Vec<&'a BodyId> {
        let held: HashSet<_> = (self.ir.model.product_definitions.iter())
            .flat_map(ProductDefinition::listed_bodies)
            .collect();
        let all = self.ir.geometry.bodies.iter().map(|b| &b.id);
        all.filter(|id| !held.contains(id)).collect()
    }

    fn body(&mut self, id: &BodyId, count: &mut Count) -> Option<(&'a str, Body)> {
        let body = *self.bodies.get(id)?;
        if !self.display.is_shown(&body.id) {
            count.skipped.insert("hidden");
            return None;
        }
        let mut shape = Body::new(body.transform);
        let mut unread: HashSet<&FaceId> = HashSet::new();
        let faces: Vec<_> = self.lists.stated_body_faces(&body.id).collect();
        let mut numbers = 0usize;
        for face in &faces {
            if !self.display.is_shown(&face.id) {
                count.skipped.insert("hidden");
                continue;
            }
            match self.tessellator.face(&face.id) {
                Ok(mesh) => {
                    numbers += 2 * mesh.positions.len() + mesh.triangles.len();
                    if room(numbers, 24).is_err() {
                        over("a body has too many triangles");
                        return None;
                    }
                    shape.face(Look::of(self.display.color(&face.id)), &mesh);
                }
                Err(_) => _ = unread.insert(&face.id),
            }
        }
        // The file may hold triangles as well. They may be coarser, but nothing is missing.
        let (whole, some): (Vec<_>, Vec<_>) = (self.ir.model.tessellations.iter())
            .filter(|t| t.of.body() == Some(&body.id))
            .partition(|t| t.of.faces().is_empty());
        if !whole.is_empty() && (faces.is_empty() || !unread.is_empty()) {
            shape = Body::new(body.transform);
            for mesh in whole {
                self.stored(&mut shape, mesh);
            }
            unread.clear();
        } else {
            for mesh in some {
                let of = mesh.of.faces();
                if faces.is_empty() || of.iter().all(|f| unread.contains(f)) {
                    self.stored(&mut shape, mesh);
                    unread.retain(|f| !of.contains(f));
                }
            }
        }
        count.unread += unread.len();
        self.cages(&body.id, &mut shape, count);
        if shape.is_empty() {
            if faces.is_empty() {
                count.skipped.insert("curves");
            }
            return None;
        }
        Some((body.name.as_deref().unwrap_or_default(), shape))
    }

    /// Adds a mesh of the file, in the colors of the faces that its triangles are of.
    fn stored(&self, shape: &mut Body, mesh: &Tessellation) {
        let color = |id: &FaceId| self.display.color(id);
        let own = self.display.color(&mesh.id);
        let body = mesh.of.body().and_then(|b| self.display.color(b));
        let all = match mesh.of.faces() {
            [face] => color(face),
            _ => own.or(body),
        };
        let mut looks = vec![Look::of(all); mesh.triangle_count()];
        for group in mesh.triangle_groups() {
            if let Some(color) = group.face.as_ref().and_then(color) {
                for &t in &group.triangles {
                    looks[t as usize] = Look::of(Some(color));
                }
            }
        }
        shape.mesh(mesh, |t| looks[t]);
    }

    /// Subdivision surfaces are shown as the cage that shapes them.
    fn cages(&self, body: &BodyId, shape: &mut Body, count: &mut Count) {
        for subd in &self.ir.geometry.subds {
            let of = self.display.body(&subd.id);
            if of.is_none_or(|of| of.as_str() != body.as_str()) {
                continue;
            }
            let look = Look::of(self.display.color(&subd.id));
            let (vertices, edges) = (subd.cage.vertices(), subd.cage.edges());
            for face in subd.cage.faces() {
                let corners: Option<Vec<_>> = (face.edge_uses())
                    .map(|used| {
                        let ends = edges.get(used.edge as usize)?.vertices();
                        let start = ends[usize::from(used.reversed)];
                        Some(vertices.get(start as usize)?.point().get())
                    })
                    .collect();
                if let Some(corners) = corners {
                    shape.polygon(look, &corners);
                }
            }
            count.skipped.insert("subdivision");
        }
    }

    /// The triangles and points that a definition has besides its bodies. Those that only show what
    /// the bodies are count when it is `alone`, without bodies.
    fn besides(
        &self,
        of: &ProductDefinition,
        alone: bool,
        count: &mut Count,
    ) -> Vec<(&'a str, Body)> {
        let mut all = vec![];
        for mesh in &self.ir.model.tessellations {
            let mut shape = Body::new(None);
            match &mesh.of {
                Meshed::Definition {
                    definition,
                    name,
                    color,
                    visible,
                } if *definition == of.id => {
                    if *visible == Some(false) || !self.display.is_shown(&mesh.id) {
                        count.skipped.insert("hidden");
                        continue;
                    }
                    let look = Look::of(color.or_else(|| self.display.color(&mesh.id)));
                    shape.mesh(mesh, |_| look);
                    all.push((name.as_ref().map_or("", |n| n.as_str()), shape));
                }
                Meshed::Display { definition } if *definition == of.id && alone => {
                    self.stored(&mut shape, mesh);
                    all.push(("", shape));
                }
                _ => {}
            }
        }
        let clouds = &self.ir.model.point_clouds;
        for cloud in clouds.iter().filter(|c| c.definition == of.id) {
            if cloud.visible == Some(false) {
                count.skipped.insert("hidden");
                continue;
            }
            let mut shape = Body::new(None);
            let points = cloud.positions.iter().map(|p| p.get());
            shape.points(Look::of(cloud.color), points);
            all.push((cloud.name.as_ref().map_or("", |n| n.as_str()), shape));
        }
        all.retain(|(_, shape)| !shape.is_empty());
        all
    }
}

/// How fine the triangles are. The angle alone keeps circles of every size round, and the distance
/// bounds long and shallow curves. Models with very many surfaces get fewer triangles.
fn fineness(ir: &CadIr) -> Options {
    let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &ir.geometry.points {
        let p = p.position().get();
        for (axis, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            low[axis] = low[axis].min(v);
            high[axis] = high[axis].max(v);
        }
    }
    let size = (0..3).map(|i| (high[i] - low[i]).max(0.0).powi(2));
    let size = size.sum::<f64>().sqrt();
    let (angle, share) = match ir.geometry.faces.len() {
        0..2_000 => (0.2, 2000.0),
        2_000..20_000 => (0.35, 1000.0),
        _ => (0.55, 500.0),
    };
    Options {
        // Points tell no size when there are none, as in a ball.
        chord: match size > 0.0 && size.is_finite() {
            true => size / share,
            false => 0.1,
        },
        angle,
        ..Options::default()
    }
}

/// What is told to the page
#[derive(Default)]
struct Count {
    skipped: BTreeSet<&'static str>,
    unread: usize,
}

impl<'a> Scene<'a> {
    fn count(&mut self, count: Count) {
        self.skipped.extend(count.skipped);
        self.unread += count.unread;
    }

    fn write(&mut self, all: Vec<(&'a str, Body)>) -> Vec<usize> {
        (all.iter())
            .map(|(name, shape)| shape.write(&mut self.glb, name, &mut self.materials))
            .collect()
    }

    fn node(&mut self, node: Node) -> Result<usize, Failure> {
        self.nodes += 1;
        if self.nodes > NODES {
            return Err(Failure::too_large(format!("more than {NODES} parts")));
        }
        self.drawn |= node.mesh.is_some();
        Ok(self.glb.node(node))
    }

    fn shape(&mut self, mesh: usize) -> Result<usize, Failure> {
        self.node(Node {
            mesh: Some(mesh),
            ..Node::default()
        })
    }

    /// The nodes of everything in a file. There are none when the file is missing.
    fn file(&mut self, name: &str, depth: usize) -> Result<Vec<usize>, Failure> {
        let Some((&file, model)) = self.models.get_key_value(name) else {
            return Ok(vec![]);
        };
        let (ir, tops, loose) = (model.ir, model.tops(), model.loose());
        let others = std::mem::take(&mut self.drawn);
        let mut nodes = vec![];
        for top in tops {
            nodes.push(self.definition(file, top, None, &[], depth)?);
        }
        for body in loose {
            check()?;
            for mesh in self.body(file, body) {
                nodes.push(self.shape(mesh)?);
            }
        }
        if !self.drawn {
            let mut shape = Body::new(None);
            for mesh in &ir.model.tessellations {
                if matches!(mesh.of, Meshed::Unresolved) {
                    self.models[file].stored(&mut shape, mesh);
                }
            }
            if !shape.is_empty() {
                for mesh in self.write(vec![("", shape)]) {
                    nodes.push(self.shape(mesh)?);
                }
            }
        }
        self.drawn |= others;
        Ok(nodes)
    }

    /// The meshes of a body, made once
    fn body(&mut self, file: &'a str, id: &'a BodyId) -> Vec<usize> {
        let Some(model) = self.models.get_mut(file) else {
            return vec![];
        };
        if let Some(made) = model.made.get(id.as_str()) {
            return made.clone();
        }
        let mut count = Count::default();
        let shape = model.body(id, &mut count);
        self.count(count);
        let meshes = self.write(shape.into_iter().collect());
        self.keep(file, id.as_str(), &meshes);
        meshes
    }

    fn keep(&mut self, file: &str, id: &'a str, meshes: &[usize]) {
        if let Some(model) = self.models.get_mut(file) {
            model.made.insert(id, meshes.to_vec());
        }
    }

    fn definition(
        &mut self,
        file: &'a str,
        definition: &'a ProductDefinition,
        placed: Option<&'a Occurrence>,
        instead: &[Instead<'a>],
        depth: usize,
    ) -> Result<usize, Failure> {
        if depth > DEPTH {
            return Err(Failure::broken("a part holds itself"));
        }
        check()?;
        self.placed.insert((file, definition.id.as_str()));
        let name = (placed.and_then(|o| o.name.as_deref()))
            .filter(|n| !n.trim().is_empty())
            .or(definition.name())
            .unwrap_or_default();
        let mut node = Node {
            name: name.into(),
            matrix: placed.and_then(|o| o.transform).map(columns),
            ..Node::default()
        };
        if let Storage::External(document) = &definition.storage {
            if let Some(path) = &document.path {
                node.children = self.file(&beside(file, path.as_str()), depth + 1)?;
            }
            if node.children.is_empty() {
                self.skipped.insert("parts");
            }
            return self.node(node);
        }

        let other = instead.iter().find(|(way, _)| way.is_empty());
        let bodies = other.map_or(definition.bodies.as_slice(), |(_, bodies)| bodies);
        let mut meshes = vec![];
        for body in bodies {
            check()?;
            meshes.extend(self.body(file, body));
        }
        let model = &self.models[file];
        match model.made.get(definition.id.as_str()) {
            Some(made) => meshes.extend(made),
            None => {
                let mut count = Count::default();
                let more = model.besides(definition, meshes.is_empty(), &mut count);
                self.count(count);
                let more = self.write(more);
                self.keep(file, definition.id.as_str(), &more);
                meshes.extend(more);
            }
        }
        if let [mesh] = meshes[..] {
            node.mesh = Some(mesh);
        } else {
            for mesh in meshes {
                node.children.push(self.shape(mesh)?);
            }
        }

        for id in &definition.occurrences {
            let model = &self.models[file];
            let Some(&occurrence) = model.occurrences.get(id) else {
                continue;
            };
            let Some(&part) = model.definitions.get(&occurrence.prototype) else {
                self.skipped.insert("parts");
                continue;
            };
            if occurrence.suppressed == Some(true) {
                continue;
            }
            if occurrence.visible == Some(false) {
                self.hidden.insert((file, part.id.as_str()));
                continue;
            }
            let own = (definition.instance_bodies.iter())
                .map(|i| (i.occurrence.0.as_slice(), i.bodies.as_slice()));
            let below: Vec<Instead> = (own.chain(instead.iter().copied()))
                .filter(|(way, _)| {
                    way.first()
                        .is_some_and(|step| step.occurrence == StepRef::Occurrence(id.clone()))
                })
                .map(|(way, bodies)| (&way[1..], bodies))
                .collect();
            let child = self.definition(file, part, Some(occurrence), &below, depth + 1)?;
            node.children.push(child);
        }
        self.node(node)
    }
}

fn columns(t: Transform) -> [f32; 16] {
    let rows = t.rows();
    std::array::from_fn(|i| rows[i % 4][i / 4] as f32)
}
