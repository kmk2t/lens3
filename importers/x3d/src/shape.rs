//! The geometry nodes, as triangles, lines and points.

use crate::tree::{Id, Item, Tree};
use glam::{Mat3, Quat, Vec2, Vec3};
use miru3d_glb_writer::{Failure, Shape, most, poly, room, smooth, to_linear};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::rc::Rc;

/// How many corners all shapes may have together. Round shapes and those pulled along a line need
/// few letters for a lot of them.
pub const MOST: usize = 30_000_000;
/// For a corner without a normal, a place on the image, or a color
const NONE: u32 = u32::MAX;
/// How many sides something round has
const SIDES: u32 = 32;

/// Triangles whose corners name what they have, as in an OBJ
#[derive(Default)]
pub struct Solid {
    pub positions: Rc<Vec<[f32; 3]>>,
    pub normals: Rc<Vec<[f32; 3]>>,
    /// With 0 at the bottom
    pub uvs: Rc<Vec<[f32; 2]>>,
    /// Linear
    pub colors: Rc<Vec<[f32; 4]>>,
    /// Which of the four, for three corners of each triangle
    pub corners: Vec<[u32; 4]>,
}

pub struct Strokes {
    pub shape: Shape,
    pub positions: Vec<f32>,
    /// Linear RGBA, or nothing
    pub colors: Vec<f32>,
}

/// Lists that many shapes may share
#[derive(Default)]
pub struct Lists {
    threes: HashMap<Id, Rc<Vec<[f32; 3]>>>,
    twos: HashMap<Id, Rc<Vec<[f32; 2]>>>,
    colors: HashMap<Id, Rc<Vec<[f32; 4]>>>,
}

impl Lists {
    fn threes(&mut self, tree: &Tree, id: Id, field: &str) -> Result<Rc<Vec<[f32; 3]>>, Failure> {
        if let Some(list) = self.threes.get(&id) {
            return Ok(list.clone());
        }
        let list = Rc::new(tree.items[id].groups(field)?);
        self.threes.insert(id, list.clone());
        Ok(list)
    }

    fn twos(&mut self, tree: &Tree, id: Id) -> Result<Rc<Vec<[f32; 2]>>, Failure> {
        if let Some(list) = self.twos.get(&id) {
            return Ok(list.clone());
        }
        let list = Rc::new(tree.items[id].groups("point")?);
        self.twos.insert(id, list.clone());
        Ok(list)
    }

    /// The colors of a geometry
    fn colors(&mut self, tree: &Tree, id: Id) -> Result<Rc<Vec<[f32; 4]>>, Failure> {
        let Some(node) = tree.child(id, &["Color", "ColorRGBA"]) else {
            return Ok(Rc::default());
        };
        if let Some(list) = self.colors.get(&node) {
            return Ok(list.clone());
        }
        let list = Rc::new(colors(&tree.items[node])?);
        self.colors.insert(node, list.clone());
        Ok(list)
    }
}

/// Which node the places of a geometry are in
pub fn coordinates(tree: &Tree, id: Id) -> Option<Id> {
    tree.child(id, &["Coordinate", "CoordinateDouble"])
}

