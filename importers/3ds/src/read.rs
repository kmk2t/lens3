//! Reads the chunks of a 3DS file. Each has a number, its length, and often other chunks inside.

use miru3d_glb_writer::{Bytes, Failure, cross, room, to_linear};

#[derive(Default)]
pub struct Map {
    pub file: String,
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    /// In degrees
    pub angle: f32,
    /// Whether the image does not start again at its edges
    pub once: bool,
}

#[derive(Default)]
pub struct Paint {
    pub name: String,
    /// Linear
    pub color: [f32; 3],
    /// These four from 0 to 1
    pub shine: f32,
    pub clear: f32,
    pub glow: f32,
    pub map: Option<Map>,
    pub glow_map: Option<Map>,
}

#[derive(Default)]
pub struct Shape {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub triangles: Vec<[u32; 3]>,
    /// For every triangle, the groups it belongs to, as bits. It is smooth together with others of
    /// one of its groups.
    pub groups: Vec<u32>,
    /// The names of materials, and for every triangle which of them it has
    pub names: Vec<String>,
    pub paints: Vec<Option<usize>>,
}

#[derive(Default)]
pub struct File {
    pub paints: Vec<Paint>,
    pub shapes: Vec<Shape>,
    pub skipped: Vec<&'static str>,
}

/// The next chunk, without its head
fn next<'a>(b: &mut Bytes<'a>) -> Result<Option<(u16, Bytes<'a>)>, Failure> {
    // Some programs leave a few bytes at the end.
    if b.left() < 6 {
        return Ok(None);
    }
    let (id, length) = (b.u16()?, b.u32()?);
    let length = (length as usize)
        .checked_sub(6)
        .ok_or_else(|| Failure::broken(format!("a chunk of the 3DS has the length {length}")))?;
    Ok(Some((id, Bytes::new(b.take(length)?))))
}

/// Up to the 0 at its end
fn text(b: &mut Bytes) -> Result<String, Failure> {
    let mut out = vec![];
    loop {
        match b.u8()? {
            0 => return Ok(String::from_utf8_lossy(&out).into_owned()),
            c => out.push(c),
        }
    }
}

pub fn read(bytes: &[u8]) -> Result<File, Failure> {
    let mut b = Bytes::new(bytes);
    if b.u16()? != 0x4d4d {
        return Err(Failure::format("this is not a 3DS file"));
    }
    let mut b = Bytes::new(bytes);
    let mut out = File::default();
    let Some((_, mut main)) = next(&mut b)? else {
        return Err(Failure::truncated("the 3DS ends in its first bytes"));
    };
    while let Some((id, mut part)) = next(&mut main)? {
        match id {
            0x3d3d => {
                while let Some((id, mut c)) = next(&mut part)? {
                    // Empty ones take only six bytes in the file.
                    room(out.paints.len() + out.shapes.len(), 700)?;
                    match id {
                        0x4000 => object(&mut c, &mut out)?,
                        0xafff => out.paints.push(paint(&mut c, &mut out.skipped)?),
                        _ => {}
                    }
                }
            }
            0xb000 => keys(&mut part, &mut out.skipped)?,
            _ => {}
        }
    }
    Ok(out)
}

fn object(b: &mut Bytes, out: &mut File) -> Result<(), Failure> {
    let name = text(b)?;
    let (mut shape, mut hidden) = (None, false);
    while let Some((id, mut c)) = next(b)? {
        match id {
            0x4100 => shape = Some(mesh(&mut c, &mut out.skipped)?),
            0x4010 => hidden = true,
            0x4600 => out.skipped.push("lights"),
            _ => {}
        }
    }
    if let Some(mut shape) = shape {
        if hidden {
            out.skipped.push("hidden");
        } else {
            shape.name = name;
            out.shapes.push(shape);
        }
    }
    Ok(())
}

