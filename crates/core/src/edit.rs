//! What an editor needs from the renderer: which part is under a point, a line around the chosen
//! parts, parts that are moved, hidden or painted, and how large they are. What an edit is, how it
//! is taken back and how it gets into a file is up to the page.

use crate::*;

/// How many pixels around a point count, on each axis: a thin part is hard to hit.
const SIDE: i32 = 5;

#[derive(Default)]
pub(crate) struct Marks {
    /// Nodes, in order
    chosen: Vec<usize>,
    color: Vec3,
    /// Of the line, in pixels
    width: u32,
    outline: Option<Program>,
    /// Has the shapes of the chosen parts, and nothing else
    mask: Option<Target>,
    pick: Option<Target>,
}

/// What a surface looks like instead of what its material says
#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub color: [f32; 4],
    pub metalness: f32,
    /// Like in the material, the glossiness for the older workflow
    pub roughness: f32,
    pub flags: u32,
}

/// What a shape is drawn for, other than to be seen
#[derive(Clone, Copy)]
pub(crate) enum Mark {
    /// A number, up to 24 bits
    Pick(u32),
    Outline,
    /// From the sun
    Shadow,
}

/// An image to draw into
struct Target {
    frame: <Gl as HasContext>::Framebuffer,
    texture: Texture,
    depth: <Gl as HasContext>::Renderbuffer,
    size: (i32, i32),
}

impl Target {
    fn new(gl: &Gl, size: (i32, i32)) -> Res<Target> {
        let (w, h) = size;
        unsafe {
            let t = Target {
                frame: gl.create_framebuffer()?,
                texture: gl.create_texture()?,
                depth: gl.create_renderbuffer()?,
                size,
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(t.texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, w, h);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(t.depth));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.frame));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(t.texture),
                0,
            );
            gl.framebuffer_renderbuffer(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::RENDERBUFFER,
                Some(t.depth),
            );
            Ok(t)
        }
    }

    /// Everything that is drawn after this goes here.
    fn begin(&self, gl: &Gl) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            gl.viewport(0, 0, self.size.0, self.size.1);
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
    }

    fn free(self, gl: &Gl) {
        unsafe {
            gl.delete_framebuffer(self.frame);
            gl.delete_texture(self.texture);
            gl.delete_renderbuffer(self.depth);
        }
    }
}

/// Whether every axis still points along one: the box of a shape is then the box of its corners.
fn is_straight(m: Mat4) -> bool {
    [m.x_axis, m.y_axis, m.z_axis].iter().all(|a| {
        let a = a.truncate().abs();
        a.element_sum() - a.max_element() <= a.max_element() * 1e-6
    })
}

fn in_order(nodes: &[u32]) -> Vec<usize> {
    let mut all: Vec<usize> = nodes.iter().map(|n| *n as usize).collect();
    all.sort_unstable();
    all
}

impl Viewer {
    /// Puts a matrix between a node and its parent. An animation of the node goes on inside it.
    pub fn set_move(&mut self, node: usize, m: Mat4) {
        if let Some(n) = self.scene.nodes.get_mut(node) {
            self.moves -= n.moved.is_some() as usize;
            n.moved = (m != Mat4::IDENTITY).then_some(m);
            self.moves += n.moved.is_some() as usize;
        }
    }

    pub(crate) fn has_moved(&self) -> bool {
        self.moves > 0
    }

    /// From where to where the camera sees. Moved parts can be anywhere, so then nothing in front
    /// of it is cut off.
    pub(crate) fn depths(&self) -> (f32, f32) {
        let c = self.camera;
        if !self.has_moved() {
            return (c.near, c.far);
        }
        let away = (c.eye - c.target).length();
        (c.near.min(away / 100.0), c.far.max(away * 20.0))
    }

    /// Draws a line around these nodes, `width` pixels wide. The color is sRGB.
    pub fn choose(&mut self, nodes: &[u32], color: Vec3, width: u32) {
        self.marks.chosen = in_order(nodes);
        self.marks.color = color;
        self.marks.width = width;
    }

    /// Leaves out these nodes, and shows all others.
    pub fn hide(&mut self, nodes: &[u32]) {
        self.shadow.stale = true;
        let nodes = in_order(nodes);
        for i in &mut self.instances {
            i.hidden = nodes.binary_search(&i.node).is_ok();
        }
    }