/// The surface, if the geometry is one that is known here
pub fn solid(tree: &Tree, id: Id, lists: &mut Lists) -> Result<Option<Solid>, Failure> {
    let item = &tree.items[id];
    Ok(Some(match item.kind {
        "Box" => cuboid(item.some("size", [2.0; 3])?),
        "Sphere" => sphere(item.number("radius", 1.0)?),
        "Cylinder" => {
            let (r, h) = (item.number("radius", 1.0)?, item.number("height", 2.0)?);
            let lids = [item.flag("bottom", true), item.flag("top", true)];
            cone([r, r], h, item.flag("side", true), lids)
        }
        "Cone" => {
            let (r, h) = (
                item.number("bottomRadius", 1.0)?,
                item.number("height", 2.0)?,
            );
            let lids = [item.flag("bottom", true), false];
            cone([r, 0.0], h, item.flag("side", true), lids)
        }
        "Extrusion" => extrusion(item)?,
        "ElevationGrid" => {
            let (solid, runs) = grid(item)?;
            faces(tree, id, lists, solid, &runs)?
        }
        "IndexedFaceSet"
        | "IndexedTriangleSet"
        | "IndexedTriangleStripSet"
        | "IndexedTriangleFanSet"
        | "IndexedQuadSet"
        | "TriangleSet"
        | "TriangleStripSet"
        | "TriangleFanSet"
        | "QuadSet" => {
            let Some(coord) = coordinates(tree, id) else {
                return Ok(Some(Solid::default()));
            };
            let solid = Solid {
                positions: lists.threes(tree, coord, "point")?,
                ..Solid::default()
            };
            let runs = runs(item, solid.positions.len())?;
            faces(tree, id, lists, solid, &runs)?
        }
        _ => return Ok(None),
    }))
}

/// Vertices in the order of the file, and which of them belong together
struct Runs {
    corners: Vec<i32>,
    runs: Vec<Range<usize>>,
}

/// Between the numbers that are below 0
fn split(corners: &[i32]) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut start = 0;
    for end in 0..=corners.len() {
        if corners.get(end).is_none_or(|i| *i < 0) {
            if end > start {
                out.push(start..end);
            }
            start = end + 1;
        }
    }
    out
}

fn counted(counts: &[i32], length: usize) -> Vec<Range<usize>> {
    let mut start = 0;
    let runs = counts.iter().map(|n| {
        let run = start..length.min(start + usize::try_from(*n).unwrap_or(0));
        start = run.end;
        run
    });
    runs.collect()
}

fn every(n: usize, length: usize) -> Vec<Range<usize>> {
    (0..length / n).map(|i| i * n..(i + 1) * n).collect()
}

fn runs(item: &Item, vertices: usize) -> Result<Runs, Failure> {
    let in_order = || (0..vertices as i32).collect::<Vec<_>>();
    let (corners, count) = match item.kind {
        "IndexedFaceSet" => (item.list("coordIndex")?, None),
        "TriangleSet" | "QuadSet" => (in_order(), None),
        "TriangleStripSet" => (in_order(), Some("stripCount")),
        "TriangleFanSet" => (in_order(), Some("fanCount")),
        _ => (item.list("index")?, None),
    };
    let runs = match (item.kind, count) {
        (_, Some(field)) => counted(&item.list(field)?, corners.len()),
        ("TriangleSet" | "IndexedTriangleSet", _) => every(3, corners.len()),
        ("QuadSet" | "IndexedQuadSet", _) => every(4, corners.len()),
        _ => split(&corners),
    };
    Ok(Runs { corners, runs })
}

/// How the corners find one of the things they can have
struct Per {
    vertex: bool,
    index: Vec<i32>,
    length: usize,
}

impl Per {
    fn at(&self, face: usize, corner: usize, vertex: u32) -> u32 {
        let own = if self.vertex { corner } else { face };
        let i = if self.index.is_empty() {
            Some(if self.vertex { vertex as usize } else { face })
        } else {
            self.index.get(own).and_then(|i| usize::try_from(*i).ok())
        };
        i.filter(|i| *i < self.length).map_or(NONE, |i| i as u32)
    }
}

