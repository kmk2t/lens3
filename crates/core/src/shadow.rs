//! Shadows of the first sun, on the model and on a floor. The model is drawn from the sun into a map
//! of depths, which stays until something but the camera changes.

use crate::*;

/// The map has so many texels across a soft edge. `sunlight` in the shader takes 8, the outer ones
/// hardly count.
const EDGE: f32 = 6.0;
/// Texels across the map: fewer lose the shape, and not every GPU has more.
const SMALLEST: f32 = 64.0;
const LARGEST: f32 = 2048.0;
/// Texels at the border that stay empty, for the soft edge
const BORDER: f32 = 4.0;
/// A lower sun would throw them too far over the floor.
const LOWEST_SUN: f32 = 0.02;

/// Shadows of the first sun, on the model and on a floor. Set them with `Viewer::set_shadows`.
#[derive(Clone, Copy)]
pub struct Shadows {
    /// How much of the sun they take away on the model, from 0 to 1
    pub strength: f32,
    /// How wide the soft edge is, as a share of the size of the model
    pub blur: f32,
    /// What the shadow falls on below the model
    pub floor: Option<Floor>,
}

/// Shows nothing but the shadow on it.
#[derive(Clone, Copy)]
pub struct Floor {
    /// Its height. Without one, it is under the model.
    pub y: Option<f32>,
    /// From 0 to 1
    pub opacity: f32,
    /// Of the shadow, in sRGB
    pub color: Vec3,
}

struct Map {
    frame: <Gl as HasContext>::Framebuffer,
    texture: Texture,
    size: i32,
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) wanted: Option<Shadows>,
    /// It did not work with them, so they are left out until they are asked for again.
    failed: bool,
    map: Option<Map>,
    floor: Option<Program>,
    /// What is in the map is no longer true.
    pub(crate) stale: bool,
    /// From the scene to the map: across, up, and the depth, from 0 to 1
    place: Mat4,
    /// The corners of the map on the floor, and their depths
    corners: Option<Mat4>,
}

impl Map {
    fn new(gl: &Gl, size: i32) -> Res<Map> {
        unsafe {
            let map = Map {
                frame: gl.create_framebuffer()?,
                texture: gl.create_texture()?,
                size,
            };
            gl.active_texture(glow::TEXTURE0 + SHADOW_UNIT);
            gl.bind_texture(glow::TEXTURE_2D, Some(map.texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::DEPTH_COMPONENT24, size, size);
            for (k, v) in [
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_COMPARE_MODE, glow::COMPARE_REF_TO_TEXTURE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(map.frame));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::TEXTURE_2D,
                Some(map.texture),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if status != glow::FRAMEBUFFER_COMPLETE {
                map.free(gl);
                return Err("no map for shadows".to_string().into());
            }
            Ok(map)
        }
    }

    fn free(self, gl: &Gl) {
        unsafe {
            gl.delete_framebuffer(self.frame);
            gl.delete_texture(self.texture);
        }
    }
}

impl Viewer {
    /// `None` takes them away.
    pub fn set_shadows(&mut self, shadows: Option<Shadows>) {
        let before = self.variant();
        self.shadow.wanted = shadows;
        self.shadow.failed = false;
        self.shadow.stale = true;
        if shadows.is_none() {
            self.free_shadows();
        } else if self.shadow.map.is_none() {
            // So that a GPU without such maps is known at once
            self.shadow.map = Map::new(&self.gl, SMALLEST as i32).ok();
            self.shadow.failed = self.shadow.map.is_none();
        }
        self.forget_shaders(before);
    }

    /// Whether they are drawn: not every GPU can.
    pub fn has_shadows(&self) -> bool {
        self.shadows().is_some()
    }

    /// What there is to draw now. A sun that is out throws none.
    pub(crate) fn shadows(&self) -> Option<Shadows> {
        let sun = self.lights.suns.first()?;
        let out = sun.color.max_element() <= 0.0 || sun.from == Vec3::ZERO;
        self.shadow.wanted.filter(|_| !self.shadow.failed && !out)
    }

