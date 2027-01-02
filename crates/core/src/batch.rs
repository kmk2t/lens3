//! Draws many parts in one call. What a browser does for every call takes far longer than what the GPU
//! does for a small part, so a machine of 8,000 parts was slow because of their number, and not
//! because of their triangles.
//!
//! Small shapes with the same material become one shape, and a shape in many places is drawn with
//! all of them at once. Where a part is comes from the texture with the joints. Those that are
//! hidden, painted, or turned inside out are nothing in there, and are drawn on their own.

use crate::scene::{around, corners};
use crate::*;
use std::mem::take;

/// Shapes with more corners are worth a call of their own.
const SMALL: usize = 1 << 16;
const MOST_CORNERS: usize = 1 << 22;
/// Numbers that go to the GPU at once
const PIECE: usize = 1 << 18;

pub(crate) struct Batch {
    /// The shape that stands for all of them
    mesh: usize,
    /// Places in `instances`, in order
    parts: Vec<usize>,
}

fn attributes(g: &Geometry) -> [(u32, i32, &[f32]); 7] {
    [
        // The first two are the ones that morph targets change.
        (0, 3, &g.positions),
        (1, 3, &g.normals),
        (2, 2, &g.uvs),
        (3, 4, &g.colors),
        (4, 4, &g.joints),
        (5, 4, &g.weights),
        (6, 2, &g.uvs1),
    ]
}

/// The attribute with the numbers of the parts. They have no joints.
const PART_AT: u32 = 4;

/// Makes what is bound now an attribute of the vertex array that is bound.
unsafe fn attribute(gl: &Gl, at: u32, n: i32) {
    unsafe {
        gl.enable_vertex_attrib_array(at);
        gl.vertex_attrib_pointer_f32(at, n, glow::FLOAT, false, 0, 0);
    }
}

unsafe fn filled<T: array::Word>(gl: &Gl, target: u32, data: &[T]) -> Res<Buffer> {
    unsafe {
        let b = gl.create_buffer()?;
        gl.bind_buffer(target, Some(b));
        gl.buffer_data_u8_slice(target, bytes(data), glow::STATIC_DRAW);
        Ok(b)
    }
}

/// A vertex array with the numbers of each attribute that has some. It stays bound.
pub(crate) fn upload(gl: &Gl, all: &[(u32, i32, &[f32])]) -> Res<(Vao, Vec<Buffer>)> {
    unsafe {
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));
        let mut buffers = vec![];
        for (at, n, data) in all.iter().filter(|a| !a.2.is_empty()) {
            buffers.push(filled(gl, glow::ARRAY_BUFFER, data)?);
            attribute(gl, *at, *n);
        }
        Ok((vao, buffers))
    }
}

/// A buffer with `len` numbers, which `add` gives as bytes for one part after the other.
unsafe fn joined(
    gl: &Gl,
    target: u32,
    len: usize,
    parts: usize,
    add: &mut dyn FnMut(usize, &mut Vec<u8>),
) -> Res<Buffer> {
    unsafe {
        let b = gl.create_buffer()?;
        gl.bind_buffer(target, Some(b));
        gl.buffer_data_size(target, len as i32 * 4, glow::STATIC_DRAW);
        let (mut some, mut at) = (Vec::with_capacity(len.min(PIECE) * 4), 0);
        for part in 0..parts {
            add(part, &mut some);
            if some.len() >= PIECE * 4 || part + 1 == parts {
                gl.buffer_sub_data_u8_slice(target, at, &some);
                at += some.len() as i32;
                some.clear();
            }
        }
        Ok(b)
    }
}

type Box3 = (Vec3, Vec3);

