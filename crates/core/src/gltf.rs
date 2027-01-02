//! Reads glTF 2.0: `.glb`, `.gltf` and `.vrm`. A broken file gives an `Err`, never a panic.
//!
//! It goes in steps, because the page has to fetch other files in between:
//! `Loader::new` → `needs` and `provide` → `draco` and `provide_draco` → `finish`.

use crate::array::{Array, STEP, Word, bytes};
use crate::error::*;
use crate::json::Json;
use crate::scene::*;
use crate::{meshopt, uri};
use glam::{Mat4, Quat, Vec3};
use miru3d_splats::{self as splats, Splat, Splats};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// What one model may take in memory, in bytes. A page has 4 GB, and the GPU needs its share.
const MAX_BYTES: usize = 1 << 30;
const MAX_READ: u64 = MAX_BYTES as u64 * 8;

/// Extensions that are shown as they are meant to be, or have nothing to show.
const KNOWN: [&str; 19] = [
    "KHR_materials_clearcoat",
    "KHR_materials_transmission",
    "KHR_materials_volume",
    "KHR_materials_ior",
    "KHR_materials_unlit",
    "KHR_materials_emissive_strength",
    "KHR_materials_pbrSpecularGlossiness",
    "KHR_mesh_quantization",
    "KHR_texture_transform",
    "KHR_texture_basisu",
    "KHR_draco_mesh_compression",
    "KHR_meshopt_compression",
    "EXT_meshopt_compression",
    "EXT_texture_webp",
    "EXT_texture_avif",
    "KHR_xmp_json_ld",
    "KHR_gaussian_splatting",
    "VRM",
    "VRMC_vrm",
];

/// Bytes, and how far apart the elements in them are
type Strided<'a> = (&'a [u8], usize);

const MESHOPT: [&str; 2] = ["KHR_meshopt_compression", "EXT_meshopt_compression"];

enum Buffer {
    /// The binary chunk of the GLB
    Chunk(Range<usize>),
    Own(Rc<Vec<u8>>),
    /// Another file, which has not been given
    File(String),
    /// Only a placeholder, for readers that do not know meshopt
    None,
}

/// A mesh that was compressed with Draco. Another module decodes it.
pub struct DracoJob {
    view: usize,
    /// (name in glTF, id in the Draco data, numbers per vertex)
    pub attributes: Vec<(String, u32, usize)>,
    decoded: Option<DracoMesh>,
}

struct DracoMesh {
    indices: Rc<Vec<u32>>,
    points: usize,
    /// The attributes one after another, in the order of `DracoJob::attributes`
    values: Rc<Vec<f32>>,
}

/// Reads one glTF file, in the steps that the [module](self) describes
pub struct Loader {
    file: Rc<Vec<u8>>,
    glb: bool,
    root: Json,
    buffers: Vec<Buffer>,
    /// The bufferViews that were compressed with meshopt
    unpacked: Vec<Option<Rc<Vec<u8>>>>,
    draco: Vec<DracoJob>,
    /// Bytes that are kept in memory so far
    used: Cell<usize>,
    asked: Cell<usize>,
    read: Cell<u64>,
    decoded: usize,
}

fn u32_at(b: &[u8], i: usize) -> Res<usize> {
    match b.get(i..i + 4) {
        Some(s) => Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize),
        None => fail(TRUNCATED, "the GLB is cut off"),
    }
}

/// (the JSON, the binary chunk)
fn split(file: &[u8]) -> Res<(Range<usize>, Option<Range<usize>>)> {
    if u32_at(file, 4)? != 2 {
        return fail(VERSION, "only glTF 2.0 can be read");
    }
    if u32_at(file, 8)? > file.len() {
        return fail(TRUNCATED, "the GLB is shorter than it says");
    }
    let json = 20..20usize.saturating_add(u32_at(file, 12)?);
    if json.end > file.len() {
        return fail(TRUNCATED, "the JSON is cut off");
    }
    if json.end + 8 > file.len() {
        return Ok((json, None));
    }
    let start = json.end + 8;
    let bin = start..start.saturating_add(u32_at(file, json.end)?);
    if bin.end > file.len() {
        return fail(TRUNCATED, "the binary chunk is cut off");
    }
    Ok((json, Some(bin)))
}

/// The meshopt extension of a bufferView, or `Null`
fn packed(view: &Json) -> &Json {
    let ext = view.get("extensions");
    MESHOPT
        .iter()
        .map(|name| ext.get(name))
        .find(|e| !e.is_null())
        .unwrap_or(&Json::Null)
}

impl Loader {
    /// Starts with the bytes of a `.glb`, `.gltf` or `.vrm` file.
    pub fn new(file: Vec<u8>) -> Res<Loader> {
        let glb = file.starts_with(b"glTF");
        let (json, mut chunk) = if glb {
            split(&file)?
        } else {
            (0..file.len(), None)
        };
        let text = &file[json];
        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
        if !glb && !text.trim_ascii_start().starts_with(b"{") {
            return fail(FORMAT, "this is not glTF");
        }
        let Some(root) = Json::parse(text) else {
            let cut = !glb && !text.trim_ascii_end().ends_with(b"}");
            return fail(
                if cut { TRUNCATED } else { BROKEN },
                "the JSON cannot be parsed",
            );
        };
        let version = root.get("asset").get("version").str();
        if version.is_empty() && !glb {
            return fail(FORMAT, "this JSON is not glTF");
        }
        if !version.is_empty() && !version.starts_with("2.") {
            return fail(VERSION, "only glTF 2.0 can be read");
        }

        let mut buffers = vec![];
        for b in root.get("buffers").items() {
            let at = b.get("uri").str();
            buffers.push(if at.starts_with("data:") {
                Buffer::Own(Rc::new(uri::data(at).ok_or("a data URI is broken")?.1))
            } else if !at.is_empty() {
                Buffer::File(uri::file(at))
            } else {
                chunk.take().map_or(Buffer::None, Buffer::Chunk)
            });
        }
        let mut draco: Vec<DracoJob> = vec![];
        for mesh in root.get("meshes").items() {
            for p in mesh.get("primitives").items() {
                let e = p.get("extensions").get("KHR_draco_mesh_compression");
                let Some(view) = e.get("bufferView").index() else {
                    continue;
                };
                if draco.iter().any(|d| d.view == view) {
                    continue;
                }
                let attributes = e.get("attributes").entries().iter().filter_map(|(k, id)| {
                    let a = p.get("attributes").get(k).index()?;
                    let parts = parts(root.get("accessors").at(a)).ok()?;
                    Some((k.clone(), id.index()? as u32, parts))
                });
                draco.push(DracoJob {
                    view,
                    attributes: attributes.collect(),
                    decoded: None,
                });
            }
        }
        Ok(Loader {
            unpacked: vec![],
            file: Rc::new(file),
            glb,
            root,
            buffers,
            draco,
            used: Cell::new(0),
            asked: Cell::new(0),
            read: Cell::new(0),
            decoded: 0,
        })
    }

