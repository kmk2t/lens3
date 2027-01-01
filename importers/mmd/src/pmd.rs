//! The older format. All texts have a fixed length and are in Shift-JIS.

use crate::{Bone, Model, Paint, Vertex, text::shift_jis};
use miru3d_glb_writer::{Bytes, Failure, extension};

pub fn read(bytes: &[u8]) -> Result<Model, Failure> {
    let mut b = Bytes::new(bytes);
    b.take(3)?;
    let version = b.f32()?;
    if version != 1.0 {
        return Err(Failure::version(format!("this is a PMD {version}")));
    }
    // Its name and a comment
    b.take(20 + 256)?;

    let count = b.u32()?;
    let vertices = (0..b.count(count, 38)?)
        .map(|_| {
            let (position, normal, uv) = (b.f32s()?, b.f32s()?, b.f32s()?);
            let bones = [
                Some(u32::from(b.u16()?)),
                Some(u32::from(b.u16()?)),
                None,
                None,
            ];
            let share = f32::from(b.u8()?.min(100)) / 100.0;
            // Whether it has an outline
            b.u8()?;
            Ok(Vertex {
                position,
                normal,
                uv,
                bones,
                weights: [share, 1.0 - share, 0.0, 0.0],
            })
        })
        .collect::<Result<_, Failure>>()?;

    let count = b.u32()?;
    let indices = (0..b.count(count, 2)?)
        .map(|_| b.u16().map(u32::from))
        .collect::<Result<_, _>>()?;

    let count = b.u32()?;
    let mut paints = vec![];
    for i in 0..b.count(count, 70)? {
        let color = b.f32s()?;
        // How it shines
        b.f32s::<4>()?;
        let ambient = b.f32s()?;
        // The shades, and whether it has an outline
        b.take(2)?;
        let count = b.u32()?;
        // "body.bmp*shine.sph"
        let files = shift_jis(b.take(20)?);
        let is_sphere = |f: &str| matches!(&extension(f)[..], "sph" | "spa");
        let mut own = files.split('*').filter(|f| !f.is_empty());
        paints.push(Paint {
            name: format!("Material {}", i + 1),
            color,
            ambient,
            map: own.clone().find(|f| !is_sphere(f)).map(str::to_owned),
            sphere: own.any(is_sphere),
            count,
        });
    }

    let count = b.u16()?;
    let bones = (0..b.count(count.into(), 39)?)
        .map(|_| {
            let name = shift_jis(b.take(20)?);
            let parent = Some(u32::from(b.u16()?)).filter(|p| *p != 0xffff);
            // Where it points to, its kind, and what moves it
            b.take(5)?;
            Ok(Bone {
                name,
                position: b.f32s()?,
                parent,
            })
        })
        .collect::<Result<_, Failure>>()?;
    // The rest is for motion: joints of legs, faces, and physics.
    Ok(Model {
        format: "PMD".into(),
        vertices,
        indices,
        paints,
        bones,
    })
}