    /// Changes how a material looks on some nodes: red, green and blue (linear), opacity, metalness,
    /// roughness, and 0 to leave out the image with the color. NaN stands for what the file has.
    pub fn paint(&mut self, nodes: &[u32], material: Option<usize>, values: [f32; 7]) {
        self.shadow.stale = true;
        let nodes = in_order(nodes);
        let [r, g, b, opacity, metalness, roughness, image] = values;
        let or = |v: f32, own: f32| if v.is_nan() { own } else { v };
        for i in &mut self.instances {
            let other = self.scene.primitives[i.mesh].material != material;
            if other || nodes.binary_search(&i.node).is_err() {
                continue;
            }
            let m = &self.meshes[i.mesh];
            let k = &m.material;
            let mut flags = m.flags;
            // Alpha means something else, or nothing, in a material that is not see-through.
            let alpha = if opacity < 1.0 {
                flags = flags & !MASK | BLEND;
                opacity
            } else if k.alpha == Alpha::Blend {
                or(opacity, k.color[3])
            } else {
                k.color[3]
            };
            let metalness = or(metalness, k.metalness);
            if k.specular.is_none() && flags & UNLIT == 0 {
                flags &= !METAL;
                let mirrors = metalness > 0.0 || k.f0() > 0.04;
                flags |= if mirrors { METAL } else { 0 };
            }
            if image == 0.0 {
                flags &= !MAP;
            }
            let shine = if k.specular.is_some() {
                1.0 - roughness
            } else {
                roughness
            };
            i.paint = Some(Paint {
                color: [
                    or(r, k.color[0]),
                    or(g, k.color[1]),
                    or(b, k.color[2]),
                    alpha,
                ],
                metalness,
                roughness: or(shine, k.roughness),
                flags,
            });
        }
    }