    /// The other files that hold the shape. Images are not among them; see `Image::file`.
    pub fn needs(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for v in self.root.get("bufferViews").items() {
            let packed = packed(v);
            let from = if packed.is_null() { v } else { packed };
            if let Some(Buffer::File(name)) =
                from.get("buffer").index().and_then(|i| self.buffers.get(i))
                && !out.contains(name)
            {
                out.push(name.clone());
            }
        }
        out
    }

    /// Hands over the bytes of a file that [`Loader::needs`] named.
    pub fn provide(&mut self, name: &str, bytes: Vec<u8>) {
        if let Some(b) = self
            .buffers
            .iter_mut()
            .find(|b| matches!(b, Buffer::File(n) if n == name))
        {
            *b = Buffer::Own(Rc::new(bytes));
        }
    }

    /// Whether the file says that it uses an extension
    pub fn uses(&self, extension: &str) -> bool {
        let all = self.root.get("extensionsUsed").items();
        all.iter().any(|e| e.str() == extension)
    }

    /// Whether there are splats, which another part draws
    pub fn has_splats(&self) -> bool {
        let mut all = self.root.get("meshes").items().iter();
        all.any(|m| {
            let mut all = m.get("primitives").items().iter();
            all.any(|p| {
                let e = p.get("extensions").get("KHR_gaussian_splatting");
                !e.is_null()
            })
        })
    }

    /// The Draco meshes, which have to be decoded elsewhere before [`Loader::finish`]
    pub fn draco(&self) -> &[DracoJob] {
        &self.draco
    }

    /// The compressed data of a job. It fails when the file with it was not given.
    pub fn draco_data(&self, job: usize) -> Res<&[u8]> {
        let job = self.draco.get(job).ok_or("no such Draco mesh")?;
        Ok(self.view(job.view)?.0)
    }

    /// Hands over what a Draco decoder made of job number `job`: `values` has the attributes one after
    /// another, in the order of [`DracoJob::attributes`].
    pub fn provide_draco(
        &mut self,
        job: usize,
        indices: Vec<u32>,
        points: usize,
        values: Vec<f32>,
    ) -> Res<()> {
        let Some(job) = self.draco.get_mut(job) else {
            return Ok(());
        };
        let size = |m: &DracoMesh| (m.indices.len() + m.values.len()) * 4;
        self.decoded -= job.decoded.take().as_ref().map_or(0, size);
        let mesh = DracoMesh {
            indices: Rc::new(indices),
            points,
            values: Rc::new(values),
        };
        // Many jobs can name the same few bytes.
        let all = self.decoded.saturating_add(size(&mesh));
        if all > MAX_BYTES {
            return fail(TOO_LARGE, "the model takes more than 1 GB of memory");
        }
        self.decoded = all;
        job.decoded = Some(mesh);
        Ok(())
    }

    /// Reads everything into a [`Scene`].
    pub fn finish(mut self) -> Res<Scene> {
        self.unpack()?;
        let mut scene = Scene {
            format: if !self.root.get("extensions").get("VRM").is_null() {
                "VRM 0.x"
            } else if !self.root.get("extensions").get("VRMC_vrm").is_null() {
                "VRM 1.0"
            } else if self.glb {
                "GLB"
            } else {
                "glTF"
            },
            ignored: self.ignored(),
            ..Scene::default()
        };
        self.images(&mut scene)?;
        let clouds = self.meshes(&mut scene)?;
        self.nodes(&mut scene)?;
        // A node shows every part of its mesh and has every weight of it: two short lists in
        // the file can stand for very many of these.
        let meshes = scene.nodes.iter().filter_map(|n| scene.meshes.get(n.mesh?));
        let each = meshes.map(|m| m.primitives.len() * 64 + m.weights.len() * 4);
        self.spend(each.fold(0, usize::saturating_add))?;
        self.gather(&mut scene, clouds)?;
        if scene.splats.is_empty() && scene.instances().next().is_none() {
            return fail(EMPTY, "there is nothing to show");
        }
        self.skins(&mut scene)?;
        self.animations(&mut scene)?;
        Ok(scene)
    }

    /// What is in the file but is not shown. Names with a colon are ours; the page has words for them.
    fn ignored(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut add = |on: bool, name: &str| {
            if on && !out.iter().any(|x| x == name) {
                out.push(name.into());
            }
        };
        let ext = self.root.get("extensions");
        let (vrm, vrmc) = (ext.get("VRM"), ext.get("VRMC_vrm"));
        let any = |v: &Json| !v.items().is_empty();
        add(
            any(vrm.get("blendShapeMaster").get("blendShapeGroups"))
                || !vrmc.get("expressions").is_null(),
            "vrm:expressions",
        );
        add(
            any(vrm.get("secondaryAnimation").get("boneGroups")),
            "vrm:springs",
        );
        add(
            vrm.get("materialProperties")
                .items()
                .iter()
                .any(|m| m.get("shader").str().contains("MToon")),
            "vrm:toon",
        );
        for key in ["extensionsUsed", "extensionsRequired"] {
            for e in self.root.get(key).items() {
                match e.str() {
                    "VRMC_springBone" => add(true, "vrm:springs"),
                    "VRMC_materials_mtoon" => add(true, "vrm:toon"),
                    "VRMC_node_constraint" => add(true, "vrm:constraints"),
                    name => add(!KNOWN.contains(&name), name),
                }
            }
        }
        out
    }

    /// Counts what is kept in memory. A small file can ask for far more than it holds.
    fn spend(&self, bytes: usize) -> Res<()> {
        self.used.set(self.used.get().saturating_add(bytes));
        if self.used.get() > MAX_BYTES {
            return fail(TOO_LARGE, "the model takes more than 1 GB of memory");
        }
        Ok(())
    }

    /// Has to come before memory is taken for an accessor: one without data stands for zeros, and
    /// many can share the same data, so a few bytes of a file can ask for all memory there is.
    fn ask(&self, bytes: usize) -> Res<()> {
        let asked = self.asked.get().saturating_add(bytes);
        if self.used.get().saturating_add(asked) > MAX_BYTES {
            return fail(TOO_LARGE, "the model takes more than 1 GB of memory");
        }
        let read = self.read.get() + bytes as u64;
        if read > MAX_READ {
            return fail(TOO_LARGE, "the model reads the same data too often");
        }
        self.asked.set(asked);
        self.read.set(read);
        Ok(())
    }

    fn keep(&self, bytes: usize) -> Res<()> {
        self.asked.set(0);
        self.spend(bytes)
    }

