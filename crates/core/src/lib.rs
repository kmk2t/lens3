//! The core of the viewer: reads glTF and draws it with WebGL2.
//!
//! [`gltf::Loader`] makes a [`scene::Scene`] of the files of a model, and [`Viewer`] draws it. What
//! goes wrong is an [`Error`] with one of [`codes`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.glb");
//! use miru3d_core::gltf::Loader;
//!
//! // `path` is a .glb file with everything in it. Other files and Draco meshes are handed over
//! // before `finish`: see the `gltf` module.
//! let scene = Loader::new(std::fs::read(path)?)?.finish()?;
//! let [points, lines, triangles] = scene.counts();
//! assert!(triangles > 0 && points == 0 && lines == 0);
//! # Ok(())
//! # }
//! ```
//!
//! A file that cannot be read says why:
//!
//! ```
//! use miru3d_core::{codes, gltf::Loader};
//!
//! let error = Loader::new(b"not a model".to_vec()).err().unwrap();
//! assert_eq!(error.code, codes::FORMAT);
//! ```
#![warn(missing_docs)]

mod around;
pub mod array;
mod batch;
mod edit;
mod error;
mod glass;
pub mod gltf;
mod json;
/// The decoder for the meshopt compression of glTF
pub mod meshopt;
pub mod scene;
mod shader;
mod shadow;
use miru3d_uri as uri;

pub use around::{Panel, Picture, Room};
pub use error::{Error, Res};
/// What `Error::code` can be
pub mod codes {
    pub use crate::error::{BROKEN, EMPTY, FORMAT, GPU, MISSING, TOO_LARGE, TRUNCATED, VERSION};
}
use array::bytes;
pub use glam;
use glam::{Mat3, Mat4, Vec3};
pub use glow;
use glow::HasContext;
pub use miru3d_splats::Splats;
use scene::*;
use shader::*;
pub use shadow::{Floor, Shadows};
use std::cell::Cell;
use std::f32::consts::PI;

/// From where a model is seen at first
const YAW: f32 = 0.54;
const PITCH: f32 = 0.37;

type Gl = glow::Context;
type Location = Option<<Gl as HasContext>::UniformLocation>;
type Program = <Gl as HasContext>::Program;
type Texture = <Gl as HasContext>::Texture;
type Buffer = <Gl as HasContext>::Buffer;
type Vao = <Gl as HasContext>::VertexArray;

/// A channel of an sRGB color, from 0 to 1, as a linear one
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// 0xRRGGBB (sRGB) to the linear color used in the shading
pub fn hex(c: u32) -> Vec3 {
    Vec3::new(
        (c >> 16 & 255) as f32,
        (c >> 8 & 255) as f32,
        (c & 255) as f32,
    )
    .map(|v| to_linear(v / 255.0))
}

/// Light that comes from one direction
#[derive(Clone, Copy)]
pub struct Sun {
    /// Linear, and it can be brighter than 1
    pub color: Vec3,
    /// Any point in the direction of it, seen from the origin
    pub from: Vec3,
}

/// The colors are linear, and can be brighter than 1.
#[derive(Clone)]
pub struct Lights {
    /// The light from above, linear
    pub sky: Vec3,
    /// The light from below, linear
    pub ground: Vec3,
    /// Up to 4. The first one throws the shadows.
    pub suns: Vec<Sun>,
}

impl Default for Lights {
    fn default() -> Self {
        Lights {
            sky: Vec3::splat(2.4),
            ground: hex(0xd8cfc0) * 2.4,
            suns: vec![Sun {
                color: Vec3::splat(0.8),
                from: Vec3::new(3.0, 5.0, 4.0),
            }],
        }
    }
}

/// How light becomes the colors of the canvas. The numbers are `TONE` in the shader.
#[derive(Clone, Copy)]
pub enum Curve {
    /// Only the exposure: what is brighter than white is cut off.
    Linear = 1,
    /// What is bright gets closer to white the brighter it is.
    Neutral = 2,
}

/// For everything with a material. The background, the grid and the splats are colors already.
#[derive(Clone, Copy)]
pub struct ToneMapping {
    /// How bright becomes which color
    pub curve: Curve,
    /// The light is multiplied by this before the curve.
    pub exposure: f32,
}

/// What all shaders are built for
#[derive(PartialEq)]
struct Variant {
    /// At least one
    suns: usize,
    shadows: bool,
    room: bool,
    /// `TONE` in the shader
    tone: u8,
}

/// Where the model is seen from, as [`Viewer`] places it
#[derive(Clone, Copy)]
pub struct Camera {
    /// Where the camera is
    pub eye: Vec3,
    /// The point that it looks at
    pub target: Vec3,
    /// Vertical field of view, in degrees
    pub fov: f32,
    /// The near plane. Moved parts can bring it closer.
    pub near: f32,
    /// The far plane. Moved parts can push it away.
    pub far: f32,
}

struct Shader {
    flags: u32,
    program: Program,
    model_view: Location,
    place: Location,
    proj: Location,
    color: Location,
    params: Location,
    emissive: Location,
    specular: Location,
    coat: Location,
    f0: Location,
    glass: Location,
    tint: Location,
    turn: Location,
    moved: Location,
    first_joint: Location,
    lights: [Location; 5],
    shadow: Location,
    strength: Location,
    exposure: Location,
    to_scene: Location,
    around_light: Location,
    /// What the program was told last: `color`, `params`, `emissive` and `specular`
    sent: Cell<[[f32; 4]; 4]>,
}

const LIGHTS: [&str; 5] = ["uSky", "uGround", "uSun", "uUp", "uSunDir"];

#[derive(Clone, Copy, Default, PartialEq)]
struct Told {
    to_view: Option<Mat4>,
    shader: Option<usize>,
    look: Option<usize>,
    first_joint: Option<usize>,
    sides: Option<(bool, bool, Option<u32>)>,
    mesh: Option<usize>,
}