fn mesh(b: &mut Bytes, skipped: &mut Vec<&'static str>) -> Result<Shape, Failure> {
    let mut out = Shape::default();
    let mut axes = None;
    while let Some((id, mut c)) = next(b)? {
        match id {
            // How it was moved, with its own axes and its middle
            0x4160 => axes = Some([c.f32s::<3>()?, c.f32s()?, c.f32s()?, c.f32s()?]),
            0x4110 => {
                let count = c.u16()?;
                out.positions = (0..count).map(|_| c.f32s()).collect::<Result<_, _>>()?;
            }
            0x4140 => {
                let count = c.u16()?;
                out.uvs = (0..count).map(|_| c.f32s()).collect::<Result<_, _>>()?;
            }
            0x4120 => {
                for _ in 0..c.u16()? {
                    let t = [c.u16()?, c.u16()?, c.u16()?];
                    // Which edges are drawn
                    c.u16()?;
                    out.triangles.push(t.map(u32::from));
                }
                out.paints = vec![None; out.triangles.len()];
                while let Some((id, mut c)) = next(&mut c)? {
                    match id {
                        0x4130 => {
                            let paint = Some(out.names.len());
                            out.names.push(text(&mut c)?);
                            for _ in 0..c.u16()? {
                                let face = c.u16()? as usize;
                                if let Some(p) = out.paints.get_mut(face) {
                                    *p = paint;
                                }
                            }
                        }
                        0x4150 => {
                            let count = c.left() / 4;
                            out.groups = (0..count).map(|_| c.u32()).collect::<Result<_, _>>()?;
                        }
                        // An image for each side of a box
                        0x4190 => skipped.push("images"),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(axes) = axes {
        mirror(&mut out, axes);
    }
    Ok(out)
}

/// The points of something that was mirrored are in the file as if its first axis had not been.
fn mirror(shape: &mut Shape, [x, y, z, middle]: [[f32; 3]; 4]) {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let across = cross(y, z);
    let size = dot(x, across);
    if size.is_nan() || size >= 0.0 {
        return;
    }
    for p in &mut shape.positions {
        let far = 2.0 * dot([0, 1, 2].map(|k| p[k] - middle[k]), across) / size;
        *p = [0, 1, 2].map(|k| p[k] - far * x[k]);
    }
    for t in &mut shape.triangles {
        t.swap(1, 2);
    }
}

/// A color, linear. Files can have one twice: as it is seen, and linear.
fn color(b: &mut Bytes) -> Result<Option<[f32; 3]>, Failure> {
    let mut found = None;
    while let Some((id, mut c)) = next(b)? {
        let seen = |v: [f32; 3]| v.map(to_linear);
        let mut bytes = || -> Result<_, Failure> {
            Ok([c.u8()?, c.u8()?, c.u8()?].map(|v| f32::from(v) / 255.0))
        };
        match id {
            0x0011 => found = Some(seen(bytes()?)),
            0x0010 => found = Some(seen(c.f32s()?)),
            0x0012 if found.is_none() => found = Some(bytes()?),
            0x0013 if found.is_none() => found = Some(c.f32s()?),
            _ => {}
        }
    }
    Ok(found)
}

/// From 0 to 1
fn percent(b: &mut Bytes) -> Result<f32, Failure> {
    let mut found = 0.0;
    while let Some((id, mut c)) = next(b)? {
        match id {
            0x0030 => found = f32::from(c.u16()?) / 100.0,
            0x0031 => found = c.f32()? / 100.0,
            _ => {}
        }
    }
    Ok(if found.is_finite() {
        found.clamp(0.0, 1.0)
    } else {
        0.0
    })
}

fn map(b: &mut Bytes) -> Result<Map, Failure> {
    let mut out = Map {
        scale: [1.0; 2],
        ..Map::default()
    };
    while let Some((id, mut c)) = next(b)? {
        match id {
            0xa300 => out.file = text(&mut c)?,
            0xa351 => out.once = c.u16()? & 0x10 != 0,
            0xa354 => out.scale[1] = c.f32()?,
            0xa356 => out.scale[0] = c.f32()?,
            0xa358 => out.offset[0] = c.f32()?,
            0xa35a => out.offset[1] = c.f32()?,
            0xa35c => out.angle = c.f32()?,
            _ => {}
        }
    }
    // A scale of 0 would show one point of the image everywhere.
    if out.scale.contains(&0.0) {
        out.scale = [1.0; 2];
    }
    Ok(out)
}

fn paint(b: &mut Bytes, skipped: &mut Vec<&'static str>) -> Result<Paint, Failure> {
    let mut out = Paint {
        color: [0.6; 3],
        ..Paint::default()
    };
    while let Some((id, mut c)) = next(b)? {
        match id {
            0xa000 => out.name = text(&mut c)?,
            0xa020 => out.color = color(&mut c)?.unwrap_or(out.color),
            0xa040 => out.shine = percent(&mut c)?,
            0xa050 => out.clear = percent(&mut c)?,
            0xa080 => out.glow = 1.0,
            0xa084 => out.glow = percent(&mut c)?,
            0xa200 => out.map = Some(map(&mut c)?),
            0xa33d => out.glow_map = Some(map(&mut c)?),
            0xa33a => skipped.push("texture-layers"),
            0xa210 => skipped.push("opacity-maps"),
            0xa230 => skipped.push("bump-maps"),
            _ => {}
        }
    }
    Ok(out)
}

/// The points in the file are where they belong, so this only has to be known about, and not read.
fn keys(b: &mut Bytes, skipped: &mut Vec<&'static str>) -> Result<(), Failure> {
    let mut names = vec![];
    while let Some((id, mut c)) = next(b)? {
        if id != 0xb002 {
            continue;
        }
        while let Some((id, mut c)) = next(&mut c)? {
            match id {
                0xb010 => {
                    let name = text(&mut c)?;
                    // Groups have no shape, and all have the same name.
                    if name != "$$$DUMMY" && names.contains(&name) {
                        skipped.push("instances");
                    }
                    names.push(name);
                }
                0xb020..=0xb022 => {
                    c.take(10)?;
                    if c.u32()? > 1 {
                        skipped.push("animations");
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_back_what_was_mirrored() {
        let chunk = |id: u16, body: Vec<u8>| {
            let size = body.len() as u32 + 6;
            [&id.to_le_bytes()[..], &size.to_le_bytes(), &body].concat()
        };
        let bytes = |v: &[f32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>();
        let points = [&[1, 0][..], &bytes(&[1.0, 2.0, 3.0])].concat();
        let faces = [1u16, 0, 1, 2, 0].map(u16::to_le_bytes).concat();
        let read = |x: f32| {
            let axes = [x, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 5.0, 0.0, 0.0];
            let all = [
                chunk(0x4110, points.clone()),
                chunk(0x4120, faces.clone()),
                chunk(0x4160, bytes(&axes)),
            ];
            let all = all.concat();
            let shape = mesh(&mut Bytes::new(&all), &mut vec![]).unwrap();
            (shape.positions[0], shape.triangles[0])
        };
        assert_eq!(read(1.0), ([1.0, 2.0, 3.0], [0, 1, 2]));
        assert_eq!(read(-1.0), ([9.0, 2.0, 3.0], [0, 2, 1]));
    }
}