    fn buffer(&self, from: &Json) -> Res<&[u8]> {
        let data = match from.get("buffer").index().and_then(|i| self.buffers.get(i)) {
            Some(Buffer::Chunk(r)) => &self.file[r.clone()],
            Some(Buffer::Own(v)) => v,
            Some(Buffer::File(name)) => return fail(MISSING, name),
            Some(Buffer::None) => return fail(BROKEN, "a buffer has no data"),
            None => return fail(BROKEN, "a bufferView has no buffer"),
        };
        let start = from.get("byteOffset").index().unwrap_or(0);
        let len = from
            .get("byteLength")
            .index()
            .ok_or("a bufferView is broken")?;
        match data.get(start..start.saturating_add(len)) {
            Some(d) => Ok(d),
            None => fail(TRUNCATED, "a bufferView is out of its buffer"),
        }
    }

    /// The bytes and the stride of a bufferView
    fn view(&self, i: usize) -> Res<Strided<'_>> {
        let v = self.root.get("bufferViews").at(i);
        let stride = v.get("byteStride").index().unwrap_or(0);
        if let Some(Some(data)) = self.unpacked.get(i) {
            return Ok((data, stride));
        }
        Ok((self.buffer(v)?, stride))
    }

    /// The file that `view` gives a part of
    fn whole(&self, i: usize) -> Option<&Rc<Vec<u8>>> {
        if let Some(Some(data)) = self.unpacked.get(i) {
            return Some(data);
        }
        let v = self.root.get("bufferViews").at(i);
        match self.buffers.get(v.get("buffer").index()?)? {
            Buffer::Chunk(_) => Some(&self.file),
            Buffer::Own(data) => Some(data),
            _ => None,
        }
    }

    /// Numbers of 4 bytes, without a copy if that is possible
    fn words<T: Word>(&self, a: &Json, bytes: &[u8]) -> Array<T> {
        let whole = a.get("bufferView").index().and_then(|v| self.whole(v));
        whole.map_or_else(Array::default, |w| Array::part(w, bytes))
    }

    fn unpack(&mut self) -> Res<()> {
        let mut all = vec![];
        for v in self.root.get("bufferViews").items() {
            let e = packed(v);
            if e.is_null() {
                all.push(None);
                continue;
            }
            let count = e.get("count").index().unwrap_or(0);
            let stride = e.get("byteStride").index().unwrap_or(0);
            self.spend(count.saturating_mul(stride.max(4)))?;
            all.push(match self.buffer(e) {
                Ok(data) => {
                    let (mode, filter) = (e.get("mode").str(), e.get("filter").str());
                    let data = meshopt::decode(data, count, stride, mode, filter);
                    Some(Rc::new(data.ok_or("the meshopt data is broken")?))
                }
                Err(e) if e.code == MISSING => None,
                Err(e) => return Err(e),
            });
        }
        self.unpacked = all;
        Ok(())
    }

    fn images(&self, scene: &mut Scene) -> Res<()> {
        for (i, img) in self.root.get("images").items().iter().enumerate() {
            let at = img.get("uri").str();
            let mut image = Image {
                name: img.get("name").str().into(),
                mime: img.get("mimeType").str().into(),
                ..Image::default()
            };
            if at.starts_with("data:") {
                let (mime, bytes) = uri::data(at).ok_or("a data URI is broken")?;
                image.bytes = bytes;
                if image.mime.is_empty() {
                    image.mime = mime;
                }
            } else if !at.is_empty() {
                image.file = uri::file(at);
            } else if let Some(v) = img.get("bufferView").index() {
                match self.view(v) {
                    Ok((data, _)) => {
                        self.spend(data.len())?;
                        image.bytes = data.to_vec();
                    }
                    // `needs` has already named the file.
                    Err(e) if e.code == MISSING => {}
                    Err(e) => return Err(e),
                }
            }
            if image.name.is_empty() {
                image.name = match image.file.rsplit(['/', '\\']).next() {
                    Some(n) if !n.is_empty() => n.into(),
                    _ => ["image ", &i.to_string()].concat(),
                };
            }
            if at.starts_with("data:") {
                self.spend(image.bytes.len())?;
            }
            scene.images.push(image);
        }
        Ok(())
    }

    /// Gives the splats of every mesh.
    fn meshes(&self, scene: &mut Scene) -> Res<Vec<Vec<Splats>>> {
        for m in self.root.get("materials").items() {
            let m = material(&self.root, m, scene.images.len());
            scene.materials.push(m);
        }
        let mut missing = String::new();
        let mut clouds = vec![];
        for m in self.root.get("meshes").items() {
            let first = scene.primitives.len();
            let mut own: Vec<Splats> = vec![];
            for p in m.get("primitives").items() {
                match self.splats(p) {
                    Ok(Some(s)) => {
                        own.push(s);
                        continue;
                    }
                    Ok(None) => {}
                    Err(e) if e.code == MISSING => {
                        missing = e.detail;
                        continue;
                    }
                    Err(e) => return Err(e),
                }
                match self.primitive(p) {
                    Ok(Some(g)) => {
                        let material = p.get("material").index();
                        scene.primitives.push(Primitive {
                            geometry: g,
                            material: material.filter(|i| *i < scene.materials.len()),
                        });
                    }
                    Ok(None) => {}
                    // The rest can still be shown.
                    Err(e) if e.code == MISSING => missing = e.detail,
                    Err(e) => return Err(e),
                }
            }
            scene.meshes.push(Mesh {
                primitives: first..scene.primitives.len(),
                weights: numbers(m.get("weights")),
            });
            clouds.push(own);
        }
        let none = scene.primitives.is_empty() && clouds.iter().all(Vec::is_empty);
        if none && !missing.is_empty() {
            return fail(MISSING, &missing);
        }
        Ok(clouds)
    }

    /// The splats of a primitive. `None` when it is something else.
    fn splats(&self, p: &Json) -> Res<Option<Splats>> {
        let e = p.get("extensions").get("KHR_gaussian_splatting");
        if e.is_null() {
            return Ok(None);
        }
        let linear = e.get("colorSpace").str() == "lin_rec709_display";
        let packed = e.get("extensions").get(splats::EXTENSION);
        if !packed.is_null() {
            let read = |name: &str| -> Res<Vec<u32>> {
                let Some(view) = packed.get(name).index() else {
                    return Ok(vec![]);
                };
                let data = self.view(view)?.0;
                self.spend(data.len())?;
                let whole = self.whole(view);
                Ok(whole.map_or_else(Vec::new, |w| Array::part(w, data).into_vec()))
            };
            let out = Splats {
                data: read("data")?,
                shine: read("shine")?,
                degree: packed.get("degree").index().unwrap_or(0),
                linear,
            };
            let each = splats::SHINE.get(out.degree).ok_or("a splat is broken")?;
            let whole = out.data.len().is_multiple_of(splats::WIDTH);
            if !whole || out.shine.len() != out.len() * each {
                return fail(BROKEN, "the splats do not fit together");
            }
            return Ok(Some(out));
        }
        if !e.get("extensions").entries().is_empty() {
            return fail(FORMAT, "the splats are compressed in an unknown way");
        }
        let at = |name: &str| {
            let name = ["KHR_gaussian_splatting:", name].concat();
            p.get("attributes").get(&name).index()
        };
        let place = p.get("attributes").get("POSITION").index();
        let (Some(place), Some(turn), Some(size), Some(opacity), Some(flat)) = (
            place,
            at("ROTATION"),
            at("SCALE"),
            at("OPACITY"),
            at("SH_DEGREE_0_COEF_0"),
        ) else {
            // As points, it is what readers without this extension show.
            return Ok(None);
        };
        // A degree counts when all of it is there.
        let mut shine: Vec<usize> = vec![];
        for (degree, count) in [(1, 3), (2, 5), (3, 7)] {
            let name = |n: usize| format!("SH_DEGREE_{degree}_COEF_{n}");
            let all: Option<Vec<usize>> = (0..count).map(|n| at(&name(n))).collect();
            match all {
                Some(all) => shine.extend(all),
                None => break,
            }
        }
        let degree = splats::COEFFICIENTS.iter().position(|n| *n == shine.len());
        let degree = degree.unwrap_or_default();
        self.asked.set(0);

        let places = self.floats(place, 3)?;
        let turns = self.floats(turn, 4)?;
        let sizes = self.floats(size, 3)?;
        let opacities = self.floats(opacity, 1)?;
        let flat = self.floats(flat, 3)?;
        let shine: Res<Vec<Vec<f32>>> = shine.iter().map(|a| self.floats(*a, 3)).collect();
        let shine = shine?;
        let count = places.len() / 3;
        let same = |v: &Vec<f32>, parts: usize| v.len() == count * parts;
        if !same(&turns, 4)
            || !same(&sizes, 3)
            || !same(&opacities, 1)
            || !shine.iter().chain([&flat]).all(|v| same(v, 3))
        {
            return fail(BROKEN, "the splats do not fit together");
        }
        self.ask(count * (splats::WIDTH + splats::SHINE[degree]) * 4)?;
        let mut out = Splats::new(degree, count);
        out.linear = linear;
        let three = |v: &[f32], i: usize| [v[i * 3], v[i * 3 + 1], v[i * 3 + 2]];
        let mut own = vec![];
        for (i, opacity) in opacities.into_iter().enumerate() {
            own.clear();
            own.extend(shine.iter().map(|v| three(v, i)));
            let turn = turns.as_chunks().0[i];
            let splat = Splat {
                place: three(&places, i),
                rotation: turn,
                size: three(&sizes, i).map(|v| v.abs().log2()),
                color: three(&flat, i).map(|v| 0.5 + splats::FLAT * v),
                opacity,
            };
            out.add(&splat, &own);
        }
        self.keep((out.data.len() + out.shine.len()) * 4)?;
        Ok(Some(out))
    }

    /// Brings all splats together, because they can only be drawn in one order. Every place of a
    /// mesh is a part of its own.
    fn gather(&self, scene: &mut Scene, mut clouds: Vec<Vec<Splats>>) -> Res<()> {
        let parts: Vec<(usize, usize)> = scene
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.shown)
            .filter_map(|(i, n)| Some((i, n.mesh?)))
            .filter(|(_, m)| clouds[*m].iter().any(|c| !c.is_empty()))
            .collect();
        if parts.len() > 1 << 16 {
            return fail(TOO_LARGE, "too many nodes have splats");
        }
        let linear = clouds.iter().flatten().all(|c| c.linear);
        scene.splat_nodes = parts.iter().map(|(node, _)| *node).collect();
        if let [(_, mesh)] = parts[..]
            && clouds[mesh].len() == 1
        {
            // The common case, without a copy
            scene.splats = clouds[mesh].remove(0);
            return Ok(());
        }
        for (part, (_, mesh)) in parts.iter().enumerate() {
            for c in &clouds[*mesh] {
                self.spend((c.data.len() + c.shine.len()) * 4)?;
                scene.splats.append(c, part as u16);
            }
        }
        scene.splats.linear = linear;
        Ok(())
    }

    fn primitive(&self, p: &Json) -> Res<Option<Geometry>> {
        self.asked.set(0);
        let draco = p.get("extensions").get("KHR_draco_mesh_compression");
        let draco = draco.get("bufferView").index();
        let job = draco.and_then(|view| self.draco.iter().find(|d| d.view == view));
        if let Some(job) = job
            && job.decoded.is_none()
        {
            // Says which file is missing, if that is why.
            self.view(job.view)?;
            return fail(BROKEN, "the Draco data was not decoded");
        }
        let accessors = self.root.get("accessors");
        let read = |name: &str, want: usize, used: Option<&[u32]>| -> Res<Array<f32>> {
            let Some(at) = p.get("attributes").get(name).index() else {
                return Ok(Array::default());
            };
            if let Some(job) = job
                && let Some(d) = &job.decoded
            {
                let mut start = 0usize;
                for (k, _, parts) in &job.attributes {
                    let len = d.points.saturating_mul(*parts);
                    if k == name {
                        let values = d.values.get(start..start.saturating_add(len));
                        let values = values.ok_or("the Draco data is broken")?;
                        self.ask(d.points.saturating_mul(want * 4))?;
                        let max = scale(accessors.at(at));
                        if *parts == want && max == 1.0 {
                            let all = Array::shared(&d.values, start..start + len);
                            return Ok(all.unwrap_or_default());
                        }
                        return Ok(widen(values, *parts, want, max).into());
                    }
                    start = start.saturating_add(len);
                }
            }
            self.floats_of(at, want, used)
        };
        let at = |name: &str| p.get("attributes").get(name).index();
        let some_used = job.is_none() && p.get("indices").index().is_some();
        let (mut positions, count) = match at("POSITION") {
            Some(a) if some_used => (Array::default(), self.count(a, 3)?),
            _ => {
                let all = read("POSITION", 3, None)?;
                let count = all.len() / 3;
                (all, count)
            }
        };
        if count == 0 {
            return Ok(None);
        }
        let mode = p.get("mode").index().unwrap_or(4);
        let raw = match (
            job.and_then(|j| j.decoded.as_ref()),
            p.get("indices").index(),
        ) {
            (Some(d), _) => {
                self.ask(d.indices.len() * 4)?;
                Array::shared(&d.indices, 0..d.indices.len()).unwrap_or_default()
            }
            (None, Some(a)) => self.indices(a)?,
            // The vertices in their order, which needs no list
            (None, None) if matches!(mode, 0 | 1 | 4) => Array::default(),
            (None, None) => {
                self.ask(count * 4)?;
                (0..count as u32).collect::<Vec<u32>>().into()
            }
        };
        let listed = !raw.is_empty() || job.is_some() || p.get("indices").index().is_some();
        if !all_below(&raw, count) {
            return fail(BROKEN, "an index is out of the vertices");
        }
        self.ask(raw.len().saturating_mul(match mode {
            2 | 3 => 8,
            5 | 6 => 12,
            _ => 0,
        }))?;
        let (mode, mut indices) = simple(mode, raw);
        let corners = if listed { indices.len() } else { count };
        if corners <= mode as usize {
            return Ok(None);
        }
        // Some files give every part of a model the vertices of the whole model. To read all of them
        // for each part takes far longer than the rest.
        let mut used = None;
        if some_used {
            if corners < count {
                self.ask(renumber_cost(&indices))?;
                used = Some(renumber(indices.to_mut()));
            }
            positions = read("POSITION", 3, used.as_deref())?;
        }
        let used = used.as_deref();
        let kept = used.map_or(count, <[u32]>::len);
        // Only the shape has to be right. Without the others the model is still worth a look.
        let some = |name: &str, want: usize| -> Res<Array<f32>> {
            let all = at(name).map(|a| accessors.at(a).get("count").index());
            if used.is_some() && all != Some(Some(count)) {
                return Ok(Array::default());
            }
            match read(name, want, used) {
                Ok(v) if v.len() == kept * want => Ok(v),
                Err(e) if e.code == TOO_LARGE => Err(e),
                _ => Ok(Array::default()),
            }
        };
        let mut g = Geometry {
            mode,
            normals: some("NORMAL", 3)?,
            uvs: some("TEXCOORD_0", 2)?,
            uvs1: some("TEXCOORD_1", 2)?,
            colors: some("COLOR_0", 4)?,
            joints: some("JOINTS_0", 4)?,
            weights: some("WEIGHTS_0", 4)?,
            positions,
            indices,
            ..Geometry::default()
        };
        if g.joints.is_empty() || g.weights.is_empty() {
            (g.joints, g.weights) = (Array::default(), Array::default());
        } else {
            strongest(&mut g, &some("JOINTS_1", 4)?, &some("WEIGHTS_1", 4)?);
        }
        for t in p.get("targets").items() {
            let read = |name: &str| match t.get(name).index() {
                Some(a) => self.floats_of(a, 3, used),
                None => Ok(Array::default()),
            };
            let asked = self.asked.get();
            let (moved, normals) = (read("POSITION")?, read("NORMAL")?);
            self.ask(kept * 28)?;
            let target = Target::new(&moved, &normals, kept);
            self.asked.set(asked + target.at.len() * 28);
            g.targets.push(target);
        }
        g.drop_unused();
        self.keep(g.bytes())?;
        Ok(Some(g))
    }

    fn nodes(&self, scene: &mut Scene) -> Res<()> {
        let list = self.root.get("nodes").items();
        for n in list {
            let matrix = n.get("matrix");
            scene.nodes.push(Node {
                parent: None,
                local: Trs {
                    translation: Vec3::from(n.get("translation").floats([0.0; 3])),
                    rotation: unit(Quat::from_array(
                        n.get("rotation").floats([0.0, 0.0, 0.0, 1.0]),
                    )),
                    scale: Vec3::from(n.get("scale").floats([1.0; 3])),
                },
                matrix: (!matrix.is_null())
                    .then(|| Mat4::from_cols_array(&matrix.floats(Mat4::IDENTITY.to_cols_array()))),
                mesh: n.get("mesh").index().filter(|m| *m < scene.meshes.len()),
                skin: n.get("skin").index(),
                weights: numbers(n.get("weights")),
                shown: false,
                moved: None,
            });
        }
        for (i, n) in list.iter().enumerate() {
            for c in n.get("children").items() {
                let child = c.index().and_then(|c| scene.nodes.get_mut(c));
                if let Some(child) = child
                    && child.parent.replace(i).is_some()
                {
                    return fail(BROKEN, "a node has two parents");
                }
            }
        }
        // Parents first. Nodes in a loop have no way in, so they never get here.
        let free = |i: &usize| scene.nodes[*i].parent.is_none();
        let mut stack: Vec<usize> = (0..list.len()).filter(free).rev().collect();
        while let Some(i) = stack.pop() {
            scene.order.push(i);
            let children = list[i].get("children").items().iter().rev();
            stack.extend(children.filter_map(|c| c.index().filter(|c| *c < list.len())));
        }
        if scene.order.len() != list.len() {
            return fail(BROKEN, "the nodes form a loop");
        }
        let first = self.root.get("scene").index().unwrap_or(0);
        let chosen = self.root.get("scenes").at(first).get("nodes");
        if chosen.items().is_empty() {
            scene.nodes.iter_mut().for_each(|n| n.shown = true);
        }
        for i in chosen.items().iter().filter_map(Json::index) {
            if let Some(n) = scene.nodes.get_mut(i) {
                n.shown = true;
            }
        }
        for i in scene.order.clone() {
            if let Some(p) = scene.nodes[i].parent {
                scene.nodes[i].shown |= scene.nodes[p].shown;
            }
        }
        Ok(())
    }

    fn skins(&self, scene: &mut Scene) -> Res<()> {
        for s in self.root.get("skins").items() {
            let joints: Vec<usize> = s
                .get("joints")
                .items()
                .iter()
                .filter_map(|j| j.index().filter(|j| *j < scene.nodes.len()))
                .collect();
            self.asked.set(0);
            let inverse = match s.get("inverseBindMatrices").index() {
                Some(a) => match self.floats(a, 16) {
                    Err(e) if e.code == MISSING => vec![],
                    other => other?,
                },
                None => vec![],
            };
            let inverse = inverse.as_chunks::<16>().0;
            self.ask(joints.len().saturating_mul(64))?;
            scene.skins.push(Skin {
                inverse: (0..joints.len())
                    .map(|i| inverse.get(i).map_or(Mat4::IDENTITY, Mat4::from_cols_array))
                    .collect(),
                joints,
            });
            self.keep(scene.skins.last().map_or(0, |s| s.joints.len() * 64))?;
        }
        for n in &mut scene.nodes {
            n.skin = n
                .skin
                .filter(|s| scene.skins.get(*s).is_some_and(|s| !s.joints.is_empty()));
        }
        // A joint out of range would read the matrix of another skin.
        let mut least = vec![f32::INFINITY; scene.meshes.len()];
        for n in &scene.nodes {
            if let (Some(m), Some(s)) = (n.mesh, n.skin) {
                least[m] = least[m].min(scene.skins[s].joints.len() as f32);
            }
        }
        for (mesh, max) in scene.meshes.iter().zip(least) {
            for p in mesh.primitives.clone().filter(|_| max.is_finite()) {
                for j in scene.primitives[p].geometry.joints.to_mut() {
                    if !(0.0..max).contains(j) {
                        *j = 0.0;
                    }
                }
            }
        }
        Ok(())
    }

    fn animations(&self, scene: &mut Scene) -> Res<()> {
        for a in self.root.get("animations").items() {
            let mut out = Animation {
                name: a.get("name").str().into(),
                ..Animation::default()
            };
            let mut size = 0usize;
            self.asked.set(0);
            for c in a.get("channels").items() {
                let target = c.get("target");
                let node = target.get("node").index();
                let Some(node) = node.filter(|n| *n < scene.nodes.len()) else {
                    continue;
                };
                let (path, parts) = match target.get("path").str() {
                    "translation" => (Path::Translation, 3),
                    "rotation" => (Path::Rotation, 4),
                    "scale" => (Path::Scale, 3),
                    "weights" => (Path::Weights, 1),
                    _ => continue,
                };
                let s = a
                    .get("samplers")
                    .at(c.get("sampler").index().unwrap_or(usize::MAX));
                let (Some(input), Some(output)) = (s.get("input").index(), s.get("output").index())
                else {
                    continue;
                };
                let (times, values) = match (self.floats(input, 1), self.floats(output, parts)) {
                    (Ok(t), Ok(v)) => (t, v),
                    (Err(e), _) | (_, Err(e)) if e.code == MISSING => continue,
                    (Err(e), _) | (_, Err(e)) => return Err(e),
                };
                let curve = match s.get("interpolation").str() {
                    "STEP" => Curve::Step,
                    "CUBICSPLINE" => Curve::Cubic,
                    _ => Curve::Linear,
                };
                let bytes = (times.len() + values.len()) * 4;
                if let Some(t) = Track::new(node, path, curve, times, values) {
                    size += bytes;
                    out.duration = out.duration.max(t.end());
                    out.tracks.push(t);
                }
            }
            self.keep(size)?;
            if !out.tracks.is_empty() {
                scene.animations.push(out);
            }
        }
        Ok(())
    }

    /// How many elements an accessor has, which must be of `want` numbers each
    fn count(&self, i: usize, want: usize) -> Res<usize> {
        let a = self.root.get("accessors").at(i);
        if parts(a)? != want {
            return fail(BROKEN, "an accessor has the wrong type");
        }
        let kind = a.get("componentType").index().unwrap_or(0);
        Ok(self.elements(a, want, kind)?.0)
    }

    /// `want` numbers for every element. A color without alpha gets 1.
    fn floats(&self, i: usize, want: usize) -> Res<Vec<f32>> {
        self.floats_of(i, want, None).map(Array::into_vec)
    }

    /// Like `floats`, but only of the elements in `used`. Those that are not there are 0.
    fn floats_of(&self, i: usize, want: usize, used: Option<&[u32]>) -> Res<Array<f32>> {
        let a = self.root.get("accessors").at(i);
        let parts = parts(a)?;
        if parts != want && (want, parts) != (4, 3) {
            return fail(BROKEN, "an accessor has the wrong type");
        }
        let kind = a.get("componentType").index().unwrap_or(0);
        let max = scale(a);
        let (count, data) = self.elements(a, parts, kind)?;
        if let Some(used) = used {
            self.ask(used.len() * want * 4)?;
            let mut out = Vec::with_capacity(used.len() * want);
            if !a.get("sparse").is_null() {
                let all = self.floats(i, want)?;
                for at in used {
                    let v = all
                        .as_slice()
                        .get(*at as usize * want..)
                        .unwrap_or_default();
                    out.extend((0..want).map(|p| v.get(p).copied().unwrap_or(0.0)));
                }
                return Ok(out.into());
            }
            for at in used {
                let at = *at as usize;
                match data.filter(|_| at < count) {
                    Some((data, stride)) => {
                        let v = &data[at * stride..];
                        out.extend((0..want).map(|p| match p < parts {
                            true if max > 1.0 => (number(v, p, kind) / max).max(-1.0),
                            true => number(v, p, kind),
                            false => 1.0,
                        }));
                    }
                    None => out.extend((0..want).map(|_| 0.0)),
                }
            }
            return Ok(out.into());
        }
        self.ask(count * want * 4)?;
        let mut out = match data {
            // The common layout, copied in one go
            Some((data, stride)) if kind == 5126 && parts == want && stride == want * 4 => {
                self.words(a, &data[..count * stride])
            }
            Some((data, stride)) => {
                let mut out = Vec::with_capacity(count * want);
                for v in data.chunks(stride).take(count) {
                    for p in 0..want {
                        out.push(if p < parts {
                            number(v, p, kind) / max
                        } else {
                            1.0
                        });
                    }
                }
                if max > 1.0 {
                    out.iter_mut().for_each(|v| *v = v.max(-1.0));
                }
                out.into()
            }
            None => vec![0.0; count * want].into(),
        };
        let sparse = a.get("sparse");
        if let Some(n) = sparse.get("count").index() {
            let (at, values) = self.sparse(sparse, n, count, parts, kind)?;
            let out = out.to_mut();
            for (k, at) in at.into_iter().enumerate() {
                // Checked before the multiplication, which goes around in 32 bits.
                let at = Some(at as usize).filter(|at| *at < count);
                let at = at.ok_or("a sparse index is out of range")?;
                let to = &mut out[at * want..(at + 1) * want];
                for (p, to) in to.iter_mut().enumerate() {
                    if p < parts {
                        *to = (number(values, k * parts + p, kind) / max).max(if max > 1.0 {
                            -1.0
                        } else {
                            f32::MIN
                        });
                    }
                }
            }
        }
        Ok(out)
    }

    fn sparse(
        &self,
        s: &Json,
        n: usize,
        count: usize,
        parts: usize,
        kind: usize,
    ) -> Res<(Vec<u32>, &[u8])> {
        if n > count {
            return fail(BROKEN, "a sparse accessor changes more than there is");
        }
        self.ask(n * 4)?;
        let part = |j: &Json, kind: usize, parts: usize| -> Res<&[u8]> {
            let view = j
                .get("bufferView")
                .index()
                .ok_or("a sparse accessor is broken")?;
            let start = j.get("byteOffset").index().unwrap_or(0);
            let len = n.saturating_mul(size(kind)? * parts);
            let data = self.view(view)?.0;
            Ok(data
                .get(start..start.saturating_add(len))
                .ok_or("a sparse accessor is out of its bufferView")?)
        };
        let i = s.get("indices");
        let index_kind = i.get("componentType").index().unwrap_or(0);
        if !matches!(index_kind, 5121 | 5123 | 5125) {
            return fail(BROKEN, "a sparse accessor has the wrong type");
        }
        let at = part(i, index_kind, 1)?;
        let at = (0..n).map(|k| integer(at, k, index_kind)).collect();
        Ok((at, part(s.get("values"), kind, parts)?))
    }

    /// How many elements, and the bytes with their stride. `None` stands for zeros.
    fn elements(&self, a: &Json, parts: usize, kind: usize) -> Res<(usize, Option<Strided<'_>>)> {
        let count = a.get("count").index().ok_or("an accessor is broken")?;
        if count.saturating_mul(parts * 4) > MAX_BYTES {
            // Broken files have wild counts as well, but then the data is not there either.
            return fail(TOO_LARGE, "an accessor takes more than 1 GB of memory");
        }
        let bytes = size(kind)? * parts;
        let Some(v) = a.get("bufferView").index() else {
            return Ok((count, None));
        };
        let (data, stride) = self.view(v)?;
        let stride = if stride == 0 { bytes } else { stride };
        if stride < bytes {
            return fail(BROKEN, "a byteStride is smaller than its elements");
        }
        let start = a.get("byteOffset").index().unwrap_or(0);
        let need = match count {
            0 => 0,
            n => (n - 1).saturating_mul(stride).saturating_add(bytes),
        };
        match data.get(start..) {
            Some(d) if need <= d.len() => Ok((count, Some((d, stride)))),
            _ => fail(BROKEN, "an accessor is out of its bufferView"),
        }
    }

    fn indices(&self, i: usize) -> Res<Array<u32>> {
        let a = self.root.get("accessors").at(i);
        let kind = a.get("componentType").index().unwrap_or(0);
        if parts(a)? != 1 || !matches!(kind, 5121 | 5123 | 5125) {
            return fail(BROKEN, "the indices have the wrong type");
        }
        let (count, data) = self.elements(a, 1, kind)?;
        self.ask(count * 4)?;
        let mut out: Array<u32> = match data {
            Some((d, 4)) if kind == 5125 => self.words(a, &d[..count * 4]),
            Some((d, stride)) => (d.chunks(stride).take(count))
                .map(|v| integer(v, 0, kind))
                .collect::<Vec<u32>>()
                .into(),
            None => vec![0; count].into(),
        };
        let sparse = a.get("sparse");
        if let Some(n) = sparse.get("count").index() {
            let (at, values) = self.sparse(sparse, n, count, 1, kind)?;
            let out = out.to_mut();
            for (k, at) in at.into_iter().enumerate() {
                *out.get_mut(at as usize)
                    .ok_or("a sparse index is out of range")? = integer(values, k, kind);
            }
        }
        Ok(out)
    }
}

