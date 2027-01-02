//! SPLAT: 32 bytes for every splat, and nothing else, not even something to know the format by.

use crate::room;
use miru3d_glb_writer::{Failure, STEP};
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
    for some in bytes.as_chunks().0.chunks(STEP) {
        add(some, &mut out);
    }
    Ok(out)
}

#[inline(never)]
fn add(some: &[[u8; SIZE]], out: &mut Splats) {
    for s in some {
        let (floats, rest) = s.split_at(24);
        let mut v = [0.0; 6];
        for (to, b) in v.iter_mut().zip(floats.as_chunks().0) {
            *to = f32::from_le_bytes(*b);
        }
        let [x, y, z, size @ ..] = v;
        let part = |i: usize| f32::from(rest[i]);
        let turn = |i: usize| (part(i) - 128.0) / 128.0;
        let splat = Splat {
            place: [x, y, z],
            size: size.map(|v: f32| v.abs().log2()),
            color: [0, 1, 2].map(|i| part(i) / 255.0),
            opacity: part(3) / 255.0,
            rotation: [5, 6, 7, 4].map(turn),
        };
        out.add(&splat, &[]);
    }
}