/// A primitive on the GPU
struct Mesh {
    vao: Option<Vao>,
    buffers: Vec<Buffer>,
    /// What the first buffers are: the numbers of the attributes, and how many a vertex has of each
    attributes: Vec<(u32, i32)>,
    /// The positions, when they are a part of those of another shape. Then `vao` is that one's too.
    part_of: Option<Buffer>,
    first_point: usize,
    points: usize,
    /// Where its indices start, in bytes
    start: i32,
    /// In so many places at once. 0 is for a shape that is drawn the usual way.
    copies: i32,
    /// How many vertices are drawn, by the indices if there are any
    count: i32,
    indexed: bool,
    mode: Mode,
    flags: u32,
    look: Option<usize>,
    /// Indices into `textures`, in the order from MAP to AO_MAP
    maps: [Option<usize>; MAPS],
    material: Material,
    /// The box around it, without bones and morph targets
    extent: (Vec3, Vec3),
    /// The buffers with the joints and their weights
    skin: Option<(Buffer, Buffer)>,
    /// The weights of the morph targets that the buffers hold now
    morphed: Vec<f32>,
    moves: scene::Moves,
}

impl Mesh {
    /// Its `vao` has to be bound.
    unsafe fn draw(&self, gl: &Gl) {
        let (mode, count, kind) = (gl_mode(self.mode), self.count, glow::UNSIGNED_INT);
        unsafe {
            match (self.indexed, self.copies) {
                (true, 0) => gl.draw_elements(mode, count, kind, self.start),
                (true, n) => gl.draw_elements_instanced(mode, count, kind, self.start, n),
                (false, 0) => gl.draw_arrays(mode, 0, count),
                (false, n) => gl.draw_arrays_instanced(mode, 0, count, n),
            }
        }
    }

    /// Another one that looks the same, without anything on the GPU
    fn like(&self) -> Mesh {
        Mesh {
            vao: None,
            buffers: vec![],
            attributes: vec![],
            skin: None,
            morphed: vec![],
            moves: scene::Moves::default(),
            material: self.material.clone(),
            ..*self
        }
    }
}

/// A primitive in a place
#[derive(Clone, Copy)]
struct Instance {
    mesh: usize,
    node: usize,
    /// Where the matrices of its skin start
    first_joint: Option<usize>,
    hidden: bool,
    /// In the place of the values of its material
    paint: Option<edit::Paint>,
    /// Those that it is drawn with
    batch: Option<usize>,
    /// Of many parts: whether they are turned inside out
    mirrored: Option<bool>,
}

struct Tex {
    image: usize,
    srgb: bool,
    mips: bool,
    sampler: TexRef,
    texture: Texture,
}

struct Lines {
    vao: Vao,
    buffers: Vec<Buffer>,
    count: i32,
    at: Vec3,
    opacity: f32,
}

/// Where the camera is around the model, to put it back later
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Around the model, in radians
    pub yaw: f32,
    /// Above the model, in radians
    pub pitch: f32,
    /// From the target to the camera
    pub distance: f32,
    /// What the camera looks at
    pub target: Vec3,
}

/// Draws a [`Scene`] with WebGL2 through [`glow`], and moves the camera around it.
///
/// Give it a model with [`Viewer::show`], then call [`Viewer::render`] for every frame. Call
/// [`Viewer::dispose`] before it is dropped.
///
/// ```
/// use miru3d_core::{Res, Viewer, glow, scene::Scene};
///
/// /// `gl` is a WebGL2 context, or one of OpenGL ES 3.
/// fn draw(gl: glow::Context, scene: Scene) -> Res<()> {
///     let mut viewer = Viewer::new(gl)?;
///     viewer.resize(800, 600);
///     viewer.show(scene)?;
///     viewer.rotate(0.5, 0.0);
///     viewer.render(false)?;
///     viewer.dispose();
///     Ok(())
/// }
/// ```
pub struct Viewer {
    gl: Gl,
    size: (i32, i32),
    shaders: Vec<Shader>,
    floor: Program,
    meshes: Vec<Mesh>,
    /// Room for the vertices of a shape with morph targets
    morphed: (Vec<f32>, Vec<f32>),
    instances: Vec<Instance>,
    batches: Vec<batch::Batch>,
    /// What is drawn to see `instances`, when nothing is `unsettled`
    drawn: Vec<Instance>,
    /// Something has moved, or looks different.
    unsettled: bool,
    moves: usize,
    textures: Vec<Tex>,
    /// Only the shapes with morph targets keep their vertices here.
    scene: Scene,
    pose: Pose,
    /// Those of the skins, and then the places of the parts that are drawn together
    joints: Vec<Mat4>,
    skin_joints: usize,
    joints_texture: Option<Texture>,
    grid: Option<Lines>,
    bounds: (Vec3, Vec3),
    /// The box at the start of each animation, which can be far from the pose of the file
    starts: Vec<(Vec3, Vec3)>,
    /// The box that the camera looks at
    view: (Vec3, Vec3),
    orbit: (f32, f32, f32),
    /// The color behind the model, in sRGB. `None` leaves it transparent.
    pub background: Option<Vec3>,
    lights: Lights,
    tone_mapping: Option<ToneMapping>,
    /// The camera as it is now. It is placed again by the methods that move it.
    pub camera: Camera,
    /// How many points, lines and triangles there are
    pub counts: [usize; 3],
    /// How many splats the model has
    pub splat_count: usize,
    /// How many draw calls the last [`Viewer::render`] made for the shapes and the grid. Those for
    /// shadows, glass and outlines are not all counted.
    pub draw_calls: usize,
    told: Told,
    marks: edit::Marks,
    shadow: shadow::State,
    around: around::State,
    glass: glass::State,
}

impl Shader {
    /// Where the maps are on the surface, for `PLACED`. The program has to be in use.
    fn place_maps(&self, gl: &Gl, k: &Material) {
        let mut placed = [[0f32; 4]; 2 * MAPS];
        for (n, map) in k.maps.iter().enumerate() {
            if let Some(map) = map {
                let set = if map.second_uv { 1.0 } else { 0.0 };
                placed[n] = map.matrix;
                placed[n + MAPS] = [map.offset[0], map.offset[1], set, 0.0];
            }
        }
        let (turn, moved) = placed.as_flattened().split_at(4 * MAPS);
        unsafe {
            gl.uniform_4_f32_slice(self.turn.as_ref(), turn);
            gl.uniform_4_f32_slice(self.moved.as_ref(), moved);
        }
    }
}