/// Cuts the runs into triangles, and gives their corners what the nodes in the geometry have.
fn faces(
    tree: &Tree,
    id: Id,
    lists: &mut Lists,
    mut out: Solid,
    Runs { corners, runs }: &Runs,
) -> Result<Solid, Failure> {
    let item = &tree.items[id];
    let kind = item.kind;
    if let Some(n) = tree.child(id, &["Normal"]) {
        out.normals = lists.threes(tree, n, "vector")?;
    }
    let uv = tree.child(id, &["TextureCoordinate", "MultiTextureCoordinate"]);
    let first = uv.and_then(|n| tree.child(n, &["TextureCoordinate"]));
    if let Some(n) = first.or(uv) {
        out.uvs = lists.twos(tree, n)?;
    }
    out.colors = lists.colors(tree, id)?;
    let per = |vertex: &str, index: &str, length: usize| -> Result<Per, Failure> {
        Ok(Per {
            vertex: item.flag(vertex, true),
            index: item.list(index)?,
            length,
        })
    };
    let normal = per("normalPerVertex", "normalIndex", out.normals.len())?;
    let uv = per("", "texCoordIndex", out.uvs.len())?;
    let color = per("colorPerVertex", "colorIndex", out.colors.len())?;

    let lost = Failure::broken(format!(
        "a face of a {kind} has a vertex that does not exist"
    ));
    let vertex = |corner: usize| {
        let i = u32::try_from(corners[corner]).ok();
        let i = i.filter(|i| (*i as usize) < out.positions.len());
        i.ok_or_else(|| lost.clone())
    };
    // Each of them is a corner of up to three triangles.
    room(corners.len(), 150)?;
    let turned = !item.flag("ccw", true);
    let mut triangles = vec![];
    let (mut places, mut cut) = (vec![], vec![]);
    for (face, run) in runs.iter().enumerate() {
        triangles.clear();
        let count = run.len().saturating_sub(2);
        if kind.contains("Strip") {
            let one = |i: usize| [i, i + 1 + i % 2, i + 2 - i % 2];
            triangles.extend((0..count).map(one));
        } else if kind.contains("Fan") || count == 1 {
            triangles.extend((0..count).map(|i| [0, i + 1, i + 2]));
        } else if count > 1 {
            places.clear();
            for corner in run.clone() {
                places.push(out.positions[vertex(corner)? as usize]);
            }
            let all: Vec<u32> = (0..run.len() as u32).collect();
            cut.clear();
            poly::triangulate(&places, &all, &mut cut);
            let three = cut.as_chunks::<3>().0.iter();
            triangles.extend(three.map(|t| t.map(|i| i as usize)));
        }
        for t in &mut triangles {
            if turned {
                t.swap(1, 2);
            }
            for i in t {
                let corner = run.start + *i;
                let v = vertex(corner)?;
                out.corners.push([
                    v,
                    normal.at(face, corner, v),
                    uv.at(face, corner, v),
                    color.at(face, corner, v),
                ]);
            }
        }
    }
    let crease = match kind {
        _ if !normal.vertex || normal.length > 0 => 0.0,
        "IndexedFaceSet" | "ElevationGrid" => item.number("creaseAngle", 0.0)?,
        // Their triangles share nothing.
        "TriangleSet" | "QuadSet" => 0.0,
        _ => PI,
    };
    out.smooth(crease);
    Ok(out)
}

fn colors(item: &Item) -> Result<Vec<[f32; 4]>, Failure> {
    let all: Vec<[f32; 4]> = if item.kind == "Color" {
        let all = item.groups("color")?;
        all.iter().map(|[r, g, b]| [*r, *g, *b, 1.0]).collect()
    } else {
        item.groups("color")?
    };
    let linear = |c: f32| to_linear(c.clamp(0.0, 1.0));
    let all = all.into_iter();
    Ok(all
        .map(|[r, g, b, a]| [linear(r), linear(g), linear(b), a.clamp(0.0, 1.0)])
        .collect())
}

