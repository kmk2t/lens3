//! The boundary with the browser. JS uses it through packages/viewer.
//! Only numbers, arrays and names cross it; events, files and image decoding stay in JS.
#![cfg(target_arch = "wasm32")]

use glam::{Mat4, Vec3};
use miru3d_core::scene::Scene;
use miru3d_core::{Error, Splats, Viewer, gltf};
use wasm_bindgen::prelude::*;
use web_sys::{ImageBitmap, WebGl2RenderingContext};

#[global_allocator]
static MEMORY: miru3d_memory::Memory = miru3d_memory::Memory::new();

/// JS gets an `Error` whose message is "code: detail".
fn js(e: Error) -> JsError {
    JsError::new(&[e.code, ": ", &e.detail].concat())
}

/// 0xRRGGBB, from 0 to 1
fn rgb(c: u32) -> Vec3 {
    Vec3::new(
        (c >> 16 & 255) as f32,
        (c >> 8 & 255) as f32,
        (c & 255) as f32,
    ) / 255.0
}

/// A model on its way in. The page fetches the files that it asks for.
#[wasm_bindgen]
pub struct Loader(gltf::Loader);

#[wasm_bindgen]
impl Loader {
    #[wasm_bindgen(constructor)]
    pub fn new(file: Vec<u8>) -> Result<Loader, JsError> {
        gltf::Loader::new(file).map(Loader).map_err(js)
    }
    /// The names of the files with the shape
    pub fn needs(&self) -> Vec<String> {
        self.0.needs()
    }
    pub fn provide(&mut self, name: &str, bytes: Vec<u8>) {
        self.0.provide(name, bytes);
    }
    pub fn uses(&self, extension: &str) -> bool {
        self.0.uses(extension)
    }
    pub fn has_splats(&self) -> bool {
        self.0.has_splats()
    }
    /// How many meshes have to be decoded by the Draco module
    pub fn draco_count(&self) -> usize {
        self.0.draco().len()
    }
    /// Empty when the file with it is missing
    pub fn draco_data(&self, job: usize) -> Result<Vec<u8>, JsError> {
        match self.0.draco_data(job) {
            Ok(data) => Ok(data.to_vec()),
            Err(e) if e.code == "missing" => Ok(vec![]),
            Err(e) => Err(js(e)),
        }
    }
    /// [id, numbers per vertex] of every attribute
    pub fn draco_attributes(&self, job: usize) -> Vec<u32> {
        let all = self.0.draco()[job].attributes.iter();
        all.flat_map(|(_, id, parts)| [*id, *parts as u32])
            .collect()
    }
    pub fn provide_draco(
        &mut self,
        job: usize,
        indices: Vec<u32>,
        points: usize,
        values: Vec<f32>,
    ) -> Result<(), JsError> {
        (self.0.provide_draco(job, indices, points, values)).map_err(js)
    }
    pub fn finish(self) -> Result<Model, JsError> {
        self.0.finish().map(Model).map_err(js)
    }
}

/// A model that can be shown. Its images are decoded by the browser, before or after that.
#[wasm_bindgen]
pub struct Model(Scene);

#[wasm_bindgen]
impl Model {
    pub fn images(&self) -> Vec<String> {
        let all = self.0.images.iter();
        all.map(|i| i.name.clone()).collect()
    }
    pub fn image_mime(&self, i: usize) -> String {
        self.0.images[i].mime.clone()
    }
    /// The path of the file with the image. Empty when it is in the model.
    pub fn image_file(&self, i: usize) -> String {
        self.0.images[i].file.clone()
    }
    /// Only once: the bytes leave the memory of the WASM.
    pub fn take_image(&mut self, i: usize) -> Vec<u8> {
        std::mem::take(&mut self.0.images[i].bytes)
    }
}

/// The splats of a model. See crates/splats
#[wasm_bindgen]
pub struct SplatData(Splats);

#[wasm_bindgen]
impl SplatData {
    /// Only once
    pub fn data(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.0.data)
    }
    /// Only once
    pub fn shine(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.0.shine)
    }
    pub fn degree(&self) -> usize {
        self.0.degree
    }
    pub fn linear(&self) -> bool {
        self.0.linear
    }
}

#[wasm_bindgen]
pub struct WebViewer(Viewer);

#[wasm_bindgen]
impl WebViewer {
    #[wasm_bindgen(constructor)]
    pub fn new(gl: WebGl2RenderingContext) -> Result<WebViewer, JsError> {
        Viewer::new(glow::Context::from_webgl2_context(gl))
            .map(WebViewer)
            .map_err(js)
    }

    pub fn show(&mut self, model: Model) -> Result<(), JsError> {
        self.0.show(model.0).map_err(js)
    }