/// Whether all of them are below `count`. Two at a time: one that is too large leaves the highest bit of
/// its half set, by itself or when it is taken from the last one.
fn all_below(indices: &[u32], count: usize) -> bool {
    let Some(last) = count.checked_sub(1).filter(|n| *n < 1 << 31) else {
        return indices.is_empty();
    };
    let last = (last as u64) << 32 | last as u64;
    indices.chunks(STEP).all(|some| some_below(some, last))
}

/// `last` is there twice.
#[inline(never)]
fn some_below(indices: &[u32], last: u64) -> bool {
    const TOP: u64 = 0x8000_0000_8000_0000;
    let (rows, rest) = indices.as_chunks::<8>();
    let mut over = 0;
    for row in rows {
        for pair in bytes(row).as_chunks::<8>().0 {
            let pair = u64::from_le_bytes(*pair);
            over |= pair | last.wrapping_sub(pair);
        }
    }
    over & TOP == 0 && rest.iter().all(|i| *i <= last as u32)
}

fn numbers(j: &Json) -> Vec<f32> {
    j.items().iter().map(|v| v.num().unwrap_or(0.0)).collect()
}

fn size(kind: usize) -> Res<usize> {
    match kind {
        5120 | 5121 => Ok(1),
        5122 | 5123 => Ok(2),
        5125 | 5126 => Ok(4),
        _ => fail(BROKEN, "an accessor has an unknown component type"),
    }
}

