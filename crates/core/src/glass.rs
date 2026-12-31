//! What is seen through glass: a copy of the canvas from before the glass, with smaller and smaller
//! ones for rough glass. Other glass, what is blended and splats are not in it.

use crate::*;

#[derive(Default)]
pub(crate) struct State {
    /// Turns the copy into light
    program: Option<Program>,
    behind: Option<Behind>,
}

struct Behind {
    /// Just as it is on the canvas
    copy: Texture,
    /// As light: only so, the smaller ones are as bright as the first.
    light: Texture,
    frame: glow::Framebuffer,
    size: (i32, i32),
}

fn texture(gl: &Gl, levels: i32, format: u32, (w, h): (i32, i32)) -> Res<Texture> {
    unsafe {
        let t = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_storage_2d(glow::TEXTURE_2D, levels, format, w, h);
        for (k, v) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
        }
        Ok(t)
    }
}

impl Viewer {
    /// `only_depth` is as in `render`.
    pub(crate) fn draw_glass(
        &mut self,
        mut glass: Vec<(f32, Instance)>,
        view: Mat4,
        only_depth: bool,
    ) -> Res<()> {
        if glass.is_empty() {
            self.free_behind();
            return Ok(());
        }
        if !only_depth {
            self.copy_behind()?;
        }
        glass.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in glass {
            // It can be blended as well: then a part of it is not there.
            if self.flags(i) & BLEND == 0 {
                self.draw(i, view, None);
                continue;
            }
            unsafe {
                self.gl.enable(glow::BLEND);
                self.gl.depth_mask(false);
            }
            self.draw_blended(i, view);
            unsafe {
                self.gl.disable(glow::BLEND);
                self.gl.depth_mask(true);
            }
        }
        self.told = Told::default();
        Ok(())
    }

    fn copy_behind(&mut self) -> Res<()> {
        let size @ (w, h) = self.size;
        if self.glass.behind.as_ref().is_some_and(|b| b.size != size) {
            self.free_behind();
        }
        let gl = &self.gl;
        unsafe {
            gl.active_texture(glow::TEXTURE0 + BEHIND_UNIT);
            if self.glass.program.is_none() {
                let program = compile(gl, "", CANVAS_VERTEX, BEHIND_FRAGMENT)?;
                gl.use_program(Some(program));
                let at = gl.get_uniform_location(program, "uCopy");
                gl.uniform_1_i32(at.as_ref(), BEHIND_UNIT as i32);
                self.glass.program = Some(program);
            }
            if self.glass.behind.is_none() {
                let levels = w.max(h).ilog2() as i32 + 1;
                self.glass.behind = Some(Behind {
                    copy: texture(gl, 1, glow::RGBA8, size)?,
                    light: texture(gl, levels, glow::SRGB8_ALPHA8, size)?,
                    frame: gl.create_framebuffer()?,
                    size,
                });
            }
            let Some(b) = &self.glass.behind else {
                return Ok(());
            };
            gl.bind_texture(glow::TEXTURE_2D, Some(b.copy));
            gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, 0, 0, w, h);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(b.frame));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(b.light),
                0,
            );
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.bind_vertex_array(None);
            gl.use_program(self.glass.program);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::DEPTH_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.bind_texture(glow::TEXTURE_2D, Some(b.light));
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.active_texture(glow::TEXTURE0);
        }
        Ok(())
    }

    pub(crate) fn free_glass(&mut self) {
        self.free_behind();
        if let Some(p) = self.glass.program.take() {
            unsafe { self.gl.delete_program(p) };
        }
    }

    fn free_behind(&mut self) {
        if let Some(b) = self.glass.behind.take() {
            unsafe {
                self.gl.delete_texture(b.copy);
                self.gl.delete_texture(b.light);
                self.gl.delete_framebuffer(b.frame);
            }
        }
    }
}
