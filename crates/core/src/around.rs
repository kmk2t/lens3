//! The light from around the model: a room with glowing panels. It is drawn once into a cube, and from
//! there into smaller and smaller ones, each as a rougher surface mirrors it. The last one is the light
//! that arrives on a matt surface.

use crate::*;

const SIZE: i32 = 256;
/// The shaders have the same numbers: 256 texels, and 6 for the last level.
const LEVELS: i32 = 7;
const SOURCE_LEVELS: i32 = 9;
/// So many panels can be in a room. `ROOM_FRAGMENT` has the same number.
pub const MAX_PANELS: usize = 8;

/// It glows, and faces the middle of the room.
#[derive(Clone, Copy)]
pub struct Panel {
    /// Linear, and it can be brighter than 1
    pub color: Vec3,
    /// The middle of the panel, seen from the middle of the room
    pub at: Vec3,
    /// Width and height
    pub size: [f32; 2],
}

/// The colors are linear, and can be brighter than 1.
pub struct Room {
    /// Of the walls, which are far away
    pub color: Vec3,
    /// The panels that glow, up to 8 of them
    pub panels: Vec<Panel>,
    /// How strongly the room lights and mirrors. 1 is as it is.
    pub intensity: f32,
}

/// An image of all around, as a Radiance file stores it
pub struct Picture<'a> {
    /// In pixels
    pub width: u32,
    /// In pixels
    pub height: u32,
    /// 4 bytes for every pixel, from the top: the last one is an exponent for all three
    pub rgbe: &'a [u8],
    /// How strongly the image lights and mirrors. 1 is as it is.
    pub intensity: f32,
}

#[derive(Default)]
pub(crate) struct State {
    cube: Option<Texture>,
    pub(crate) intensity: f32,
}

fn cube(gl: &Gl, levels: i32) -> Res<Texture> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(t));
        gl.tex_storage_2d(glow::TEXTURE_CUBE_MAP, levels, glow::RGBA16F, SIZE, SIZE);
        let min = glow::LINEAR_MIPMAP_LINEAR as i32;
        gl.tex_parameter_i32(glow::TEXTURE_CUBE_MAP, glow::TEXTURE_MIN_FILTER, min);
        Ok(t)
    }
}

fn attach_side(gl: &Gl, to: Texture, side: u32, level: i32) {
    unsafe {
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_CUBE_MAP_POSITIVE_X + side,
            Some(to),
            level,
        );
    }
}

fn draw_sides(gl: &Gl, program: Program, to: Texture, level: i32) {
    unsafe {
        let at = gl.get_uniform_location(program, "uSide");
        gl.viewport(0, 0, SIZE >> level, SIZE >> level);
        for side in 0..6 {
            attach_side(gl, to, side, level);
            gl.uniform_1_i32(at.as_ref(), side as i32);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

fn draw_room(gl: &Gl, room: &Room) -> Res<Texture> {
    let mut panels = [[0f32; 4]; 2 * MAX_PANELS];
    for (i, p) in room.panels.iter().take(MAX_PANELS).enumerate() {
        panels[i] = p.color.extend(p.size[0] / 2.0).to_array();
        panels[i + MAX_PANELS] = p.at.extend(p.size[1] / 2.0).to_array();
    }
    draw_cube(gl, ROOM_FRAGMENT, |first| unsafe {
        let at = |name| gl.get_uniform_location(first, name);
        gl.uniform_3_f32_slice(at("uWall").as_ref(), room.color.as_ref());
        gl.uniform_4_f32_slice(at("uPanels").as_ref(), panels.as_flattened());
    })
}

fn draw_picture(gl: &Gl, picture: &Picture) -> Res<Texture> {
    let (width, height) = (picture.width as i32, picture.height as i32);
    unsafe {
        gl.active_texture(glow::TEXTURE0);
        let flat = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(flat));
        gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, width, height);
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            width,
            height,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(picture.rgbe)),
        );
        let out = draw_cube(gl, PICTURE_FRAGMENT, |_| {});
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.delete_texture(flat);
        out
    }
}

fn draw_cube(gl: &Gl, seen: &str, tell: impl FnOnce(Program)) -> Res<Texture> {
    let first = compile(gl, "", ROOM_VERTEX, &[seen, AROUND_MAIN].concat())?;
    let blur = compile(gl, "", ROOM_VERTEX, ROOM_BLUR)
        .inspect_err(|_| unsafe { gl.delete_program(first) })?;
    unsafe {
        gl.active_texture(glow::TEXTURE0);
        let (out, source) = (cube(gl, LEVELS)?, cube(gl, SOURCE_LEVELS)?);
        let frame = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
        gl.bind_vertex_array(None);
        gl.use_program(Some(first));
        tell(first);
        attach_side(gl, source, 0, 0);
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        let works = status == glow::FRAMEBUFFER_COMPLETE;
        if works {
            draw_sides(gl, first, source, 0);
            gl.generate_mipmap(glow::TEXTURE_CUBE_MAP);
            gl.use_program(Some(blur));
            let at = gl.get_uniform_location(blur, "uLevel");
            for level in 0..LEVELS {
                gl.uniform_1_i32(at.as_ref(), level);
                draw_sides(gl, blur, out, level);
            }
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.bind_texture(glow::TEXTURE_CUBE_MAP, None);
        gl.delete_framebuffer(frame);
        gl.delete_texture(source);
        gl.delete_program(first);
        gl.delete_program(blur);
        if !works {
            gl.delete_texture(out);
            return Err("no light from around".to_string().into());
        }
        Ok(out)
    }
}

impl Viewer {
    /// `None` takes it away. `false` when there is none afterwards: not every GPU can draw one.
    pub fn set_room(&mut self, room: Option<&Room>) -> bool {
        let before = self.variant();
        self.free_room();
        if let Some(room) = room {
            self.around.intensity = room.intensity;
            self.around.cube = draw_room(&self.gl, room).ok();
        }
        self.forget_shaders(before);
        self.has_room()
    }

    /// Puts an image of all around in the place of a room. `false` as for `set_room`.
    pub fn set_picture(&mut self, picture: &Picture) -> bool {
        let before = self.variant();
        self.free_room();
        self.around.intensity = picture.intensity;
        self.around.cube = draw_picture(&self.gl, picture).ok();
        self.forget_shaders(before);
        self.has_room()
    }

    /// Whether a room or a picture is around the model
    pub fn has_room(&self) -> bool {
        self.around.cube.is_some()
    }

    pub(crate) fn free_room(&mut self) {
        if let Some(t) = self.around.cube.take() {
            unsafe { self.gl.delete_texture(t) };
        }
    }

    pub(crate) fn bind_room(&self) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + AROUND_UNIT);
            self.gl
                .bind_texture(glow::TEXTURE_CUBE_MAP, self.around.cube);
            self.gl.active_texture(glow::TEXTURE0);
        }
    }
}