/// What is drawn so far and where, to find out what a part would pass when it is drawn earlier than
/// the file says. Of two surfaces in the same place, the one that comes later is seen, and that has to
/// stay so.
struct Passed {
    low: Vec3,
    /// Cells per unit
    scale: Vec3,
    side: usize,
    /// For each cell, the newest of `all` in it
    newest: Vec<usize>,
    /// The box, when it is drawn, and the one before it in the same cell
    all: Vec<(Box3, usize, usize)>,
    large: Vec<(Box3, usize)>,
    /// Smaller than this is nothing.
    tiny: f32,
    /// How many boxes are still looked at. After that, no part passes another one.
    left: usize,
}

impl Passed {
    fn new((low, high): Box3, parts: usize) -> Passed {
        let side = ((parts as f32 * 4.0).cbrt() as usize).clamp(1, 64);
        let size = high - low;
        Passed {
            low,
            scale: side as f32 / size.max(Vec3::splat(f32::MIN_POSITIVE)),
            side,
            newest: vec![usize::MAX; side * side * side],
            all: vec![],
            large: vec![],
            tiny: size.max_element() * 1e-6,
            left: parts.saturating_mul(200),
        }
    }

    /// The cells that a box is in, or nothing when these are many
    fn cells(&self, (low, high): Box3) -> Option<impl Iterator<Item = usize> + use<>> {
        let side = self.side;
        let cell = |p: Vec3| {
            let c = ((p - self.low) * self.scale).clamp(Vec3::ZERO, Vec3::splat(side as f32 - 1.0));
            c.to_array().map(|v| v as usize)
        };
        let room = Vec3::splat(self.tiny);
        let ([a, b, c], [d, e, f]) = (cell(low - room), cell(high + room));
        let count = (d + 1 - a) * (e + 1 - b) * (f + 1 - c);
        let all = (a..=d).flat_map(move |x| {
            (b..=e).flat_map(move |y| (c..=f).map(move |z| (x * side + y) * side + z))
        });
        (count <= 64).then_some(all)
    }

    /// Whether something that is drawn after `when` could share a surface with this
    fn any(&mut self, own: Box3, when: usize) -> bool {
        let tiny = self.tiny;
        let touches = |other: &Box3| {
            let d = own.1.min(other.1) - own.0.max(other.0);
            d.min_element() >= -tiny && d.cmpgt(Vec3::splat(tiny)).bitmask().count_ones() > 1
        };
        let Some(cells) = self.cells(own) else {
            return true;
        };
        for cell in cells {
            let mut at = self.newest[cell];
            while let Some((other, then, before)) = self.all.get(at) {
                self.left = self.left.saturating_sub(1);
                if self.left == 0 || *then > when && touches(other) {
                    return true;
                }
                at = *before;
            }
        }
        self.left = self.left.saturating_sub(self.large.len());
        self.left == 0 || (self.large.iter()).any(|(other, then)| *then > when && touches(other))
    }

    fn add(&mut self, own: Box3, when: usize) {
        match self.cells(own) {
            Some(cells) => {
                for cell in cells {
                    self.all.push((own, when, self.newest[cell]));
                    self.newest[cell] = self.all.len() - 1;
                }
            }
            None => self.large.push((own, when)),
        }
    }
}