    pub fn format(&self) -> String {
        self.0.scene().format.into()
    }
    /// [points, lines, triangles, meshes, bones, splats]
    pub fn counts(&self) -> Vec<u32> {
        let ([p, l, t], s) = (self.0.counts, self.0.scene());
        [p, l, t, s.mesh_count(), s.bone_count(), self.0.splat_count]
            .map(|n| n as u32)
            .to_vec()
    }
    /// [min xyz, max xyz]
    pub fn bounds(&self) -> Vec<f32> {
        let (min, max) = self.0.bounds();
        [min.to_array(), max.to_array()].concat()
    }
    pub fn materials(&self) -> Vec<String> {
        let all = self.0.scene().materials.iter();
        all.map(|m| m.name.clone()).collect()
    }
    pub fn material_textured(&self, i: usize) -> bool {
        self.0.scene().materials[i].maps.iter().any(Option::is_some)
    }
    /// Only once, like the images of `Model`
    pub fn take_splats(&mut self) -> SplatData {
        SplatData(self.0.take_splats())
    }
    /// The matrix of every part of the splats
    pub fn splat_places(&self) -> Vec<f32> {
        self.0
            .splat_places()
            .flat_map(|m| m.to_cols_array())
            .collect()
    }
    /// From the scene to the camera, and from there to the canvas
    pub fn matrices(&self) -> Vec<f32> {
        let (view, projection) = self.0.matrices();
        [view.to_cols_array(), projection.to_cols_array()].concat()
    }
    pub fn ignored(&self) -> Vec<String> {
        self.0.scene().ignored.clone()
    }
    pub fn animations(&self) -> Vec<String> {
        let all = self.0.scene().animations.iter();
        all.map(|a| a.name.clone()).collect()
    }
    pub fn duration(&self, i: usize) -> f32 {
        self.0.scene().animations[i].duration
    }
    /// The pose of an animation at a time, or without one the pose of the file
    pub fn animate(&mut self, animation: Option<usize>, time: f32) -> Result<(), JsError> {
        self.0.animate(animation, time).map_err(js)
    }

