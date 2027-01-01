//! Reads the chunks of a VOX file.

use miru3d_glb_writer::{Bytes, Failure, charge};
use std::collections::HashMap;

pub type Dict = HashMap<String, String>;

pub struct Model {
    pub size: [usize; 3],
    /// Where a voxel is, and its color in the palette
    pub voxels: Vec<[u8; 4]>,
}

pub enum Node {
    Place {
        about: Dict,
        child: u32,
        layer: u32,
        /// Where it is, for every step of an animation
        frames: Vec<Dict>,
    },
    Group(Vec<u32>),
    /// The models, of which an animation shows one after the other
    Shape(Vec<u32>),
}

pub struct Vox {
    pub version: u32,
    pub models: Vec<Model>,
    /// sRGB, by the number that a voxel has
    pub palette: [[u8; 4]; 256],
    pub materials: HashMap<u32, Dict>,
    pub nodes: HashMap<u32, Node>,
    pub layers: HashMap<u32, Dict>,
    /// Whether it has materials of the oldest kind, which are not read
    pub old_materials: bool,
}

/// MagicaVoxel has no models larger than this.
const LARGEST: u32 = 256;

pub fn read(bytes: &[u8]) -> Result<Vox, Failure> {
    let mut b = Bytes::new(bytes);
    if b.take(4)? != b"VOX " {
        return Err(Failure::format("this is not a VOX file"));
    }
    let mut out = Vox {
        version: b.u32()?,
        models: vec![],
        palette: usual_palette(),
        materials: HashMap::new(),
        nodes: HashMap::new(),
        layers: HashMap::new(),
        old_materials: false,
    };
    let mut size = None;
    // The other chunks are inside of the first one, whose own content is empty. So all of them can
    // be read one after the other.
    while b.left() > 0 {
        let id = b.take(4)?;
        let (length, inside) = (b.u32()?, b.u32()?);
        let mut c = Bytes::new(b.take(length as usize)?);
        b.count(inside, 1)?;
        match id {
            b"SIZE" => size = Some([c.u32()?, c.u32()?, c.u32()?]),
            b"XYZI" => {
                let size = size
                    .take()
                    .ok_or_else(|| Failure::broken("voxels without a size"))?;
                if size.iter().any(|s| *s > LARGEST) {
                    return Err(Failure::broken(format!("a model has the size {size:?}")));
                }
                let count = c.u32()?;
                let voxels = c.take(c.count(count, 4)? * 4)?;
                out.models.push(Model {
                    size: size.map(|s| s as usize),
                    voxels: voxels.as_chunks::<4>().0.to_vec(),
                });
            }
            b"RGBA" => {
                // The first color belongs to number 1, and nothing has the number 0.
                for (i, color) in c.take(255 * 4)?.as_chunks::<4>().0.iter().enumerate() {
                    out.palette[i + 1] = *color;
                }
            }
            b"MATL" => {
                let id = c.u32()?;
                out.materials.insert(id, dict(&mut c)?);
            }
            b"MATT" => out.old_materials = true,
            b"LAYR" => {
                let id = c.u32()?;
                out.layers.insert(id, dict(&mut c)?);
            }
            b"nTRN" => {
                let id = c.u32()?;
                let about = dict(&mut c)?;
                let (child, _, layer) = (c.u32()?, c.u32()?, c.u32()?);
                let count = c.u32()?;
                let frames = (0..c.count(count, 4)?).map(|_| dict(&mut c));
                let frames = frames.collect::<Result<_, _>>()?;
                let place = Node::Place {
                    about,
                    child,
                    layer,
                    frames,
                };
                out.nodes.insert(id, place);
            }
            b"nGRP" => {
                let id = c.u32()?;
                dict(&mut c)?;
                let count = c.u32()?;
                let children = (0..c.count(count, 4)?).map(|_| c.u32());
                let children = children.collect::<Result<_, _>>()?;
                out.nodes.insert(id, Node::Group(children));
            }
            b"nSHP" => {
                let id = c.u32()?;
                dict(&mut c)?;
                let count = c.u32()?;
                let mut models = vec![];
                for _ in 0..c.count(count, 8)? {
                    models.push(c.u32()?);
                    dict(&mut c)?;
                }
                out.nodes.insert(id, Node::Shape(models));
            }
            _ => {}
        }
    }
    Ok(out)
}

fn dict(c: &mut Bytes) -> Result<Dict, Failure> {
    let text = |c: &mut Bytes| -> Result<String, Failure> {
        let length = c.u32()?;
        Ok(String::from_utf8_lossy(c.take(length as usize)?).into_owned())
    };
    let count = c.u32()?;
    let count = c.count(count, 8)?;
    // Also an empty one is far larger than in the file.
    charge(count.saturating_mul(100).saturating_add(50))?;
    let mut out = Dict::new();
    for _ in 0..count {
        out.insert(text(c)?, text(c)?);
    }
    Ok(out)
}

/// The colors of a file without any: a cube of 6 x 6 x 6 from white to black, and then ten steps
/// each of red, green, blue and gray.
fn usual_palette() -> [[u8; 4]; 256] {
    let mut out = [[0, 0, 0, 255]; 256];
    for (i, c) in out[1..216].iter_mut().enumerate() {
        let step = |n: usize| 255 - (n % 6) as u8 * 51;
        *c = [step(i / 36), step(i / 6), step(i), 255];
    }
    let steps = [238, 221, 187, 170, 136, 119, 85, 68, 34, 17];
    for (i, c) in out[216..].iter_mut().enumerate() {
        for (k, part) in c[..3].iter_mut().enumerate() {
            if i / 10 == k || i / 10 == 3 {
                *part = steps[i % 10];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_usual_palette_is_that_of_magicavoxel() {
        let p = super::usual_palette();
        assert_eq!(p[1], [255, 255, 255, 255]);
        assert_eq!(p[2], [255, 255, 204, 255]);
        assert_eq!(p[7], [255, 204, 255, 255]);
        assert_eq!(p[215], [0, 0, 51, 255]);
        assert_eq!(p[216], [238, 0, 0, 255]);
        assert_eq!(p[226], [0, 238, 0, 255]);
        assert_eq!(p[245], [0, 0, 17, 255]);
        assert_eq!(p[255], [17, 17, 17, 255]);
    }
}
