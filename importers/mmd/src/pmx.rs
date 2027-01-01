//! The newer format

use crate::{Bone, Model, Paint, Vertex};
use miru3d_glb_writer::{Bytes, Failure, charge};

struct Reader<'a> {
    b: Bytes<'a>,
    utf8: bool,
    /// How many bytes the numbers of these things have
    vertex: u8,
    texture: u8,
    bone: u8,
}

impl Reader<'_> {
    fn text(&mut self) -> Result<String, Failure> {
        let length = self.b.u32()? as usize;
        let bytes = self.b.take(length)?;
        if self.utf8 {
            return Ok(String::from_utf8_lossy(bytes).into_owned());
        }
        let units = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c));
        Ok(char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect())
    }

    /// The number of a texture or a bone. Below 0 it is none.
    fn index(&mut self, size: u8) -> Result<Option<u32>, Failure> {
        let i = match size {
            1 => i32::from(self.b.u8()? as i8),
            2 => i32::from(self.b.u16()? as i16),
            _ => self.b.u32()? as i32,
        };
        Ok(u32::try_from(i).ok())
    }

    fn bone(&mut self) -> Result<Option<u32>, Failure> {
        self.index(self.bone)
    }

    fn count(&mut self, size: usize) -> Result<usize, Failure> {
        let count = self.b.u32()?;
        self.b.count(count, size)
    }
}

pub fn read(bytes: &[u8]) -> Result<Model, Failure> {
    let mut b = Bytes::new(bytes);
    if !b.take(4)?.eq_ignore_ascii_case(b"PMX ") {
        return Err(Failure::format("this is neither a PMX nor a PMD"));
    }
    let version = b.f32()?;
    if !(2.0..3.0).contains(&version) {
        return Err(Failure::version(format!("this is a PMX {version}")));
    }
    let count = b.u8()?;
    let &[encoding, extra, vertex, texture, material, bone, ..] = b.take(count.into())? else {
        return Err(Failure::broken("the head of the PMX is too short"));
    };
    let sizes = [vertex, texture, material, bone];
    if !sizes.iter().all(|s| matches!(s, 1 | 2 | 4)) || extra > 4 {
        return Err(Failure::broken(
            "the head of the PMX has sizes that do not exist",
        ));
    }
    let utf8 = encoding == 1;
    let mut r = Reader {
        b,
        utf8,
        vertex,
        texture,
        bone,
    };
    // Its name and a comment, each in Japanese and in English
    for _ in 0..4 {
        r.text()?;
    }

    let vertices = (0..r.count(38)?)
        .map(|_| read_vertex(&mut r, extra))
        .collect::<Result<_, _>>()?;
    let indices = (0..r.count(r.vertex.into())?)
        .map(|_| match r.vertex {
            1 => r.b.u8().map(u32::from),
            2 => r.b.u16().map(u32::from),
            _ => r.b.u32(),
        })
        .collect::<Result<_, _>>()?;
    let textures: Vec<String> = (0..r.count(4)?)
        .map(|_| r.text())
        .collect::<Result<_, _>>()?;
    let paints = (0..r.count(80)?)
        .map(|_| read_paint(&mut r, &textures))
        .collect::<Result<_, _>>()?;
    let bones = (0..r.count(28)?)
        .map(|_| read_bone(&mut r))
        .collect::<Result<_, _>>()?;
    // The rest is for motion: faces and physics.
    Ok(Model {
        format: format!("PMX {version:.1}"),
        vertices,
        indices,
        paints,
        bones,
    })
}

fn read_vertex(r: &mut Reader, extra: u8) -> Result<Vertex, Failure> {
    let (position, normal, uv) = (r.b.f32s()?, r.b.f32s()?, r.b.f32s()?);
    r.b.take(16 * usize::from(extra))?;
    let (mut bones, mut weights) = ([None; 4], [1.0, 0.0, 0.0, 0.0]);
    match r.b.u8()? {
        0 => bones[0] = r.bone()?,
        kind @ (1 | 3) => {
            (bones[0], bones[1]) = (r.bone()?, r.bone()?);
            let share = r.b.f32()?.clamp(0.0, 1.0);
            (weights[0], weights[1]) = (share, 1.0 - share);
            if kind == 3 {
                // How it keeps its thickness when it bends
                r.b.take(36)?;
            }
        }
        2 | 4 => {
            for bone in &mut bones {
                *bone = r.bone()?;
            }
            weights = r.b.f32s()?;
        }
        kind => {
            return Err(Failure::broken(format!(
                "a vertex follows its bones in the way {kind}"
            )));
        }
    }
    // How thick its outline is
    r.b.f32()?;
    Ok(Vertex {
        position,
        normal,
        uv,
        bones,
        weights,
    })
}

fn read_paint(r: &mut Reader, textures: &[String]) -> Result<Paint, Failure> {
    let (name, english) = (r.text()?, r.text()?);
    let color = r.b.f32s()?;
    // How it shines
    r.b.f32s::<4>()?;
    let ambient = r.b.f32s()?;
    // Its sides and shadows, and its outline
    r.b.take(1 + 20)?;
    let map = r.index(r.texture)?;
    let sphere = r.index(r.texture)?;
    let sphere = r.b.u8()? != 0 && sphere.is_some();
    // The shades: one of those that come with the program, or an image
    match r.b.u8()? {
        0 => drop(r.index(r.texture)?),
        _ => drop(r.b.u8()?),
    }
    r.text()?;
    // Many materials may have the same image, with a long name.
    let map = map.and_then(|i| textures.get(i as usize));
    charge(map.map_or(0, |name| 2 * name.len()))?;
    Ok(Paint {
        name: if name.is_empty() { english } else { name },
        color,
        ambient,
        map: map.cloned().filter(|f| !f.is_empty()),
        sphere,
        count: r.b.u32()?,
    })
}

fn read_bone(r: &mut Reader) -> Result<Bone, Failure> {
    let (name, english) = (r.text()?, r.text()?);
    let position = r.b.f32s()?;
    let parent = r.bone()?;
    // In which order they move
    r.b.u32()?;
    let flags = r.b.u16()?;
    let has = |bit: u16| flags & bit != 0;
    // Where it points to
    if has(0x1) {
        r.bone()?;
    } else {
        r.b.take(12)?;
    }
    // It takes over how another one moves.
    if has(0x100 | 0x200) {
        r.bone()?;
        r.b.take(4)?;
    }
    // Its own axes
    if has(0x400) {
        r.b.take(12)?;
    }
    if has(0x800) {
        r.b.take(24)?;
    }
    if has(0x2000) {
        r.b.take(4)?;
    }
    // It pulls others behind it, such as a foot its leg.
    if has(0x20) {
        r.bone()?;
        r.b.take(8)?;
        for _ in 0..r.count(2)? {
            r.bone()?;
            if r.b.u8()? != 0 {
                r.b.take(24)?;
            }
        }
    }
    Ok(Bone {
        name: if name.is_empty() { english } else { name },
        position,
        parent,
    })
}