/// Lines and points, if the geometry is that
pub fn strokes(tree: &Tree, id: Id, lists: &mut Lists) -> Result<Option<Strokes>, Failure> {
    let item = &tree.items[id];
    let points = item.kind == "PointSet";
    if !points && !["IndexedLineSet", "LineSet"].contains(&item.kind) {
        return Ok(None);
    }
    let mut out = Strokes {
        shape: if points { Shape::Points } else { Shape::Lines },
        positions: vec![],
        colors: vec![],
    };
    let Some(coord) = coordinates(tree, id) else {
        return Ok(Some(out));
    };
    let positions = lists.threes(tree, coord, "point")?;
    let colors = lists.colors(tree, id)?;
    let mut add = |vertex: usize, color: Option<usize>| -> Result<(), Failure> {
        let lost = || Failure::broken("a line has a vertex that does not exist");
        out.positions
            .extend(positions.get(vertex).ok_or_else(lost)?);
        if !colors.is_empty() {
            let color = color.and_then(|i| colors.get(i)).copied();
            out.colors.extend(color.unwrap_or([1.0; 4]));
        }
        Ok(())
    };
    if points {
        for i in 0..positions.len() {
            add(i, Some(i))?;
        }
        return Ok(Some(out));
    }
    let (corners, runs) = if item.kind == "LineSet" {
        let counts = item.list("vertexCount")?;
        let runs = counted(&counts, positions.len());
        ((0..positions.len() as i32).collect(), runs)
    } else {
        let corners: Vec<i32> = item.list("coordIndex")?;
        let runs = split(&corners);
        (corners, runs)
    };
    let color = Per {
        vertex: item.flag("colorPerVertex", true),
        index: item.list("colorIndex")?,
        length: colors.len(),
    };
    // Each is the end of two lines, with a place and a color.
    room(corners.len(), 100)?;
    for (line, run) in runs.into_iter().enumerate() {
        for i in run.start + 1..run.end {
            for corner in [i - 1, i] {
                let v = corners[corner] as u32;
                add(v as usize, Some(color.at(line, corner, v) as usize))?;
            }
        }
    }
    Ok(Some(out))
}

impl Solid {
    /// Gives the corners normals, for faces that meet at less than `crease`. Flat ones need none.
    fn smooth(&mut self, crease: f32) {
        if crease <= 0.0 {
            return;
        }
        let corners = self.corners.as_chunks::<3>().0;
        let triangles: Vec<[u32; 3]> = corners.iter().map(|t| t.map(|c| c[0])).collect();
        // A bit more, for faces that meet at just that
        let least = crease.min(PI).cos() - 1e-4;
        let normals = smooth(&self.positions, &triangles, |_, _, same| same >= least);
        self.normals = Rc::new(normals.into_flattened());
        for (i, c) in self.corners.iter_mut().enumerate() {
            c[1] = i as u32;
        }
    }

    /// For a surface with an image and no places on it: the longest side goes across the image,
    /// and the next one up.
    pub fn cover(&mut self) {
        if self.corners.iter().any(|c| c[2] != NONE) {
            return;
        }
        let used = self.corners.iter().map(|c| self.positions[c[0] as usize]);
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for p in used {
            min = min.min(p.into());
            max = max.max(p.into());
        }
        let size = (max - min).to_array();
        let mut axes = [0, 1, 2];
        axes.sort_by(|a, b| size[*b].total_cmp(&size[*a]));
        let [s, t, _] = axes;
        let long = if size[s] > 0.0 { size[s] } else { 1.0 };
        let place = |p: &[f32; 3]| [(p[s] - min[s]) / long, (p[t] - min[t]) / long];
        self.uvs = Rc::new(self.positions.iter().map(place).collect());
        for c in &mut self.corners {
            c[2] = c[0];
        }
    }
}

/// For shapes made here, which have everything for every vertex
#[derive(Default)]
struct Made {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    corners: Vec<[u32; 4]>,
}

impl Made {
    fn vertex(&mut self, position: Vec3, normal: Vec3, uv: [f32; 2]) {
        self.positions.push(position.into());
        self.normals.push(normal.normalize_or_zero().into());
        self.uvs.push(uv);
    }

    fn triangle(&mut self, corners: [u32; 3]) {
        self.corners.extend(corners.map(|i| [i, i, i, NONE]));
    }