fn parts(a: &Json) -> Res<usize> {
    match a.get("type").str() {
        "SCALAR" => Ok(1),
        "VEC2" => Ok(2),
        "VEC3" => Ok(3),
        "VEC4" => Ok(4),
        "MAT4" => Ok(16),
        _ => fail(BROKEN, "an accessor has an unknown type"),
    }
}

/// What to divide the numbers of an accessor by
fn scale(a: &Json) -> f32 {
    match a.get("componentType").index() {
        Some(_) if !a.get("normalized").is_true() => 1.0,
        Some(5120) => 127.0,
        Some(5121) => 255.0,
        Some(5122) => 32767.0,
        Some(5123) => 65535.0,
        _ => 1.0,
    }
}

/// Number `p` of an element. The caller has checked that it is there.
fn number(v: &[u8], p: usize, kind: usize) -> f32 {
    match kind {
        5120 => v[p] as i8 as f32,
        5122 => i16::from_le_bytes([v[p * 2], v[p * 2 + 1]]) as f32,
        5126 => f32::from_bits(integer(v, p, 5125)),
        _ => integer(v, p, kind) as f32,
    }
}

fn integer(v: &[u8], p: usize, kind: usize) -> u32 {
    match kind {
        5121 => v[p] as u32,
        5123 => u16::from_le_bytes([v[p * 2], v[p * 2 + 1]]) as u32,
        5125 => {
            let i = p * 4;
            u32::from_le_bytes([v[i], v[i + 1], v[i + 2], v[i + 3]])
        }
        _ => u32::MAX,
    }
}