    /// Goes on without them. `false` when there were none, so that they are not the reason.
    pub(crate) fn give_up_shadows(&mut self) -> bool {
        let before = self.variant();
        if self.shadows().is_none() {
            return false;
        }
        self.free_shadows();
        self.shadow.failed = true;
        self.forget_shaders(before);
        true
    }

    pub(crate) fn free_shadows(&mut self) {
        if let Some(m) = self.shadow.map.take() {
            m.free(&self.gl);
        }
        if let Some(p) = self.shadow.floor.take() {
            unsafe { self.gl.delete_program(p) };
        }
    }

    /// Whether it throws a shadow. Points and lines have no width.
    fn casts(&self, i: Instance) -> bool {
        !i.hidden && self.meshes[i.mesh].mode == Mode::Triangles
    }

    /// The box around what throws shadows now. For a shape that bends, it is a guess.
    fn cast_box(&self) -> (Vec3, Vec3) {
        let room = Vec3::splat(self.model_size() * 0.15);
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let mut add = |p: Vec3, room: Vec3| {
            if p.is_finite() {
                (min, max) = (min.min(p - room), max.max(p + room));
            }
        };
        let all = self.instances.iter().filter(|i| self.casts(**i));
        for i in all {
            let skin = i.first_joint.and(self.scene.nodes[i.node].skin);
            if let Some(skin) = skin {
                for j in &self.scene.skins[skin].joints {
                    add(self.pose.world[*j].w_axis.truncate(), room);
                }
                continue;
            }
            let place = self.pose.world[i.node];
            let ends = self.meshes[i.mesh].extent;
            let bends = !self.scene.primitives[i.mesh].geometry.targets.is_empty();
            let room = if bends { room } else { Vec3::ZERO };
            for k in 0..8 {
                let end = |bit: usize| if k >> bit & 1 == 0 { ends.0 } else { ends.1 };
                let corner = Vec3::new(end(0).x, end(1).y, end(2).z);
                add(place.transform_point3(corner), room);
            }
        }
        if min.x > max.x {
            return self.bounds;
        }
        (min, max)
    }

    fn model_size(&self) -> f32 {
        (self.bounds.1 - self.bounds.0).length().max(1e-4)
    }