    pub fn upload_bitmap(&mut self, i: usize, bitmap: &ImageBitmap) {
        self.0.upload_image(i, |gl, format| unsafe {
            gl.tex_image_2d_with_image_bitmap(
                glow::TEXTURE_2D,
                0,
                format,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                bitmap,
            );
        });
    }
    /// For images that the browser cannot decode
    pub fn upload_pixels(&mut self, i: usize, width: u32, height: u32, rgba: &[u8]) {
        let pixels = (width as usize).checked_mul(height as usize);
        if pixels.and_then(|n| n.checked_mul(4)) == Some(rgba.len()) {
            self.0.upload_pixels(i, width, height, rgba);
        }
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        self.0.resize(width, height);
    }
    /// [yaw, pitch, distance, target xyz], to put the camera back later
    pub fn view(&self) -> Vec<f32> {
        let v = self.0.view();
        vec![
            v.yaw, v.pitch, v.distance, v.target.x, v.target.y, v.target.z,
        ]
    }
    pub fn set_view(&mut self, view: &[f32]) {
        if let [yaw, pitch, distance, x, y, z] = *view {
            let target = [x, y, z].into();
            self.0.set_view(miru3d_core::View {
                yaw,
                pitch,
                distance,
                target,
            });
        }
    }
    pub fn fit(&mut self) {
        self.0.fit();
    }
    pub fn rotate(&mut self, yaw: f32, pitch: f32) {
        self.0.rotate(yaw, pitch);
    }
    pub fn pan(&mut self, right: f32, up: f32) {
        self.0.pan(right, up);
    }
    pub fn zoom(&mut self, factor: f32) {
        self.0.zoom(factor);
    }
    /// [eye xyz, target xyz, vertical field of view, near, far]
    pub fn set_camera(&mut self, c: &[f32]) {
        if let &[ex, ey, ez, tx, ty, tz, fov, near, far] = c {
            self.0.camera = miru3d_core::Camera {
                eye: Vec3::new(ex, ey, ez),
                target: Vec3::new(tx, ty, tz),
                fov,
                near,
                far,
            };
        }
    }
    pub fn camera(&self) -> Vec<f32> {
        let c = &self.0.camera;
        vec![
            c.eye.x, c.eye.y, c.eye.z, c.target.x, c.target.y, c.target.z, c.fov, c.near, c.far,
        ]
    }
    pub fn set_background(&mut self, color: Option<u32>) {
        self.0.background = color.map(rgb);
    }
    /// Threes: the colors of the sky and of the ground, then for every sun its color and the
    /// direction that it comes from. The colors are linear.
    pub fn set_lights(&mut self, values: &[f32]) {
        let mut all = values.as_chunks::<3>().0.iter().map(|v| Vec3::from(*v));
        let mut next = || all.next();
        if let (Some(sky), Some(ground)) = (next(), next()) {
            let mut suns = vec![];
            while let (Some(color), Some(from)) = (next(), next()) {
                suns.push(miru3d_core::Sun { color, from });
            }
            self.0.set_lights(miru3d_core::Lights { sky, ground, suns });
        }
    }
    /// `curve` is 1 for only the exposure, and 2 for the neutral one. Anything else is for none.
    pub fn set_tone_mapping(&mut self, curve: u32, exposure: f32) {
        let curve = match curve {
            1 => Some(miru3d_core::Curve::Linear),
            2 => Some(miru3d_core::Curve::Neutral),
            _ => None,
        };
        let all = curve.map(|curve| miru3d_core::ToneMapping { curve, exposure });
        self.0.set_tone_mapping(all);
    }
    /// [strength, blur], and for a floor also [its height or NaN, opacity, 0xRRGGBB]. An empty array
    /// takes the shadows away.
    pub fn set_shadows(&mut self, values: &[f32]) {
        self.0.set_shadows(match *values {
            [strength, blur, ref floor @ ..] => Some(miru3d_core::Shadows {
                strength,
                blur,
                floor: match *floor {
                    [y, opacity, color] => Some(miru3d_core::Floor {
                        y: Some(y).filter(|y| !y.is_nan()),
                        opacity,
                        color: rgb(color as u32),
                    }),
                    _ => None,
                },
            }),
            _ => None,
        });
    }
    /// [intensity, the color of the walls], then for every panel its color, its middle, its width and
    /// its height. The colors are linear. An empty array takes the room away. Tells whether there is
    /// one now.
    pub fn set_room(&mut self, values: &[f32]) -> bool {
        let [intensity, r, g, b, ref panels @ ..] = *values else {
            return self.0.set_room(None);
        };
        let panels = panels.as_chunks::<8>().0.iter();
        let panels = panels.map(|&[r, g, b, x, y, z, width, height]| miru3d_core::Panel {
            color: Vec3::new(r, g, b),
            at: Vec3::new(x, y, z),
            size: [width, height],
        });
        self.0.set_room(Some(&miru3d_core::Room {
            color: Vec3::new(r, g, b),
            panels: panels.collect(),
            intensity,
        }))
    }
    /// An image of all around in the place of a room, as `miru3d_core::Picture`. `false` as for
    /// `set_room`, and when `rgbe` does not have 4 bytes for every pixel.
    pub fn set_picture(&mut self, width: u32, height: u32, rgbe: &[u8], intensity: f32) -> bool {
        let pixels = (width as usize).checked_mul(height as usize);
        if pixels.and_then(|n| n.checked_mul(4)) != Some(rgbe.len()) {
            return false;
        }
        self.0.set_picture(&miru3d_core::Picture {
            width,
            height,
            rgbe,
            intensity,
        })
    }
    pub fn has_room(&self) -> bool {
        self.0.has_room()
    }
    pub fn has_shadows(&self) -> bool {
        self.0.has_shadows()
    }
    pub fn set_grid(
        &mut self,
        size: f32,
        divisions: u32,
        at: &[f32],
        center: u32,
        line: u32,
        opacity: f32,
    ) -> Result<(), JsError> {
        let at = at.first_chunk().copied().unwrap_or_default();
        self.0
            .set_grid(size, divisions, Vec3::from(at), center, line, opacity)
            .map_err(js)
    }
    /// For every node a matrix between it and its parent. It shows with the next `animate`.
    pub fn set_moves(&mut self, nodes: &[u32], matrices: &[f32]) {
        for (node, m) in nodes.iter().zip(matrices.as_chunks::<16>().0) {
            self.0.set_move(*node as usize, Mat4::from_cols_array(m));
        }
    }
    /// Leaves out these nodes, and shows all others.
    pub fn hide(&mut self, nodes: &[u32]) {
        self.0.hide(nodes);
    }
    /// Changes how a material looks on some nodes: red, green and blue (linear), opacity, metalness,
    /// roughness, and 0 to leave out the image with the color. NaN stands for what the file has. No
    /// `material` is for surfaces without one.
    pub fn paint(&mut self, nodes: &[u32], material: Option<usize>, values: &[f32]) {
        if let Ok(values) = values.try_into() {
            self.0.paint(nodes, material, values);
        }
    }
    /// Draws a line around these nodes, in 0xRRGGBB and `width` pixels wide.
    pub fn choose(&mut self, nodes: &[u32], color: u32, width: u32) {
        self.0.choose(nodes, rgb(color), width);
    }
    /// The node that is seen at a point, in pixels from the top left corner
    pub fn pick(&mut self, x: f32, y: f32) -> Result<Option<usize>, JsError> {
        self.0.pick(x, y).map_err(js)
    }
    /// [min xyz, max xyz] of these nodes as they are now, or of everything. Empty when nothing is
    /// there.
    pub fn box_of(&self, nodes: Option<Vec<u32>>) -> Vec<f32> {
        let found = self.0.box_of(nodes.as_deref());
        found.map_or(vec![], |(min, max)| {
            [min.to_array(), max.to_array()].concat()
        })
    }
    /// The matrix from a node to the scene, as it is now. Empty when there is no such node.
    pub fn world(&self, node: usize) -> Vec<f32> {
        let m = self.0.pose_now().world.get(node);
        m.map_or(vec![], |m| m.to_cols_array().to_vec())
    }
    /// With `only_depth`, the colors do not matter: they are thrown away.
    pub fn render(&mut self, only_depth: bool) -> Result<(), JsError> {
        self.0.render(only_depth).map_err(js)
    }
    #[wasm_bindgen(getter)]
    pub fn draw_calls(&self) -> usize {
        self.0.draw_calls
    }
    pub fn dispose(&mut self) {
        self.0.dispose();
    }
}