/// From `parts` to `want` numbers per vertex, divided by `max`
fn widen(values: &[f32], parts: usize, want: usize, max: f32) -> Vec<f32> {
    if parts == 0 {
        return vec![];
    }
    let mut all = Vec::with_capacity(values.len() / parts * want);
    for v in values.chunks_exact(parts) {
        all.extend((0..want).map(|p| v.get(p).map_or(1.0, |v| v / max)));
    }
    all
}

/// Turns strips, fans and loops into plain triangles and lines.
fn simple(mode: usize, i: Array<u32>) -> (Mode, Array<u32>) {
    match mode {
        0 => (Mode::Points, i),
        1 => {
            let mut i = i;
            i.truncate(i.len() / 2 * 2);
            (Mode::Lines, i)
        }
        2 | 3 => {
            let mut out: Vec<u32> = i.windows(2).flatten().copied().collect();
            if let (2, Some(a), Some(b)) = (mode, i.last(), i.first()) {
                out.extend([*a, *b]);
            }
            (Mode::Lines, out.into())
        }
        5 => {
            let turn = |(k, t): (usize, &[u32])| match k % 2 {
                0 => [t[0], t[1], t[2]],
                _ => [t[1], t[0], t[2]],
            };
            (
                Mode::Triangles,
                (i.windows(3).enumerate().flat_map(turn))
                    .collect::<Vec<u32>>()
                    .into(),
            )
        }
        6 => {
            let rest = i.get(1..).unwrap_or(&[]);
            let fan = rest.windows(2).flat_map(|t| [i[0], t[0], t[1]]);
            (Mode::Triangles, fan.collect::<Vec<u32>>().into())
        }
        _ => {
            let n = i.len() / 3 * 3;
            let mut i = i;
            i.truncate(n);
            (Mode::Triangles, i)
        }
    }
}