    /// Brings the map up to date. The canvas has to be what is drawn into, as it is again afterwards.
    pub(crate) fn cast_shadows(&mut self, s: Shadows) -> Res<()> {
        if !self.shadow.stale {
            return Ok(());
        }
        let sun = self.lights.suns[0].from.normalize_or_zero();
        let (min, max) = self.cast_box();
        // A ball fits from every side. It grows in steps, so that the edges do not tremble while
        // something moves.
        let size = self.model_size();
        let mut r = size * 0.55;
        while r < (max - min).length() / 2.0 {
            r *= 1.25;
        }
        let edge = size * s.blur.max(1e-4);
        let across = (2.0 * r / edge * EDGE).clamp(SMALLEST, LARGEST);
        let across = (across / 16.0).ceil() * 16.0;
        r /= 1.0 - 2.0 * BORDER / across;

        let up = if sun.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let x = up.cross(sun).normalize();
        let y = sun.cross(x);
        let texel = 2.0 * r / across;
        let middle = (min + max) / 2.0;
        // In whole texels, for the same reason
        let whole = |v: f32| (v / texel).round() * texel;
        let (cx, cy, cz) = (whole(middle.dot(x)), whole(middle.dot(y)), middle.dot(sun));
        let rows = [(x, cx, 1.0), (y, cy, 1.0), (sun, cz, -1.0)]
            .map(|(axis, c, sign)| (axis * sign / (2.0 * r)).extend(0.5 - c * sign / (2.0 * r)));
        self.shadow.place = Mat4::from_cols(rows[0], rows[1], rows[2], glam::Vec4::W).transpose();
        self.shadow.corners = s.floor.filter(|_| sun.y > LOWEST_SUN).map(|f| {
            let height = f.y.unwrap_or(self.bounds.0.y);
            Mat4::from_cols_array_2d(&[0, 1, 2, 3].map(|k: i32| {
                let side = |bit: i32| (k >> bit & 1) as f32 * 2.0 * r - r;
                let p = x * (cx + side(0)) + y * (cy + side(1)) + sun * cz;
                let far = (p.y - height) / sun.y;
                (p - sun * far).extend(0.5 + far / (2.0 * r)).to_array()
            }))
        });

        let across = across as i32;
        if self.shadow.map.as_ref().map(|m| m.size) != Some(across) {
            if let Some(old) = self.shadow.map.take() {
                old.free(&self.gl);
            }
            self.shadow.map = Some(Map::new(&self.gl, across)?);
        }
        self.bind_joints();
        unsafe {
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, self.shadow.map.as_ref().map(|m| m.frame));
            gl.viewport(0, 0, across, across);
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.clear(glow::DEPTH_BUFFER_BIT);
        }
        let to_clip = Mat4::from_translation(Vec3::NEG_ONE) * Mat4::from_scale(Vec3::splat(2.0));
        let mut done = Ok(());
        for k in 0..self.instances.len() {
            let i = self.instances[k];
            if done.is_ok() && self.casts(i) {
                done = self.mark(i, edit::Mark::Shadow, self.shadow.place, to_clip);
            }
        }
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            self.gl.bind_vertex_array(None);
        }
        self.shadow.stale = done.is_err();
        done
    }

    /// Tells a program that is in use where the map is and how strong the shadows are.
    pub(crate) fn tell_shadows(&self, s: &Shader, shadows: Shadows, view: Mat4) {
        let to_map = self.shadow.place * view.inverse();
        unsafe {
            let gl = &self.gl;
            gl.uniform_matrix_4_f32_slice(s.shadow.as_ref(), false, to_map.as_ref());
            gl.uniform_1_f32(s.strength.as_ref(), shadows.strength);
        }
    }

    pub(crate) fn bind_shadows(&self) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + SHADOW_UNIT);
            let map = self.shadow.map.as_ref().map(|m| m.texture);
            self.gl.bind_texture(glow::TEXTURE_2D, map);
            self.gl.active_texture(glow::TEXTURE0);
        }
    }

    pub(crate) fn build_shadow_floor(&mut self) -> Res<()> {
        if self.shadow.floor.is_none() && self.shadow.corners.is_some() {
            let gl = &self.gl;
            let fragment = [SUNLIGHT, SHADOW_FLOOR_FRAGMENT].concat();
            let program = compile(gl, "#define SHADOW\n", SHADOW_FLOOR_VERTEX, &fragment)?;
            self.shadow.floor = Some(program);
            unsafe {
                gl.use_program(Some(program));
                let map = gl.get_uniform_location(program, "uShadowMap");
                gl.uniform_1_i32(map.as_ref(), SHADOW_UNIT as i32);
            }
        }
        Ok(())
    }

    /// Blending has to be on. From below, there is no floor.
    pub(crate) fn draw_shadow_floor(&mut self, view_proj: Mat4) {
        let state = &self.shadow;
        let floor = self.shadows().and_then(|s| s.floor);
        let (Some(floor), Some(program), Some(corners)) = (floor, state.floor, state.corners)
        else {
            return;
        };
        if self.camera.eye.y < corners.x_axis.y {
            return;
        }
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(program));
            let at = |name| gl.get_uniform_location(program, name);
            gl.uniform_matrix_4_f32_slice(at("uMvp").as_ref(), false, view_proj.as_ref());
            gl.uniform_matrix_4_f32_slice(at("uCorners").as_ref(), false, corners.as_ref());
            let color = floor.color.extend(floor.opacity).to_array();
            gl.uniform_4_f32_slice(at("uColor").as_ref(), &color);
            gl.bind_vertex_array(None);
            gl.depth_mask(false);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.depth_mask(true);
        }
        self.draw_calls += 1;
    }
}