    pub(crate) fn bind_joints(&self) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + JOINTS_UNIT);
            self.gl.bind_texture(glow::TEXTURE_2D, self.joints_texture);
            self.gl.active_texture(glow::TEXTURE0);
        }
    }

    /// Draws one shape in the color of a number, or for a shadow only its depth.
    pub(crate) fn mark(&mut self, i: Instance, mark: Mark, view: Mat4, proj: Mat4) -> Res<()> {
        let all = self.flags(i);
        // What is more than half see-through throws no shadow.
        let faint = matches!(mark, Mark::Shadow) && all & BLEND != 0;
        // What is cut out of a surface is not there. The rest of the material does not matter.
        let cut = if all & MASK != 0 || faint {
            MASK | all & (MAP | COLORS | PLACED)
        } else {
            0
        };
        let s = self.shader(all & SKIN | cut | ID)?;
        self.morph(i);
        let place = view * self.place_of(i);
        let mv = if i.first_joint.is_some() { view } else { place };
        let (gl, s, m) = (&self.gl, &self.shaders[s], &self.meshes[i.mesh]);
        unsafe {
            gl.use_program(Some(s.program));
            gl.uniform_matrix_4_f32_slice(s.proj.as_ref(), false, proj.as_ref());
            gl.uniform_matrix_4_f32_slice(s.model_view.as_ref(), false, mv.as_ref());
            let id = match mark {
                Mark::Pick(id) => id,
                _ => 255,
            };
            let id = [id & 255, id >> 8 & 255, id >> 16 & 255, 0].map(|v| v as f32 / 255.0);
            gl.uniform_4_f32_slice(s.specular.as_ref(), &id);
            gl.uniform_1_i32(
                s.first_joint.as_ref(),
                i.first_joint.unwrap_or_default() as i32,
            );
            if cut != 0 {
                let k = &m.material;
                let color = i.paint.map_or(k.color, |p| p.color);
                gl.uniform_4_f32_slice(s.color.as_ref(), &color);
                let cutoff = if faint { 0.5 } else { k.cutoff };
                gl.uniform_4_f32_slice(s.params.as_ref(), &[0.0, 0.0, cutoff, 0.0]);
                if cut & PLACED != 0 {
                    s.place_maps(gl, k);
                }
                let map = m.maps[0].map(|t| self.textures[t].texture);
                gl.bind_texture(glow::TEXTURE_2D, map);
            }
            if let Mark::Pick(_) = mark {
                self.set_sides(place, m.material.double_sided, None);
            } else {
                gl.disable(glow::CULL_FACE);
            }
            gl.bind_vertex_array(Some(m.vao));
            gl.draw_elements(gl_mode(m.mode), m.count, glow::UNSIGNED_INT, 0);
        }
        Ok(())
    }

    /// The node that is seen at a point, in pixels from the top left corner
    pub fn pick(&mut self, x: f32, y: f32) -> Res<Option<usize>> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let (view, proj) = self.matrices();
        // Only the few pixels around the point, as if they were the whole canvas
        let near = Mat4::from_scale(Vec3::new(w / SIDE as f32, h / SIDE as f32, 1.0))
            * Mat4::from_translation(Vec3::new(1.0 - 2.0 * x / w, 2.0 * y / h - 1.0, 0.0));
        let target = match self.marks.pick.take() {
            Some(t) => t,
            None => Target::new(&self.gl, (SIDE, SIDE))?,
        };
        self.bind_joints();
        target.begin(&self.gl);
        self.marks.pick = Some(target);
        for k in 0..self.instances.len() {
            let i = self.instances[k];
            if i.hidden {
                continue;
            }
            // 0 is for nothing.
            self.mark(i, Mark::Pick(i.node as u32 + 1), view, near * proj)?;
        }
        let mut pixels = [0u8; (SIDE * SIDE * 4) as usize];
        unsafe {
            let gl = &self.gl;
            let to = glow::PixelPackData::Slice(Some(&mut pixels));
            gl.read_pixels(0, 0, SIDE, SIDE, glow::RGBA, glow::UNSIGNED_BYTE, to);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_vertex_array(None);
        }
        // The middle first, then what is next to it
        let away = |k: usize| {
            let (x, y) = (k as i32 % SIDE - SIDE / 2, k as i32 / SIDE - SIDE / 2);
            x * x + y * y
        };
        let all = pixels.as_chunks::<4>().0.iter().enumerate();
        let hits = all.filter_map(|(k, p)| {
            let id = p[0] as usize | (p[1] as usize) << 8 | (p[2] as usize) << 16;
            Some((away(k), id.checked_sub(1)?))
        });
        Ok(hits.min_by_key(|(away, _)| *away).map(|(_, node)| node))
    }

    /// The line around the chosen parts, also where they are behind something
    pub(crate) fn outline(&mut self, view: Mat4, proj: Mat4) -> Res<()> {
        if self.marks.chosen.is_empty() {
            return Ok(());
        }
        let program = match self.marks.outline {
            Some(p) => p,
            None => compile(&self.gl, "", CANVAS_VERTEX, OUTLINE_FRAGMENT)?,
        };
        self.marks.outline = Some(program);
        let mask = match self.marks.mask.take() {
            Some(t) if t.size == self.size => t,
            old => {
                if let Some(t) = old {
                    t.free(&self.gl);
                }
                Target::new(&self.gl, self.size)?
            }
        };
        self.bind_joints();
        mask.begin(&self.gl);
        let texture = mask.texture;
        self.marks.mask = Some(mask);
        for k in 0..self.instances.len() {
            let i = self.instances[k];
            if !i.hidden && self.marks.chosen.binary_search(&i.node).is_ok() {
                self.mark(i, Mark::Outline, view, proj)?;
            }
        }
        let (gl, m) = (&self.gl, &self.marks);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(program));
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            let at = gl.get_uniform_location(program, "uLine");
            let line = m.color.extend(m.width as f32);
            gl.uniform_4_f32_slice(at.as_ref(), &line.to_array());
            gl.bind_vertex_array(None);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            // The next mask is drawn into it.
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
        Ok(())
    }

    /// The box around some nodes as they are now, or around everything. Where bones bend a shape,
    /// and where a turned one is at the edge, its vertices come back from the GPU: this is for the
    /// end of an edit, not for every frame.
    /// `None` when nothing is there.
    pub fn box_of(&self, nodes: Option<&[u32]>) -> Option<(Vec3, Vec3)> {
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let mut add = |p: Vec3| {
            if p.is_finite() {
                (min, max) = (min.min(p), max.max(p));
            }
        };
        let nodes = nodes.map(in_order);
        // The corners around a shape that was turned are not on it, so their box is too large.
        let mut turned = vec![];
        let mut left = 20_000_000usize;
        let mut kept: Option<(usize, [Vec<f32>; 3])> = None;
        for i in self.instances.iter().copied().filter(|i| !i.hidden) {
            let out = nodes.as_ref().map(|n| n.binary_search(&i.node).is_err());
            if out == Some(true) {
                continue;
            }
            let m = &self.meshes[i.mesh];
            let fits = self.points(m.buffers[0]) <= left;
            if let (Some(first), Some((joints, weights)), true) = (i.first_joint, m.skin, fits) {
                if kept.as_ref().map(|k| k.0) != Some(i.mesh) {
                    drop(kept.take());
                    let read = [m.buffers[0], joints, weights].map(|b| self.read(b));
                    kept = Some((i.mesh, read));
                }
                let Some((_, [points, joints, weights])) = &kept else {
                    continue;
                };
                left = left.saturating_sub(points.len() / 3);
                let rows = joints.as_chunks::<4>().0.iter();
                let rows = rows.zip(weights.as_chunks::<4>().0);
                let rows = points.as_chunks::<3>().0.iter().zip(rows);
                for (p, (j, w)) in rows {
                    add((0..4).fold(Vec3::ZERO, |sum, k| {
                        let joint = self.joints.get(first + j[k] as usize);
                        let joint = joint.copied().unwrap_or_default();
                        sum + joint.transform_point3(Vec3::from(*p)) * w[k]
                    }));
                }
                continue;
            }
            let place = self.place_of(i);
            let g = &self.scene.primitives[i.mesh].geometry;
            let weights = &self.pose.weights[i.node];
            let ends = if weights.iter().any(|w| *w != 0.0) && !g.targets.is_empty() {
                extent(&g.morphed(weights).0)
            } else {
                m.extent
            };
            let corners = (0..8).map(|k| {
                let end = |bit: usize| if k >> bit & 1 == 0 { ends.0 } else { ends.1 };
                place.transform_point3(Vec3::new(end(0).x, end(1).y, end(2).z))
            });
            if is_straight(place) {
                corners.for_each(&mut add);
            } else {
                let none = (Vec3::INFINITY, Vec3::NEG_INFINITY);
                let ends = corners.fold(none, |(a, b), p| (a.min(p), b.max(p)));
                turned.push((i, place, ends));
            }
        }
        drop(kept);
        // Only the vertices of those that can make the box larger are read. When the ones at the
        // edges come first, these are few.
        let all = turned.iter().map(|t| t.2);
        let (low, high) = all.fold((min, max), |(a, b), (c, d)| (a.min(c), b.max(d)));
        let edge = |(a, b): (Vec3, Vec3)| (a - low).min(high - b).min_element();
        turned.sort_by(|a, b| edge(a.2).total_cmp(&edge(b.2)));
        for (i, place, ends) in turned {
            if ends.0.cmpge(min).all() && ends.1.cmple(max).all() {
                continue;
            }
            if self.points(self.meshes[i.mesh].buffers[0]) > left {
                if ends.0.is_finite() && ends.1.is_finite() {
                    (min, max) = (min.min(ends.0), max.max(ends.1));
                }
                continue;
            }
            let g = &self.scene.primitives[i.mesh].geometry;
            let points = if g.targets.is_empty() {
                self.read(self.meshes[i.mesh].buffers[0])
            } else {
                g.morphed(&self.pose.weights[i.node]).0
            };
            left = left.saturating_sub(points.len() / 3);
            for p in points.as_chunks::<3>().0 {
                let p = place.transform_point3(Vec3::from(*p));
                if p.is_finite() {
                    (min, max) = (min.min(p), max.max(p));
                }
            }
        }
        (min.x <= max.x).then_some((min, max))
    }

    fn points(&self, b: Buffer) -> usize {
        let gl = &self.gl;
        unsafe {
            gl.bind_buffer(glow::COPY_READ_BUFFER, Some(b));
            let size = gl.get_buffer_parameter_i32(glow::COPY_READ_BUFFER, glow::BUFFER_SIZE);
            gl.bind_buffer(glow::COPY_READ_BUFFER, None);
            size.max(0) as usize / 12
        }
    }

    fn read(&self, b: Buffer) -> Vec<f32> {
        let gl = &self.gl;
        unsafe {
            gl.bind_buffer(glow::COPY_READ_BUFFER, Some(b));
            let size = gl.get_buffer_parameter_i32(glow::COPY_READ_BUFFER, glow::BUFFER_SIZE);
            let mut bytes = vec![0u8; size.max(0) as usize];
            gl.get_buffer_sub_data(glow::COPY_READ_BUFFER, 0, &mut bytes);
            gl.bind_buffer(glow::COPY_READ_BUFFER, None);
            let all = bytes.as_chunks::<4>().0.iter();
            all.map(|b| f32::from_le_bytes(*b)).collect()
        }
    }

    pub(crate) fn free_marks(&mut self) {
        let m = std::mem::take(&mut self.marks);
        for t in [m.mask, m.pick].into_iter().flatten() {
            t.free(&self.gl);
        }
        if let Some(p) = m.outline {
            unsafe { self.gl.delete_program(p) };
        }
    }
}