    /// Between two rows of vertices, of which the second is above the first
    fn between(&mut self, low: u32, high: u32, count: u32) {
        for i in 0..count - 1 {
            self.triangle([low + i, low + i + 1, high + i + 1]);
            self.triangle([low + i, high + i + 1, high + i]);
        }
    }

    fn done(self) -> Solid {
        Solid {
            positions: Rc::new(self.positions),
            normals: Rc::new(self.normals),
            uvs: Rc::new(self.uvs),
            colors: Rc::default(),
            corners: self.corners,
        }
    }
}

fn cuboid(size: [f32; 3]) -> Solid {
    let mut out = Made::default();
    // Where each side looks to, and what is right and up on its image
    for (to, right, up) in [
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
    ] {
        let first = out.positions.len() as u32;
        for [u, v] in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
            let place = to + right * (2.0 * u - 1.0) + up * (2.0 * v - 1.0);
            out.vertex(place * Vec3::from(size) / 2.0, to, [u, v]);
        }
        out.triangle([first, first + 1, first + 2]);
        out.triangle([first, first + 2, first + 3]);
    }
    out.done()
}

/// Around Y from the back over the left side, as images are put around things
fn around(i: u32) -> Vec3 {
    let (sin, cos) = (TAU * i as f32 / SIDES as f32).sin_cos();
    Vec3::new(-sin, 0.0, -cos)
}

fn sphere(radius: f32) -> Solid {
    let mut out = Made::default();
    let rows = SIDES / 2;
    for row in 0..=rows {
        let v = row as f32 / rows as f32;
        let (sin, cos) = (PI * v).sin_cos();
        for i in 0..=SIDES {
            let to = around(i) * sin - Vec3::Y * cos;
            out.vertex(to * radius, to, [i as f32 / SIDES as f32, v]);
        }
        if row > 0 {
            let row = row * (SIDES + 1);
            out.between(row - SIDES - 1, row, SIDES + 1);
        }
    }
    out.done()
}

/// A cylinder or a cone, with the radius at the bottom and at the top
fn cone([low, high]: [f32; 2], height: f32, side: bool, lids: [bool; 2]) -> Solid {
    let mut out = Made::default();
    if side {
        for (y, radius) in [(-0.5, low), (0.5, high)] {
            for i in 0..=SIDES {
                let to = around(i);
                let normal = to * height + Vec3::Y * (low - high);
                let place = to * radius + Vec3::Y * y * height;
                out.vertex(place, normal, [i as f32 / SIDES as f32, y + 0.5]);
            }
        }
        out.between(0, SIDES + 1, SIDES + 1);
    }
    for (lid, radius, up) in [(lids[0], low, -1.0), (lids[1], high, 1.0)] {
        if !lid {
            continue;
        }
        let first = out.positions.len() as u32;
        for i in 0..SIDES {
            let to = around(i);
            let place = to * radius + Vec3::Y * up * height / 2.0;
            out.vertex(
                place,
                Vec3::Y * up,
                [0.5 + to.x / 2.0, 0.5 - up * to.z / 2.0],
            );
        }
        for i in 2..SIDES {
            let [b, c] = if up > 0.0 { [i - 1, i] } else { [i, i - 1] };
            out.triangle([first, first + b, first + c]);
        }
    }
    out.done()
}