/// The texture unit of a map. Those of the coat and of glass come after the shadows.
fn unit_of(map: usize) -> u32 {
    let map = map as u32;
    if map < 5 {
        map
    } else {
        SHADOW_UNIT + 1 + map - 5
    }
}

fn gl_mode(mode: Mode) -> u32 {
    match mode {
        Mode::Points => glow::POINTS,
        Mode::Lines => glow::LINES,
        Mode::Triangles => glow::TRIANGLES,
    }
}

fn compile(gl: &Gl, defines: &str, vertex: &str, fragment: &str) -> Res<Program> {
    let program = start(gl, defines, vertex, fragment)?;
    check(gl, program)?;
    Ok(program)
}

/// Lets the GPU build a program. It goes on by itself until the first question about the program,
/// so several should be started before the first `check`.
fn start(gl: &Gl, defines: &str, vertex: &str, fragment: &str) -> Res<Program> {
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, vertex),
            (glow::FRAGMENT_SHADER, fragment),
        ] {
            let s = gl.create_shader(kind)?;
            gl.shader_source(s, &[HEADER, defines, source].concat());
            gl.compile_shader(s);
            gl.attach_shader(program, s);
            gl.delete_shader(s);
        }
        gl.link_program(program);
        Ok(program)
    }
}

/// Waits until a program is built.
fn check(gl: &Gl, program: Program) -> Res<()> {
    unsafe {
        if gl.get_program_link_status(program) {
            return Ok(());
        }
        let why = gl.get_program_info_log(program);
        gl.delete_program(program);
        Err(["cannot build a shader: ", &why].concat().into())
    }
}

impl Viewer {
    /// A viewer that draws with `gl`, with nothing to show yet
    pub fn new(gl: Gl) -> Res<Viewer> {
        let floor = compile(&gl, "", FLOOR_VERTEX, FLOOR_FRAGMENT)?;
        Ok(Viewer {
            gl,
            size: (1, 1),
            shaders: vec![],
            floor,
            meshes: vec![],
            morphed: (vec![], vec![]),
            instances: vec![],
            batches: vec![],
            drawn: vec![],
            unsettled: false,
            moves: 0,
            textures: vec![],
            scene: Scene::default(),
            pose: Scene::default().pose(None),
            joints: vec![],
            skin_joints: 0,
            joints_texture: None,
            grid: None,
            bounds: (Vec3::splat(-1.0), Vec3::ONE),
            starts: vec![],
            view: (Vec3::splat(-1.0), Vec3::ONE),
            orbit: (YAW, PITCH, 5.0),
            background: None,
            lights: Lights::default(),
            tone_mapping: None,
            camera: Camera {
                eye: Vec3::Z,
                target: Vec3::ZERO,
                fov: 40.0,
                near: 0.1,
                far: 100.0,
            },
            counts: [0; 3],
            splat_count: 0,
            draw_calls: 0,
            told: Told::default(),
            marks: edit::Marks::default(),
            shadow: shadow::State::default(),
            around: around::State::default(),
            glass: glass::State::default(),
        })
    }

    /// The context that it draws with
    pub fn gl(&self) -> &Gl {
        &self.gl
    }

