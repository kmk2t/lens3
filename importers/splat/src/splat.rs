//! SPLAT: 32 bytes for every splat, and nothing else, not even something to know the format by.

use crate::room;
use miru3d_glb_writer::{Bytes, Failure};
use miru3d_splats::{Splat, Splats};

const SIZE: usize = 32;

pub fn read(bytes: &[u8]) -> Result<Splats, Failure> {
    let count = bytes.len() / SIZE;
    if !bytes.len().is_multiple_of(SIZE) {
        return Err(Failure::truncated(format!(
            "the SPLAT ends within splat {count}"
        )));
    }
    let mut out = room(0, count)?;
    let mut b = Bytes::new(bytes);
    for _ in 0..count {
        let place = b.f32s()?;
        let size = b.f32s::<3>()?.map(|v| v.abs().log2());
        let [r, g, b, a, w, x, y, z] = [(); 8].map(|()| b.u8().unwrap_or_default());
        let splat = Splat {
            place,
            size,
            color: [r, g, b].map(|v| v as f32 / 255.0),
            opacity: a as f32 / 255.0,
            rotation: [x, y, z, w].map(|v| (v as f32 - 128.0) / 128.0),
        };
        out.add(&splat, &[]);
    }
    Ok(out)
}