/// Heights above a field
fn grid(item: &Item) -> Result<(Solid, Runs), Failure> {
    let size = |field: &str| -> Result<usize, Failure> {
        let n = item.list::<i32>(field)?.first().copied().unwrap_or(0);
        Ok(usize::try_from(n).unwrap_or(0))
    };
    let (across, deep) = (size("xDimension")?, size("zDimension")?);
    let heights = item.numbers("height")?;
    if across.checked_mul(deep) != Some(heights.len()) {
        return Err(Failure::broken(
            "an ElevationGrid has another number of heights than it says",
        ));
    }
    let (dx, dz) = (item.number("xSpacing", 1.0)?, item.number("zSpacing", 1.0)?);
    let mut runs = Runs {
        corners: vec![],
        runs: vec![],
    };
    if across < 2 || deep < 2 {
        return Ok((Solid::default(), runs));
    }
    let (mut positions, mut uvs) = (vec![], vec![]);
    for (i, y) in heights.iter().enumerate() {
        let (x, z) = ((i % across) as f32, (i / across) as f32);
        positions.push([x * dx, *y, z * dz]);
        uvs.push([x / (across - 1) as f32, z / (deep - 1) as f32]);
    }
    for z in 0..deep - 1 {
        for x in 0..across - 1 {
            let i = (z * across + x) as i32;
            let next = i + across as i32;
            runs.corners.extend([i, next, next + 1, i + 1]);
        }
    }
    runs.runs = every(4, runs.corners.len());
    let solid = Solid {
        positions: Rc::new(positions),
        uvs: Rc::new(uvs),
        ..Solid::default()
    };
    Ok((solid, runs))
}

/// An outline that is pulled along a line
fn extrusion(item: &Item) -> Result<Solid, Failure> {
    let or = |list: Vec<[f32; 2]>, other: &[[f32; 2]]| {
        if list.is_empty() {
            other.to_vec()
        } else {
            list
        }
    };
    let square = [
        [1.0, 1.0],
        [1.0, -1.0],
        [-1.0, -1.0],
        [-1.0, 1.0],
        [1.0, 1.0],
    ];
    let outline = or(item.groups("crossSection")?, &square);
    let outline: Vec<Vec2> = outline.into_iter().map(Vec2::from).collect();
    let scales = or(item.groups("scale")?, &[[1.0, 1.0]]);
    let mut spine: Vec<Vec3> = (item.groups::<3>("spine")?.into_iter())
        .map(Vec3::from)
        .collect();
    if spine.is_empty() {
        spine = vec![Vec3::ZERO, Vec3::Y];
    }
    let turns: Vec<Quat> = (item.groups("orientation")?.into_iter())
        .map(turn)
        .collect();
    let (n, rows) = (outline.len(), spine.len());
    if n < 2 || rows < 2 {
        return Ok(Solid::default());
    }
    if n.saturating_mul(rows).saturating_mul(6) > most(MOST, 100) {
        return Err(Failure::too_large("an Extrusion has too many faces"));
    }
    let frames = frames(&spine);
    let mut positions: Vec<[f32; 3]> = vec![];
    for (i, (place, frame)) in spine.iter().zip(&frames).enumerate() {
        // The last one goes on.
        let scale = Vec2::from(scales[i.min(scales.len() - 1)]);
        let turn = turns.get(i.min(turns.len().saturating_sub(1)));
        for p in &outline {
            let p = *p * scale;
            let p = turn.copied().unwrap_or_default() * Vec3::new(p.x, 0.0, p.y);
            positions.push((*place + *frame * p).into());
        }
    }
    let across = lengths(&outline, |a, b| a.distance(b));
    let up = lengths(&spine, |a, b| a.distance(b));
    let mut uvs: Vec<[f32; 2]> = up
        .iter()
        .flat_map(|v| across.iter().map(|u| [*u, *v]))
        .collect();
    let mut corners = vec![];
    let mut add = |t: [u32; 3]| corners.extend(t.map(|i| [i, NONE, i, NONE]));
    for row in 0..rows - 1 {
        for i in 0..n - 1 {
            let (a, b) = ((row * n + i) as u32, ((row + 1) * n + i) as u32);
            add([a, a + 1, b + 1]);
            add([a, b + 1, b]);
        }
    }
    // The lids, whose outline does not name its first corner twice
    let closed = outline[0] == outline[n - 1];
    let edge = if closed { n - 1 } else { n };
    let min = outline.iter().fold(Vec2::INFINITY, |a, b| a.min(*b));
    let max = outline.iter().fold(Vec2::NEG_INFINITY, |a, b| a.max(*b));
    let long = (max - min).max_element();
    let long = if long > 0.0 { long } else { 1.0 };
    for (field, row) in [("beginCap", 0), ("endCap", rows - 1)] {
        if !item.flag(field, true) || edge < 3 {
            continue;
        }
        let first = positions.len() as u32;
        positions.extend_from_within(row * n..row * n + edge);
        let up = if row == 0 { 1.0 } else { -1.0 };
        for p in &outline[..edge] {
            let p = (*p - min) / long;
            uvs.push([p.x, if up > 0.0 { p.y } else { 1.0 - p.y }]);
        }
        let mut all: Vec<u32> = (first..first + edge as u32).collect();
        if row == 0 {
            all.reverse();
        }
        let mut cut = vec![];
        poly::triangulate(&positions, &all, &mut cut);
        cut.as_chunks::<3>().0.iter().for_each(|t| add(*t));
    }
    if !item.flag("ccw", true) {
        corners
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|t| t.swap(1, 2));
    }
    let mut out = Solid {
        positions: Rc::new(positions),
        uvs: Rc::new(uvs),
        corners,
        ..Solid::default()
    };
    out.smooth(item.number("creaseAngle", 0.0)?);
    Ok(out)
}