impl Viewer {
    /// Sends the shapes to the GPU, and finds out which ones are drawn together.
    pub(crate) fn send_shapes(&mut self, scene: &mut Scene) -> Res<()> {
        let most = unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) } as usize;
        let places = most * JOINTS_WIDTH / 4;
        let count = self.meshes.len();
        let mut uses = vec![0; count];
        self.instances.iter().for_each(|i| uses[i.mesh] += 1);
        // For each shape and then for each material, the newest of its groups. Each group has what
        // all of its parts have, how many corners they have, and the group before it.
        let mut newest = vec![usize::MAX; count + scene.materials.len() + 1];
        let (mut groups, mut about): (Vec<Vec<usize>>, Vec<_>) = (vec![], vec![]);
        let mut alone = vec![];
        let mut passed = Passed::new(self.bounds, self.instances.len());
        // Nothing that comes later is drawn before this one.
        let mut wall = 0;
        for (k, i) in self.instances.iter().enumerate() {
            let (m, g) = (&self.meshes[i.mesh], &scene.primitives[i.mesh].geometry);
            // These are drawn after all others anyway.
            if m.flags & (BLEND | GLASS) != 0 || m.count == 0 {
                continue;
            }
            let own = around(corners(m.extent, self.pose.world[i.node]));
            if m.flags & SKIN != 0 || !g.targets.is_empty() || !(own.1 - own.0).is_finite() {
                wall = k;
                continue;
            }
            let size = m.points.max(m.count as usize);
            let again = uses[i.mesh] > 1;
            let able =
                m.mode == Mode::Triangles && self.skin_joints + self.instances.len() <= places;
            if !able || !again && size > SMALL {
                if able {
                    alone.push(k);
                }
                passed.add(own, k);
                continue;
            }
            let place = own;
            let mut has = (self.pose.world[i.node].determinant() < 0.0) as u32;
            for (_, _, data) in attributes(g) {
                has = has * 2 + !data.is_empty() as u32;
            }
            let (own, size) = if again {
                (i.mesh, 0)
            } else {
                (count + m.look.map_or(0, |l| l + 1), size)
            };
            let mut at = newest[own];
            while let Some((flags, had, corners, before)) = about.get_mut(at) {
                if (*flags, *had) != (m.flags, has) {
                    at = *before;
                    continue;
                }
                // Those before it are drawn even earlier.
                let when = groups[at][0];
                if *corners + size <= MOST_CORNERS && when >= wall && !passed.any(place, when) {
                    *corners += size;
                    groups[at].push(k);
                    passed.add(place, when);
                } else {
                    at = usize::MAX;
                }
                break;
            }
            if at == usize::MAX {
                about.push((m.flags, has, size, newest[own]));
                newest[own] = groups.len();
                groups.push(vec![k]);
                passed.add(place, k);
            }
        }
        let mut copies = vec![];
        groups.retain_mut(|g| {
            if uses[self.instances[g[0]].mesh] > 1 {
                copies.push(take(g));
            } else if let [one] = g[..] {
                alone.push(one);
            }
            g.len() > 1
        });
        for group in groups {
            self.join(scene, group)?;
        }
        for mesh in 0..count {
            let p = &mut scene.primitives[mesh];
            if self.meshes[mesh].vao.is_none() {
                self.upload(mesh, &p.geometry)?;
            }
            let g = take(&mut p.geometry);
            if !g.targets.is_empty() {
                self.meshes[mesh].moves = scene::Moves::new(&g);
                // On their own, so that they do not keep the whole file in memory
                p.geometry = Geometry {
                    positions: g.positions.into_vec().into(),
                    normals: g.normals.into_vec().into(),
                    ..Geometry::default()
                };
            }
        }
        for group in copies {
            self.repeat(group)?;
        }
        // Otherwise there would be two shaders to build for the same look.
        let built: Vec<u32> = (self.meshes[count..].iter())
            .map(|m| m.flags & !PART)
            .collect();
        for k in alone {
            if built.contains(&self.meshes[self.instances[k].mesh].flags) {
                self.repeat(vec![k])?;
            }
        }
        Ok(())
    }

    fn upload(&mut self, mesh: usize, g: &Geometry) -> Res<()> {
        let (gl, m) = (&self.gl, &mut self.meshes[mesh]);
        let all = attributes(g);
        let (vao, buffers) = upload(gl, &all)?;
        let there = all.iter().filter(|a| !a.2.is_empty());
        m.attributes = there.map(|a| (a.0, a.1)).collect();
        let of = |at: u32| {
            let found = m.attributes.iter().position(|a| a.0 == at);
            found.map(|i| buffers[i])
        };
        m.skin = of(4).zip(of(5));
        (m.vao, m.buffers) = (Some(vao), buffers);
        unsafe {
            if m.indexed {
                let b = filled(gl, glow::ELEMENT_ARRAY_BUFFER, &g.indices)?;
                m.buffers.push(b);
            }
            gl.bind_vertex_array(None);
        }
        Ok(())
    }

    fn join(&mut self, scene: &mut Scene, parts: Vec<usize>) -> Res<()> {
        let meshes: Vec<usize> = parts.iter().map(|k| self.instances[*k].mesh).collect();
        let shapes: Vec<Geometry> = meshes
            .iter()
            .map(|m| take(&mut scene.primitives[*m].geometry))
            .collect();
        let points: Vec<usize> = shapes.iter().map(|g| g.positions.len() / 3).collect();
        let (all_points, all_corners) = (points.iter().sum::<usize>(), {
            let corners = shapes.iter().map(Geometry::corners);
            corners.sum::<usize>()
        });
        let gl = &self.gl;
        let mut whole = self.meshes[meshes[0]].like();
        unsafe {
            whole.vao = Some(gl.create_vertex_array()?);
            gl.bind_vertex_array(whole.vao);
            for (a, (at, n, first)) in attributes(&shapes[0]).into_iter().enumerate() {
                if first.is_empty() {
                    continue;
                }
                let mut add = |i: usize, to: &mut Vec<u8>| {
                    to.extend_from_slice(bytes(attributes(&shapes[i])[a].2));
                };
                let len = all_points * n as usize;
                let b = joined(gl, glow::ARRAY_BUFFER, len, parts.len(), &mut add)?;
                whole.buffers.push(b);
                attribute(gl, at, n);
            }
            let mut numbers: Vec<f32> = vec![];
            let mut number = |i: usize, to: &mut Vec<u8>| {
                numbers.clear();
                numbers.resize(points[i], i as f32);
                to.extend_from_slice(bytes(&numbers));
            };
            let len = parts.len();
            let b = joined(gl, glow::ARRAY_BUFFER, all_points, len, &mut number)?;
            whole.buffers.push(b);
            attribute(gl, PART_AT, 1);
            let (mut base, mut own) = (0, vec![]);
            let mut add = |i: usize, to: &mut Vec<u8>| {
                let g = &shapes[i];
                own.clear();
                if g.indices.is_empty() {
                    own.extend(base..base + points[i] as u32);
                } else {
                    own.extend(g.indices.iter().map(|k| k + base));
                }
                to.extend_from_slice(bytes(&own));
                base += points[i] as u32;
            };
            let b = joined(gl, glow::ELEMENT_ARRAY_BUFFER, all_corners, len, &mut add)?;
            whole.buffers.push(b);
            gl.bind_vertex_array(None);
        }
        let (mut point, mut corner) = (0, 0);
        for (mesh, points) in meshes.iter().zip(&points) {
            let m = &mut self.meshes[*mesh];
            m.vao = whole.vao;
            m.indexed = true;
            m.part_of = Some(whole.buffers[0]);
            m.first_point = point;
            m.start = corner * 4;
            point += *points;
            corner += m.count;
        }
        whole.indexed = true;
        whole.count = all_corners as i32;
        self.add_batch(whole, parts);
        Ok(())
    }

    fn repeat(&mut self, parts: Vec<usize>) -> Res<()> {
        let gl = &self.gl;
        let m = &self.meshes[self.instances[parts[0]].mesh];
        let mut whole = m.like();
        unsafe {
            whole.vao = Some(gl.create_vertex_array()?);
            gl.bind_vertex_array(whole.vao);
            let mut buffers = m.buffers.iter();
            for ((at, n), b) in m.attributes.iter().zip(&mut buffers) {
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(*b));
                attribute(gl, *at, *n);
            }
            let numbers: Vec<f32> = (0..parts.len()).map(|i| i as f32).collect();
            whole.buffers = vec![filled(gl, glow::ARRAY_BUFFER, &numbers)?];
            attribute(gl, PART_AT, 1);
            gl.vertex_attrib_divisor(PART_AT, 1);
            if let Some(indices) = buffers.next() {
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(*indices));
            }
            gl.bind_vertex_array(None);
        }
        whole.copies = parts.len() as i32;
        self.add_batch(whole, parts);
        Ok(())
    }

    fn add_batch(&mut self, mut whole: Mesh, parts: Vec<usize>) {
        whole.flags |= PART;
        for k in &parts {
            self.instances[*k].batch = Some(self.batches.len());
        }
        let mesh = self.meshes.len();
        self.meshes.push(whole);
        self.batches.push(Batch { mesh, parts });
    }

    /// Finds out what is drawn on its own, and tells the GPU where all parts are. This comes before
    /// everything that draws.
    pub(crate) fn settle(&mut self) -> Res<()> {
        if !take(&mut self.unsettled) {
            return Ok(());
        }
        self.joints.truncate(self.skin_joints);
        let back = Mat4::from_translation(-self.middle());
        let mut wholes = vec![];
        let mut alone = vec![true; self.instances.len()];
        for b in &self.batches {
            let first = self.joints.len();
            let inside_out = |k: &usize| {
                let node = self.instances[*k].node;
                self.pose.world[node].determinant() < 0.0
            };
            let mirrored = b.parts.iter().filter(|k| inside_out(k)).count() * 2 > b.parts.len();
            for k in &b.parts {
                let i = self.instances[*k];
                alone[*k] = i.hidden || i.paint.is_some() || inside_out(k) != mirrored;
                let place = if alone[*k] {
                    Mat4::ZERO
                } else {
                    back * self.pose.world[i.node]
                };
                self.joints.push(place);
            }
            let some = b.parts.iter().any(|k| !alone[*k]);
            wholes.push(some.then_some(Instance {
                mesh: b.mesh,
                node: 0,
                first_joint: Some(first),
                hidden: false,
                paint: None,
                batch: None,
                mirrored: Some(mirrored),
            }));
        }
        self.drawn.clear();
        for (i, alone) in self.instances.iter().zip(alone) {
            // All of them are drawn where the first one was.
            self.drawn.extend(i.batch.and_then(|b| wholes[b].take()));
            if alone && !i.hidden {
                self.drawn.push(*i);
            }
        }
        self.send_joints()
    }

    /// The places of the parts are seen from here. In a model that is far from its origin, they would
    /// not be exact.
    pub(crate) fn middle(&self) -> Vec3 {
        let middle = (self.bounds.0 + self.bounds.1) / 2.0;
        if middle.is_finite() {
            middle
        } else {
            Vec3::ZERO
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_passes_only_what_is_somewhere_else() {
        let cube = |x: f32, size: f32| (Vec3::new(x, 0.0, 0.0), Vec3::new(x + size, size, size));
        let mut passed = Passed::new((Vec3::ZERO, Vec3::splat(100.0)), 1000);
        passed.add(cube(0.0, 2.0), 5);
        // It is in more cells than are looked at.
        passed.add((Vec3::splat(50.0), Vec3::splat(100.0)), 7);
        assert!(passed.any(cube(1.0, 2.0), 4));
        assert!(!passed.any(cube(1.0, 2.0), 5), "it is not passed");
        assert!(passed.any(cube(2.0, 2.0), 4), "the sides touch");
        assert!(!passed.any(cube(3.0, 2.0), 4));
        let flat = (Vec3::new(0.0, 0.0, 2.0), Vec3::new(1.0, 1.0, 2.0));
        assert!(passed.any(flat, 4), "it lies on the cube");
        let edge = (Vec3::new(2.0, 2.0, 0.0), Vec3::new(4.0, 4.0, 2.0));
        assert!(!passed.any(edge, 4), "only an edge touches");
        let far = (Vec3::splat(60.0), Vec3::splat(61.0));
        assert!(passed.any(far, 6) && !passed.any(far, 7));
        passed.left = 1;
        assert!(passed.any(cube(3.0, 2.0), 4), "nobody has looked");
    }
}