/// Up to 8 joints per vertex can be in a file. The 4 that pull the most are kept, and made to add up to 1.
fn strongest(g: &mut Geometry, joints: &[f32], weights: &[f32]) {
    let more = joints.len() == g.joints.len() && weights.len() == g.weights.len();
    let rows = g.joints.to_mut().as_chunks_mut::<4>().0.iter_mut();
    let weights_of = g.weights.to_mut().as_chunks_mut::<4>().0;
    for (i, (j, w)) in rows.zip(weights_of).enumerate() {
        if more {
            let mut all: Vec<(f32, f32)> = (0..4).map(|k| (w[k], j[k])).collect();
            all.extend((0..4).map(|k| (weights[i * 4 + k], joints[i * 4 + k])));
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            for k in 0..4 {
                (w[k], j[k]) = all[k];
            }
        }
        let sum: f32 = w.iter().sum();
        if sum > 0.0 {
            w.iter_mut().for_each(|w| *w /= sum);
        } else {
            *w = [1.0, 0.0, 0.0, 0.0];
        }
    }
}

fn material(root: &Json, m: &Json, images: usize) -> Material {
    let d = Material::default();
    let tex = |t: &Json| -> Option<Map> {
        let transform = t.get("extensions").get("KHR_texture_transform");
        let set = transform.get("texCoord").index();
        let set = set.or(t.get("texCoord").index()).unwrap_or(0);
        let [ox, oy] = transform.get("offset").floats([0.0; 2]);
        let [sx, sy] = transform.get("scale").floats([1.0; 2]);
        let (s, c) = transform.get("rotation").num().unwrap_or(0.0).sin_cos();

        let t = root.get("textures").at(t.get("index").index()?);
        let sampler = t
            .get("sampler")
            .index()
            .map_or(&Json::Null, |i| root.get("samplers").at(i));
        let or = |k: &str, v: u32| sampler.get(k).index().map_or(v, |n| n as u32);
        let ext = t.get("extensions");
        let better = ["KHR_texture_basisu", "EXT_texture_webp", "EXT_texture_avif"]
            .iter()
            .find_map(|name| ext.get(name).get("source").index());
        Some(Map {
            texture: TexRef {
                image: better.or(t.get("source").index()).filter(|i| *i < images)?,
                mag: or("magFilter", glow::LINEAR),
                min: or("minFilter", glow::LINEAR_MIPMAP_LINEAR),
                wrap_s: or("wrapS", glow::REPEAT),
                wrap_t: or("wrapT", glow::REPEAT),
            },
            second_uv: set == 1,
            matrix: [c * sx, -s * sx, s * sy, c * sy],
            offset: [ox, oy],
        })
    };
    let pbr = m.get("pbrMetallicRoughness");
    let ext = m.get("extensions");
    let strength = ext
        .get("KHR_materials_emissive_strength")
        .get("emissiveStrength")
        .num()
        .unwrap_or(1.0);
    let coat = ext.get("KHR_materials_clearcoat");
    let glass = ext.get("KHR_materials_transmission");
    let volume = ext.get("KHR_materials_volume");
    let distance = volume.get("attenuationDistance").num();
    let mut out = Material {
        ior: ext
            .get("KHR_materials_ior")
            .get("ior")
            .num()
            .filter(|v| (0.0..1e6).contains(v))
            .unwrap_or(d.ior),
        glass: [
            glass.get("transmissionFactor").num().unwrap_or(0.0),
            volume.get("thicknessFactor").num().unwrap_or(0.0),
            distance.filter(|v| *v > 1e-30).map_or(0.0, f32::recip),
        ],
        tint: volume.get("attenuationColor").floats(d.tint),
        coat: [
            coat.get("clearcoatFactor").num().unwrap_or(0.0),
            coat.get("clearcoatRoughnessFactor").num().unwrap_or(0.0),
            coat.get("clearcoatNormalTexture")
                .get("scale")
                .num()
                .unwrap_or(1.0),
        ],
        name: m.get("name").str().into(),
        color: pbr.get("baseColorFactor").floats(d.color),
        metalness: pbr.get("metallicFactor").num().unwrap_or(1.0),
        roughness: pbr.get("roughnessFactor").num().unwrap_or(1.0),
        specular: None,
        emissive: m
            .get("emissiveFactor")
            .floats(d.emissive)
            .map(|v| v * strength),
        normal_scale: m.get("normalTexture").get("scale").num().unwrap_or(1.0),
        ao_strength: m
            .get("occlusionTexture")
            .get("strength")
            .num()
            .unwrap_or(1.0),
        alpha: match m.get("alphaMode").str() {
            "BLEND" => Alpha::Blend,
            "MASK" => Alpha::Mask,
            _ => Alpha::Opaque,
        },
        cutoff: m.get("alphaCutoff").num().unwrap_or(0.5),
        double_sided: m.get("doubleSided").is_true(),
        unlit: !ext.get("KHR_materials_unlit").is_null(),
        maps: [
            tex(pbr.get("baseColorTexture")),
            tex(pbr.get("metallicRoughnessTexture")),
            tex(m.get("normalTexture")),
            tex(m.get("emissiveTexture")),
            tex(m.get("occlusionTexture")),
            tex(coat.get("clearcoatTexture")),
            tex(coat.get("clearcoatRoughnessTexture")),
            tex(coat.get("clearcoatNormalTexture")),
            tex(glass.get("transmissionTexture")),
            tex(volume.get("thicknessTexture")),
        ],
    };
    let old = ext.get("KHR_materials_pbrSpecularGlossiness");
    if !old.is_null() {
        out.color = old.get("diffuseFactor").floats([1.0; 4]);
        out.specular = Some(old.get("specularFactor").floats([1.0; 3]));
        out.roughness = old.get("glossinessFactor").num().unwrap_or(1.0);
        out.maps[0] = tex(old.get("diffuseTexture"));
        out.maps[1] = tex(old.get("specularGlossinessTexture"));
    }
    out
}