/// How far along the line every point is, from 0 to 1
fn lengths<T: Copy>(line: &[T], distance: impl Fn(T, T) -> f32) -> Vec<f32> {
    let mut sum = 0.0;
    let mut out = vec![0.0];
    for pair in line.windows(2) {
        sum += distance(pair[0], pair[1]);
        out.push(sum);
    }
    if sum > 0.0 {
        out.iter_mut().for_each(|v| *v /= sum);
    }
    out
}

/// How the outline lies at every point of the spine: Y goes along it, and Z is to the side that it
/// bends to.
fn frames(spine: &[Vec3]) -> Vec<Mat3> {
    let n = spine.len();
    let closed = n > 2 && spine[0] == spine[n - 1];
    let beside = |i: usize| match i {
        0 if closed => (spine[n - 2], spine[1]),
        0 => (spine[0], spine[1]),
        i if i == n - 1 && closed => (spine[n - 2], spine[1]),
        i if i == n - 1 => (spine[n - 2], spine[i]),
        i => (spine[i - 1], spine[i + 1]),
    };
    let along: Vec<Vec3> = (0..n)
        .map(|i| (beside(i).1 - beside(i).0).normalize_or_zero())
        .collect();
    let bend = |i: usize| {
        let (before, after) = beside(i);
        let side = (after - spine[i]).normalize_or_zero();
        let other = (before - spine[i]).normalize_or_zero();
        let z = side.cross(other);
        (z.length() > 1e-4).then(|| z.normalize())
    };
    let bends: Vec<Option<Vec3>> = (0..n).map(bend).collect();
    let Some(mut z) = bends.iter().flatten().next().copied() else {
        // It is straight, so the outline is only tipped over.
        let to = along.iter().find(|a| **a != Vec3::ZERO);
        let tip = to.map_or(Quat::IDENTITY, |to| Quat::from_rotation_arc(Vec3::Y, *to));
        return vec![Mat3::from_quat(tip); n];
    };
    let mut y = Vec3::Y;
    let frames = along.iter().zip(&bends).map(|(along, bend)| {
        if let Some(own) = bend {
            z = if own.dot(z) < 0.0 { -*own } else { *own };
        }
        if *along != Vec3::ZERO {
            y = *along;
        }
        let x = y.cross(z).normalize_or_zero();
        Mat3::from_cols(x, y, x.cross(y))
    });
    frames.collect()
}

/// An axis and how far to turn around it
pub fn turn([x, y, z, angle]: [f32; 4]) -> Quat {
    match Vec3::new(x, y, z).try_normalize() {
        Some(axis) => Quat::from_axis_angle(axis, angle),
        None => Quat::IDENTITY,
    }
}