    /// The size of the canvas in pixels
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// Tells the size of the canvas in pixels. The viewport follows at the next [`Viewer::render`].
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = (width.max(1) as i32, height.max(1) as i32);
    }

    /// Without suns, only the sky and the ground shine.
    pub fn set_lights(&mut self, mut lights: Lights) {
        let before = self.variant();
        lights.suns.truncate(MAX_SUNS);
        self.lights = lights;
        self.shadow.stale = true;
        self.forget_shaders(before);
    }

    /// Without one, what is brighter than white is cut off.
    pub fn set_tone_mapping(&mut self, tone_mapping: Option<ToneMapping>) {
        let before = self.variant();
        self.tone_mapping = tone_mapping;
        self.forget_shaders(before);
    }

    fn variant(&self) -> Variant {
        Variant {
            suns: self.lights.suns.len().max(1),
            shadows: self.shadows().is_some(),
            room: self.has_room(),
            tone: self.tone_mapping.map_or(0, |t| t.curve as u8),
        }
    }

    /// Lets go of the shaders when they are for something else than now.
    fn forget_shaders(&mut self, before: Variant) {
        if self.variant() != before {
            self.delete_shaders();
        }
    }

    fn delete_shaders(&mut self) {
        for s in self.shaders.drain(..) {
            unsafe { self.gl.delete_program(s.program) };
        }
    }

    fn clear(&mut self) {
        self.shadow.stale = true;
        unsafe {
            for m in self.meshes.drain(..) {
                if let Some(vao) = m.vao.filter(|_| m.part_of.is_none()) {
                    self.gl.delete_vertex_array(vao);
                }
                m.buffers.iter().for_each(|b| self.gl.delete_buffer(*b));
            }
            for t in self.textures.drain(..) {
                self.gl.delete_texture(t.texture);
            }
        }
        if let Some(t) = self.joints_texture.take() {
            unsafe { self.gl.delete_texture(t) };
        }
        self.morphed = (vec![], vec![]);
        self.instances.clear();
        self.batches.clear();
        self.drawn.clear();
        self.joints.clear();
        self.choose(&[], Vec3::ZERO, 0);
    }

    /// Call this before dropping: in the browser, GL objects are not freed by themselves.
    pub fn dispose(&mut self) {
        self.clear();
        self.free_marks();
        self.free_shadows();
        self.free_room();
        self.free_glass();
        self.set_grid(0.0, 0, Vec3::ZERO, 0, 0, 0.0).ok();
        self.delete_shaders();
        unsafe { self.gl.delete_program(self.floor) };
    }

    fn texture(&mut self, t: TexRef, srgb: bool, blank: [u8; 4]) -> Res<usize> {
        if let Some(i) = self
            .textures
            .iter()
            .position(|x| x.sampler == t && x.srgb == srgb)
        {
            return Ok(i);
        }
        let gl = &self.gl;
        let mips = t.min >= glow::NEAREST_MIPMAP_NEAREST;
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            for (k, v) in [
                (glow::TEXTURE_MAG_FILTER, t.mag),
                (glow::TEXTURE_MIN_FILTER, t.min),
                (glow::TEXTURE_WRAP_S, t.wrap_s),
                (glow::TEXTURE_WRAP_T, t.wrap_t),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            // One pixel, until the image arrives
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                1,
                1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&blank)),
            );
            if mips {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            self.textures.push(Tex {
                image: t.image,
                srgb,
                mips,
                sampler: t,
                texture,
            });
        }
        Ok(self.textures.len() - 1)
    }

    /// Sends image number `image` to the GPU; `send` makes the upload call.
    pub fn upload_image(&mut self, image: usize, send: impl Fn(&Gl, i32)) {
        // Holes in a texture are holes in the shadow.
        self.shadow.stale = true;
        for t in self.textures.iter().filter(|t| t.image == image) {
            unsafe {
                self.gl.bind_texture(glow::TEXTURE_2D, Some(t.texture));
                send(
                    &self.gl,
                    if t.srgb {
                        glow::SRGB8_ALPHA8
                    } else {
                        glow::RGBA8
                    } as i32,
                );
                if t.mips {
                    self.gl.generate_mipmap(glow::TEXTURE_2D);
                }
            }
        }
    }

    /// The same for pixels that are already decoded, 4 bytes each.
    pub fn upload_pixels(&mut self, image: usize, width: u32, height: u32, rgba: &[u8]) {
        self.upload_image(image, |gl, format| unsafe {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                format,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
        });
    }

    fn add_mesh(&mut self, g: &Geometry, look: Option<usize>, material: Material) -> Res<()> {
        let mut flags = 0;
        let mut maps = [None; MAPS];
        let flat = g.normals.is_empty();
        let unlit = material.unlit || flat && g.mode != Mode::Triangles;
        let coated = material.coat[0] > 0.0 && !unlit;
        let clear = material.glass[0] > 0.0 && !unlit;
        // What a map is before its image arrives: nothing changes, and normals point straight up.
        let (white, up) = ([255; 4], [128, 128, 255, 255]);
        for (i, (flag, srgb, blank)) in [
            (MAP, true, white),
            (MR_MAP, material.specular.is_some(), white),
            (NORMAL_MAP, false, up),
            (EMISSIVE_MAP, true, white),
            (AO_MAP, false, white),
            (COAT_MAP, false, white),
            (COAT_ROUGH_MAP, false, white),
            (COAT_NORMAL_MAP, false, up),
            (GLASS_MAP, false, white),
            (THICK_MAP, false, white),
        ]
        .into_iter()
        .enumerate()
        {
            let wanted = match flag {
                COAT_MAP | COAT_ROUGH_MAP | COAT_NORMAL_MAP => coated,
                GLASS_MAP | THICK_MAP => clear,
                _ => true,
            };
            let Some(map) = material.maps[i].filter(|_| wanted) else {
                continue;
            };
            let uvs = if map.second_uv { &g.uvs1 } else { &g.uvs };
            if uvs.is_empty() {
                continue;
            }
            maps[i] = Some(self.texture(map.texture, srgb, blank)?);
            flags |= flag;
            if !map.is_plain() {
                flags |= PLACED;
            }
        }
        let metal = match material.specular {
            Some(s) => s.iter().any(|&s| s > 0.04),
            None => material.metalness > 0.0 || material.f0() > 0.04,
        };
        let refracts = material.specular.is_none() && material.f0() != 0.04;
        for (on, flag) in [
            (!g.colors.is_empty(), COLORS),
            (material.double_sided, DOUBLE_SIDED),
            (flat && g.mode == Mode::Triangles, FLAT),
            (unlit, UNLIT),
            (metal && !unlit, METAL),
            (coated, COAT),
            (clear, GLASS),
            (refracts && !unlit, IOR),
            (material.alpha == Alpha::Mask, MASK),
            (material.alpha == Alpha::Blend, BLEND),
            (material.specular.is_some(), SPECULAR),
            (!g.joints.is_empty(), SKIN),
        ] {
            flags |= if on { flag } else { 0 };
        }
        self.meshes.push(Mesh {
            vao: None,
            buffers: vec![],
            attributes: vec![],
            part_of: None,
            first_point: 0,
            points: g.positions.len() / 3,
            start: 0,
            copies: 0,
            count: g.corners() as i32,
            indexed: !g.indices.is_empty(),
            mode: g.mode,
            flags,
            look,
            maps,
            material,
            extent: g.extent(),
            skin: None,
            morphed: vec![],
            moves: scene::Moves::default(),
        });
        Ok(())
    }

    /// Shows a model instead of the one before, seen from the front. Then the caller decodes the
    /// images of `scene()` and hands them to `upload_image`.
    pub fn show(&mut self, mut scene: Scene) -> Res<()> {
        let most = unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) };
        if scene.splats.texture_height() > most.max(2048) as usize {
            return error::fail(error::TOO_LARGE, "there are more splats than the GPU takes");
        }
        self.clear();
        self.counts = scene.counts();
        self.splat_count = scene.splats.len();
        self.pose = scene.pose(None);
        self.bounds = scene.bounds(&self.pose);
        self.view = self.bounds;
        // Not for all the animations when that would take long
        let points: usize = scene
            .instances()
            .map(|(_, p)| scene.primitives[p].geometry.positions.len() / 3)
            .fold(
                scene.splats.len() + scene.nodes.len(),
                usize::saturating_add,
            );
        let most = (5_000_000 / points.max(1)).max(1);
        self.starts = (0..scene.animations.len().min(most))
            .map(|a| scene.bounds(&scene.pose(Some((a, 0.0)))))
            .collect();
        for p in &scene.primitives {
            let material = p.material.map(|m| scene.materials[m].clone());
            self.add_mesh(&p.geometry, p.material, material.unwrap_or_default())?;
        }
        let mut first = vec![];
        let mut joints = 0;
        for s in &scene.skins {
            first.push(joints);
            joints += s.joints.len();
        }
        for (node, mesh) in scene.instances() {
            let skinned = self.meshes[mesh].flags & SKIN != 0;
            let skin = scene.nodes[node].skin.filter(|_| skinned);
            self.instances.push(Instance {
                mesh,
                node,
                first_joint: skin.map(|s| first[s]),
                hidden: false,
                paint: None,
                batch: None,
                mirrored: None,
            });
        }
        self.moves = scene.nodes.iter().filter(|n| n.moved.is_some()).count();
        self.skin_joints = joints;
        self.send_shapes(&mut scene)?;
        self.scene = scene;
        self.move_joints();
        // A VRM 0.x looks to the back.
        let back = self.scene.format == "VRM 0.x";
        self.orbit = (if back { YAW + PI } else { YAW }, PITCH, 1.0);
        self.fit();
        Ok(())
    }

    /// The model that is shown. The shapes are on the GPU and no longer in it, except for the
    /// positions, normals and targets of those with morph targets.
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Takes the splats out of the memory of the model. Another part draws them.
    pub fn take_splats(&mut self) -> Splats {
        std::mem::take(&mut self.scene.splats)
    }

    /// For every part of the splats, the matrix to the scene
    pub fn splat_places(&self) -> impl Iterator<Item = Mat4> {
        self.scene.splat_nodes.iter().map(|n| self.pose.world[*n])
    }

    /// From the scene to the camera, and from there to the canvas
    pub fn matrices(&self) -> (Mat4, Mat4) {
        let c = self.camera;
        let (near, far) = self.depths();
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        (
            glam::camera::rh::view::look_at_mat4(c.eye, c.target, Vec3::Y),
            glam::camera::rh::proj::opengl::perspective(c.fov.to_radians(), aspect, near, far),
        )
    }

    /// Puts the model in the pose of an animation at a time in seconds, or in the pose of the file.
    pub fn animate(&mut self, animation: Option<usize>, time: f32) -> Res<()> {
        self.pose = self.scene.pose(animation.map(|a| (a, time)));
        self.shadow.stale = true;
        let start = animation.and_then(|a| self.starts.get(a).or(self.starts.first()));
        let view = *start.unwrap_or(&self.bounds);
        if view != self.view {
            self.view = view;
            self.place();
        }
        self.move_joints();
        Ok(())
    }

    /// Where everything is now, after [`Viewer::animate`]
    pub fn pose_now(&self) -> &Pose {
        &self.pose
    }

    fn move_joints(&mut self) {
        self.joints.clear();
        for s in 0..self.scene.skins.len() {
            self.joints.extend(self.scene.joints(s, &self.pose));
        }
        self.skin_joints = self.joints.len();
        self.unsettled = true;
    }

    fn send_joints(&mut self) -> Res<()> {
        if self.joints.is_empty() {
            return Ok(());
        }
        let rows = (self.joints.len() * 4).div_ceil(JOINTS_WIDTH);
        let mut data = vec![0f32; rows * JOINTS_WIDTH * 4];
        for (to, m) in data.as_chunks_mut::<16>().0.iter_mut().zip(&self.joints) {
            to.copy_from_slice(m.as_ref());
        }
        let gl = &self.gl;
        unsafe {
            if self.joints_texture.is_none() {
                self.joints_texture = Some(gl.create_texture()?);
            }
            gl.active_texture(glow::TEXTURE0 + JOINTS_UNIT);
            gl.bind_texture(glow::TEXTURE_2D, self.joints_texture);
            for k in [glow::TEXTURE_MAG_FILTER, glow::TEXTURE_MIN_FILTER] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::NEAREST as i32);
            }
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA32F as i32,
                JOINTS_WIDTH as i32,
                rows as i32,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(Some(bytes(&data))),
            );
            gl.active_texture(glow::TEXTURE0);
        }
        Ok(())
    }

    /// Brings the vertices of a shape with morph targets up to date.
    fn morph(&mut self, i: Instance) {
        let Some(p) = self.scene.primitives.get(i.mesh) else {
            return;
        };
        let g = &p.geometry;
        let (m, weights) = (&mut self.meshes[i.mesh], &self.pose.weights[i.node]);
        if m.moves.none() || m.morphed == *weights {
            return;
        }
        m.moves.apply(g, weights, &mut self.morphed);
        m.morphed.clone_from(weights);
        for (b, data) in m.buffers.iter().zip([&self.morphed.0, &self.morphed.1]) {
            if !data.is_empty() {
                unsafe {
                    self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(*b));
                    let data = bytes(data);
                    self.gl
                        .buffer_data_u8_slice(glow::ARRAY_BUFFER, data, glow::DYNAMIC_DRAW);
                }
            }
        }
    }

    /// The box around the model, as `(min, max)`
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.bounds
    }

    /// Where the camera is, to put it back with [`Viewer::set_view`]
    pub fn view(&self) -> View {
        let (yaw, pitch, distance) = self.orbit;
        let target = self.camera.target;
        View {
            yaw,
            pitch,
            distance,
            target,
        }
    }

    /// Puts the camera where [`Viewer::view`] found it.
    pub fn set_view(&mut self, view: View) {
        self.orbit = (view.yaw, view.pitch, view.distance);
        self.camera.target = view.target;
        self.place();
    }

    /// Places the camera so that everything is in view, with some room for controls at the edges.
    pub fn fit(&mut self) {
        if self.has_moved() || self.instances.iter().any(|i| i.hidden) {
            self.view = self.box_of(None).unwrap_or(self.view);
        }
        let (min, max) = self.view;
        let r = self.radius();
        let half = (self.camera.fov.to_radians() / 2.0).tan();
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let angle = (half * aspect.min(1.0)).atan();
        self.orbit.2 = r / angle.sin() * 1.2;
        self.camera.target = (min + max) / 2.0;
        self.place();
    }

    fn radius(&self) -> f32 {
        ((self.view.1 - self.view.0).length() / 2.0).max(1e-4)
    }

    fn place(&mut self) {
        let (yaw, pitch, dist) = self.orbit;
        let r = self.radius();
        let dir = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        );
        self.camera.eye = self.camera.target + dir * dist;
        let away = (self.camera.eye - (self.view.0 + self.view.1) / 2.0).length();
        // Animations can leave the box of the first pose.
        let room = if self.scene.animations.is_empty() {
            1.5
        } else {
            6.0
        };
        self.camera.near = (away - r * room).max(dist / 100.0);
        self.camera.far = away + r * 20.0;
    }

    /// Moves the camera sideways. 1 is the height of the view.
    pub fn pan(&mut self, right: f32, up: f32) {
        let (yaw, pitch, dist) = self.orbit;
        let scale = 2.0 * dist * (self.camera.fov.to_radians() / 2.0).tan();
        let x = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let y = Vec3::new(
            -yaw.sin() * pitch.sin(),
            pitch.cos(),
            -yaw.cos() * pitch.sin(),
        );
        self.camera.target += (x * right + y * up) * scale;
        self.place();
    }

    /// Turns the camera, in radians.
    pub fn rotate(&mut self, yaw: f32, pitch: f32) {
        self.orbit.0 += yaw;
        self.orbit.1 = (self.orbit.1 + pitch).clamp(-1.55, 1.55);
        self.place();
    }

    /// Multiplies the distance by `factor`.
    pub fn zoom(&mut self, factor: f32) {
        let r = self.radius();
        self.orbit.2 = (self.orbit.2 * factor).clamp(r * 0.3, r * 30.0);
        self.place();
    }

    /// Lines on the floor around `at`. 0 `divisions` removes them.
    pub fn set_grid(
        &mut self,
        size: f32,
        divisions: u32,
        at: Vec3,
        center: u32,
        line: u32,
        opacity: f32,
    ) -> Res<()> {
        if let Some(g) = self.grid.take() {
            unsafe {
                self.gl.delete_vertex_array(g.vao);
                g.buffers.iter().for_each(|b| self.gl.delete_buffer(*b));
            }
        }
        if divisions == 0 {
            return Ok(());
        }
        let (mut pos, mut colors) = (vec![], vec![]);
        // The lines are not lit, so their colors stay in sRGB.
        let raw = |c: u32| {
            [
                (c >> 16 & 255) as f32 / 255.0,
                (c >> 8 & 255) as f32 / 255.0,
                (c & 255) as f32 / 255.0,
                1.0,
            ]
        };
        let half = size / 2.0;
        for i in 0..=divisions {
            let k = -half + size / divisions as f32 * i as f32;
            pos.extend([-half, 0.0, k, half, 0.0, k, k, 0.0, -half, k, 0.0, half]);
            for _ in 0..4 {
                colors.extend(raw(if i * 2 == divisions { center } else { line }));
            }
        }
        let (vao, buffers) = batch::upload(&self.gl, &[(0, 3, &pos), (3, 4, &colors)])?;
        unsafe { self.gl.bind_vertex_array(None) };
        self.grid = Some(Lines {
            vao,
            buffers,
            count: pos.len() as i32 / 3,
            at,
            opacity,
        });
        Ok(())
    }

    fn shader(&mut self, flags: u32) -> Res<usize> {
        if let Some(i) = self.shaders.iter().position(|s| s.flags == flags) {
            return Ok(i);
        }
        let program = self.start_shader(flags)?;
        self.finish_shader(flags, program)?;
        Ok(self.shaders.len() - 1)
    }

    fn start_shader(&self, flags: u32) -> Res<Program> {
        let Variant {
            suns,
            shadows,
            room,
            tone,
        } = self.variant();
        let mut defines = String::new();
        for (name, n) in [("SUNS ", suns as u8), ("TONE ", tone)] {
            defines.push_str("#define ");
            defines.push_str(name);
            defines.push((b'0' + n) as char);
            defines.push('\n');
        }
        if shadows {
            defines.push_str("#define SHADOW\n");
        }
        if room {
            defines.push_str("#define AROUND\n");
        }
        for (bit, name) in FLAGS {
            if flags & bit != 0 {
                defines.push_str("#define ");
                defines.push_str(name);
                defines.push('\n');
            }
        }
        let fragment = [SUNLIGHT, FRAGMENT].concat();
        start(&self.gl, &defines, VERTEX, &fragment)
    }

    fn finish_shader(&mut self, flags: u32, program: Program) -> Res<()> {
        let gl = &self.gl;
        check(gl, program)?;
        unsafe {
            gl.use_program(Some(program));
            let maps = [
                "uMap",
                "uMrMap",
                "uNormalMap",
                "uEmissiveMap",
                "uAoMap",
                "uCoatMap",
                "uCoatRoughMap",
                "uCoatNormalMap",
                "uGlassMap",
                "uThickMap",
            ];
            for (i, name) in maps.into_iter().enumerate() {
                let at = gl.get_uniform_location(program, name);
                gl.uniform_1_i32(at.as_ref(), unit_of(i) as i32);
            }
            let at = |name| gl.get_uniform_location(program, name);
            gl.uniform_1_i32(at("uJoints").as_ref(), JOINTS_UNIT as i32);
            gl.uniform_1_i32(at("uShadowMap").as_ref(), SHADOW_UNIT as i32);
            gl.uniform_1_i32(at("uAround").as_ref(), AROUND_UNIT as i32);
            gl.uniform_1_i32(at("uBehind").as_ref(), BEHIND_UNIT as i32);
            self.shaders.push(Shader {
                flags,
                program,
                model_view: at("uModelView"),
                place: at("uPlace"),
                proj: at("uProj"),
                color: at("uColor"),
                params: at("uParams"),
                emissive: at("uEmissive"),
                specular: at("uSpecular"),
                coat: at("uCoat"),
                f0: at("uF0"),
                glass: at("uGlass"),
                tint: at("uTint"),
                turn: at("uTurn"),
                moved: at("uMove"),
                first_joint: at("uFirstJoint"),
                lights: LIGHTS.map(at),
                shadow: at("uShadow"),
                strength: at("uStrength"),
                exposure: at("uExposure"),
                to_scene: at("uToScene"),
                around_light: at("uAroundLight"),
                sent: Cell::new([[f32::NAN; 4]; 4]),
            });
        }
        Ok(())
    }

    /// Builds the shaders that are not there yet, and the shadows.
    fn prepare(&mut self) -> Res<()> {
        let mut started: Vec<(u32, Program)> = vec![];
        let mut done = Ok(());
        for i in &self.drawn {
            let flags = self.flags(*i);
            let mut all = self.shaders.iter().map(|s| s.flags);
            if all.any(|f| f == flags) || started.iter().any(|s| s.0 == flags) {
                continue;
            }
            match self.start_shader(flags) {
                Ok(program) => started.push((flags, program)),
                Err(e) => {
                    done = Err(e);
                    break;
                }
            }
        }
        for (flags, program) in started {
            if done.is_ok() {
                done = self.finish_shader(flags, program);
            } else {
                unsafe { self.gl.delete_program(program) };
            }
        }
        done?;
        if let Some(s) = self.shadows() {
            self.cast_shadows(s)?;
            self.build_shadow_floor()?;
            self.bind_shadows();
        }
        Ok(())
    }

    /// With `only_depth`, the colors do not matter: they are thrown away.
    pub fn render(&mut self, only_depth: bool) -> Res<()> {
        let (w, h) = self.size;
        let (view, proj) = self.matrices();
        self.settle()?;
        if let Err(e) = self.prepare() {
            // Better without shadows than not at all
            if !self.give_up_shadows() {
                return Err(e);
            }
            if let Err(e) = self.prepare() {
                // They were not the reason, so the next model can have them.
                self.set_shadows(self.shadow.wanted);
                return Err(e);
            }
        }
        self.bind_joints();
        self.bind_room();
        unsafe {
            let gl = &self.gl;
            gl.viewport(0, 0, w, h);
            let bg = self.background.map_or([0.0; 4], |b| [b.x, b.y, b.z, 1.0]);
            gl.clear_color(bg[0], bg[1], bg[2], bg[3]);
            gl.depth_mask(true);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            gl.disable(glow::BLEND);
        }
        self.draw_calls = 0;
        // The lights are the same for all materials, so they are sent once per shader.
        let turn = Mat3::from_mat4(view);
        let l = &self.lights;
        let mut suns = [[0f32; 3]; MAX_SUNS];
        let mut sun_dirs = suns;
        for (i, s) in l.suns.iter().enumerate() {
            suns[i] = s.color.to_array();
            sun_dirs[i] = (turn * s.from).normalize_or_zero().to_array();
        }
        let count = self.variant().suns;
        let (sky, ground) = ([l.sky.to_array()], [l.ground.to_array()]);
        let up = [(turn * Vec3::Y).to_array()];
        let values = [&sky, &ground, &suns[..count], &up, &sun_dirs[..count]];
        let shadows = self.shadows();
        for s in &self.shaders {
            unsafe {
                let gl = &self.gl;
                gl.use_program(Some(s.program));
                gl.uniform_matrix_4_f32_slice(s.proj.as_ref(), false, proj.as_ref());
                for (at, v) in s.lights.iter().zip(values) {
                    gl.uniform_3_f32_slice(at.as_ref(), v.as_flattened());
                }
                if let Some(shadows) = shadows {
                    self.tell_shadows(s, shadows, view);
                }
                if let Some(t) = self.tone_mapping {
                    gl.uniform_1_f32(s.exposure.as_ref(), t.exposure);
                }
                if self.has_room() {
                    // Turned the other way round
                    gl.uniform_matrix_3_f32_slice(s.to_scene.as_ref(), true, turn.as_ref());
                    gl.uniform_1_f32(s.around_light.as_ref(), self.around.intensity);
                }
            }
        }
        self.told = Told::default();
        let mut blended: Vec<(f32, Instance)> = vec![];
        let mut glass = vec![];
        for k in 0..self.drawn.len() {
            let i = self.drawn[k];
            let flags = self.flags(i);
            if flags & (BLEND | GLASS) != 0 {
                let place = view * self.place_of(i);
                let (min, max) = self.meshes[i.mesh].extent;
                let depth = place.transform_point3((min + max) / 2.0).z;
                let list = if flags & GLASS != 0 {
                    &mut glass
                } else {
                    &mut blended
                };
                list.push((depth, i));
            } else {
                self.draw(i, view, None);
            }
        }
        self.draw_floor(proj * view);
        self.told = Told::default();
        self.draw_glass(glass, view, only_depth)?;
        blended.sort_by(|a, b| a.0.total_cmp(&b.0));
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.depth_mask(false);
        }
        for (_, i) in blended {
            self.draw_blended(i, view);
        }
        unsafe {
            self.gl.depth_mask(true);
            self.gl.bind_vertex_array(None);
        }
        self.outline(view, proj)
    }

    /// The far side first, when both are seen
    fn draw_blended(&mut self, i: Instance, view: Mat4) {
        if self.meshes[i.mesh].material.double_sided {
            self.draw(i, view, Some(glow::FRONT));
            self.draw(i, view, Some(glow::BACK));
        } else {
            self.draw(i, view, None);
        }
    }

    /// Joints without a skin mean nothing.
    fn flags(&self, i: Instance) -> u32 {
        let flags = i.paint.map_or(self.meshes[i.mesh].flags, |p| p.flags);
        match i.first_joint {
            Some(_) => flags,
            None => flags & !SKIN,
        }
    }

    /// From the shape to the scene. The first joint stands for all of them.
    fn place_of(&self, i: Instance) -> Mat4 {
        i.first_joint
            .map_or(self.pose.world[i.node], |j| self.joints[j])
    }

    /// Sets what `m` in the vertex shader is, unless it comes from the joints, and what leads from
    /// there to the camera. Tells whether the shape is turned inside out.
    fn put(&self, s: &Shader, i: Instance, view: Mat4, told: &mut Option<Mat4>) -> bool {
        let place = self.place_of(i);
        let skin = i.first_joint.is_some() && i.mirrored.is_none();
        let gl = &self.gl;
        // The joints of a skin already lead to the scene.
        let to_view = if skin {
            view
        } else {
            view * Mat4::from_translation(self.middle())
        };
        unsafe {
            if *told != Some(to_view) {
                gl.uniform_matrix_4_f32_slice(s.model_view.as_ref(), false, to_view.as_ref());
                *told = Some(to_view);
            }
            if i.first_joint.is_none() {
                let place = Mat4::from_translation(-self.middle()) * place;
                gl.uniform_matrix_4_f32_slice(s.place.as_ref(), false, place.as_ref());
            }
        }
        i.mirrored.unwrap_or(place.determinant() < 0.0)
    }

    fn draw(&mut self, i: Instance, view: Mat4, cull: Option<u32>) {
        self.morph(i);
        let gl = &self.gl;
        let m = &self.meshes[i.mesh];
        let flags = self.flags(i);
        let Some(shader) = self.shaders.iter().position(|s| s.flags == flags) else {
            return;
        };
        let s = &self.shaders[shader];
        let k = &m.material;
        let (color, metalness, roughness) = match i.paint {
            Some(p) => (p.color, p.metalness, p.roughness),
            None => (k.color, k.metalness, k.roughness),
        };
        let mut told = self.told;
        // The values of a material belong to the program, and the next one has others.
        if told.shader != Some(shader) {
            told = Told {
                shader: Some(shader),
                sides: told.sides,
                mesh: told.mesh,
                ..Told::default()
            };
            unsafe { gl.use_program(Some(s.program)) };
        }
        let same = told.look.is_some_and(|before| {
            let b = &self.meshes[before];
            before == i.mesh || b.look == m.look && b.maps == m.maps
        });
        let mirrored = self.put(s, i, view, &mut told.to_view);
        let sides = Some((mirrored, k.double_sided, cull));
        unsafe {
            if !same || i.paint.is_some() {
                let (e, f) = (k.emissive, k.specular.unwrap_or_default());
                let now = [
                    color,
                    [metalness, roughness, k.cutoff, k.ao_strength],
                    [e[0], e[1], e[2], k.normal_scale],
                    [f[0], f[1], f[2], 0.0],
                ];
                let sent = s.sent.replace(now);
                let places = [&s.color, &s.params, &s.emissive, &s.specular];
                for ((at, now), sent) in places.into_iter().zip(now).zip(sent) {
                    if now != sent {
                        gl.uniform_4_f32_slice(at.as_ref(), &now);
                    }
                }
                if flags & COAT != 0 {
                    gl.uniform_3_f32_slice(s.coat.as_ref(), &k.coat);
                }
                if flags & IOR != 0 {
                    gl.uniform_1_f32(s.f0.as_ref(), k.f0());
                }
                if flags & GLASS != 0 {
                    // The power of 0 is not defined.
                    gl.uniform_3_f32_slice(s.tint.as_ref(), &k.tint.map(|v| v.max(1e-6)));
                }
                if flags & PLACED != 0 {
                    s.place_maps(gl, k);
                }
                let mut bound = false;
                for (unit, t) in m.maps.iter().enumerate() {
                    if let Some(t) = t {
                        gl.active_texture(glow::TEXTURE0 + unit_of(unit));
                        gl.bind_texture(glow::TEXTURE_2D, Some(self.textures[*t].texture));
                        bound = true;
                    }
                }
                if bound {
                    gl.active_texture(glow::TEXTURE0);
                }
            }
            if flags & GLASS != 0 {
                let [through, thickness, per_way] = k.glass;
                // It grows with the shape, so the same material can have another one elsewhere.
                let size = self.place_of(i).determinant().abs().cbrt();
                let thickness = thickness * size;
                let all = [through, thickness, per_way, k.ior.max(1.0)];
                gl.uniform_4_f32_slice(s.glass.as_ref(), &all);
            }
            if i.first_joint.is_some() && told.first_joint != i.first_joint {
                let first = i.first_joint.unwrap_or_default() as i32;
                gl.uniform_1_i32(s.first_joint.as_ref(), first);
                told.first_joint = i.first_joint;
            }
            if told.sides != sides {
                self.set_sides(mirrored, k.double_sided, cull);
            }
            if told.mesh != Some(i.mesh) {
                gl.bind_vertex_array(m.vao);
            }
            m.draw(gl);
        }
        told.mesh = Some(i.mesh);
        told.look = i.paint.is_none().then_some(i.mesh);
        told.sides = sides;
        self.told = told;
        self.draw_calls += 1;
    }

    /// Which side of a surface is left out: the one that is given, or the back.
    fn set_sides(&self, mirrored: bool, double_sided: bool, cull: Option<u32>) {
        let gl = &self.gl;
        unsafe {
            // A mirroring (negative) scale flips the front side.
            gl.front_face(if mirrored { glow::CW } else { glow::CCW });
            match cull {
                None if double_sided => gl.disable(glow::CULL_FACE),
                side => {
                    gl.enable(glow::CULL_FACE);
                    gl.cull_face(side.unwrap_or(glow::BACK));
                }
            }
        }
    }

    fn draw_floor(&mut self, view_proj: Mat4) {
        unsafe {
            self.gl.enable(glow::BLEND);
            self.gl.disable(glow::CULL_FACE);
        }
        self.draw_shadow_floor(view_proj);
        let gl = &self.gl;
        unsafe {
            gl.use_program(Some(self.floor));
            let at = |name| gl.get_uniform_location(self.floor, name);
            let put = |mvp: Mat4, color: [f32; 4]| {
                gl.uniform_matrix_4_f32_slice(at("uMvp").as_ref(), false, mvp.as_ref());
                gl.uniform_4_f32_slice(at("uColor").as_ref(), &color);
            };
            if let Some(g) = &self.grid {
                put(
                    view_proj * Mat4::from_translation(g.at),
                    [1.0, 1.0, 1.0, g.opacity],
                );
                gl.bind_vertex_array(Some(g.vao));
                gl.draw_arrays(glow::LINES, 0, g.count);
                self.draw_calls += 1;
            }
            gl.disable(glow::BLEND);
        }
    }
}
