//! SPZ: whole numbers instead of floats, all places first, then all opacities, and so on. Up to
//! version 3 all of it is packed with gzip, and from version 4 each of these lists with zstd.
//! <https://github.com/nianticlabs/spz>

use crate::{degree_of, limit, room};
use miru3d_glb_writer::{Bytes, Failure, unpacked as allowed};
use miru3d_splats::{COEFFICIENTS, FLAT, Splat, Splats};
use std::borrow::Cow;
use std::io::Read;

const MAGIC: &[u8] = b"NGSP";
/// How many numbers a color needs for every degree. The viewer leaves out the last one.
const SHINE: [usize; 5] = [0, 3, 8, 15, 24];

/// Whether the file can be told to be one by its bytes. Any other file may be packed with gzip.
pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

struct Head {
    version: u32,
    count: usize,
    degree: usize,
    /// How many bits of a place are behind the point
    fraction: u8,
    streams: u8,
}

fn head(b: &mut Bytes) -> Result<Head, Failure> {
    if b.take(4)? != MAGIC {
        return Err(Failure::broken("this is not an SPZ"));
    }
    let version = b.u32()?;
    let count = b.u32()? as usize;
    let [degree, fraction, _flags, streams] = [b.u8()?, b.u8()?, b.u8()?, b.u8()?];
    if !(2..=4).contains(&version) {
        return Err(Failure::broken(format!("SPZ {version} is not known")));
    }
    if degree as usize >= SHINE.len() || fraction > 23 {
        return Err(Failure::broken("the head of the SPZ is not right"));
    }
    Ok(Head {
        version,
        count,
        degree: degree as usize,
        fraction,
        streams,
    })
}

/// Gives the version as well.
pub fn read(bytes: &[u8]) -> Result<(u32, Splats), Failure> {
    let unpacked;
    let mut b = Bytes::new(bytes);
    if !is(bytes) {
        if !bytes.starts_with(&[0x1f, 0x8b]) {
            return Err(Failure::broken("this is not an SPZ"));
        }
        unpacked = miru3d_packed_text::gunzip(bytes)?;
        b = Bytes::new(&unpacked);
    }
    let h = head(&mut b)?;
    let turn = if h.version == 2 { 3 } else { 4 };
    let shine = SHINE[h.degree] * 3;
    limit(h.count)?;
    let sizes = [9, 1, 3, 3, turn, shine].map(|n| n * h.count);
    if sizes.iter().sum::<usize>() > allowed(usize::MAX) {
        return Err(Failure::too_large("the SPZ unpacks to too much"));
    }

    let mut lists: Vec<Cow<[u8]>> = vec![];
    if is(bytes) {
        if h.version < 4 {
            return Err(Failure::broken(format!(
                "SPZ {} has to be packed",
                h.version
            )));
        }
        // Where the sizes of the lists are, behind what this does not know
        let start = b.u32()? as usize;
        let mut table = Bytes::new(bytes);
        table.take(start)?;
        let mut packed = table.clone();
        packed.take(h.streams as usize * 16)?;
        for size in sizes.into_iter().filter(|n| *n > 0) {
            let (from, to) = (table.u64()?, table.u64()?);
            if lists.len() == h.streams as usize || to != size as u64 {
                return Err(Failure::broken("the lists in the SPZ do not fit together"));
            }
            let from = usize::try_from(from).map_err(|_| Failure::broken("a list is too long"))?;
            lists.push(unzstd(packed.take(from)?, size)?.into());
        }
        if shine == 0 || h.count == 0 {
            lists.resize(6, Cow::default());
        }
    } else {
        for size in sizes {
            lists.push(b.take(size)?.into());
        }
    }

    let mut out = room(degree_of(SHINE[h.degree]), h.count)?;
    let scale = 1.0 / (1u32 << h.fraction) as f32;
    let kept = COEFFICIENTS[out.degree];
    let mut own = vec![[0.0; 3]; kept];
    for i in 0..h.count {
        let at = |list: usize, n: usize| &lists[list][i * n..(i + 1) * n];
        let place = at(0, 9).as_chunks::<3>().0;
        let [x, y, z] = [place[0], place[1], place[2]].map(|p| {
            // 24 bits, with the sign
            let v = i32::from_le_bytes([0, p[0], p[1], p[2]]) >> 8;
            v as f32 * scale
        });
        let three = |list: usize| at(list, 3).as_chunks::<3>().0[0];
        for (to, c) in own.iter_mut().zip(at(5, shine).as_chunks::<3>().0) {
            *to = c.map(|v| (v as f32 - 128.0) / 128.0);
        }
        let splat = Splat {
            place: [x, y, z],
            opacity: at(1, 1)[0] as f32 / 255.0,
            color: three(2).map(|v| 0.5 + (v as f32 / 255.0 - 0.5) * FLAT / 0.15),
            size: three(3).map(|v| (v as f32 / 16.0 - 10.0) * std::f32::consts::LOG2_E),
            rotation: match at(4, turn) {
                &[a, b, c, d] => smallest_three(u32::from_le_bytes([a, b, c, d])),
                first => first_three(first),
            },
        };
        out.add(&splat, &own);
    }
    Ok((h.version, out))
}

fn unzstd(packed: &[u8], size: usize) -> Result<Vec<u8>, Failure> {
    let failed = |e: String| Failure::broken(format!("a list in the SPZ cannot be unpacked: {e}"));
    let reader =
        ruzstd::decoding::StreamingDecoder::new(packed).map_err(|e| failed(e.to_string()))?;
    let mut out = vec![];
    let read = reader.take(size as u64).read_to_end(&mut out);
    read.map_err(|e| failed(e.to_string()))?;
    if out.len() < size {
        return Err(Failure::truncated("a list in the SPZ ends too early"));
    }
    Ok(out)
}

/// x, y and z, with w not below 0
fn first_three(b: &[u8]) -> [f32; 4] {
    let v = |i: usize| b[i] as f32 / 127.5 - 1.0;
    let (x, y, z) = (v(0), v(1), v(2));
    let rest = 1.0 - x * x - y * y - z * z;
    [x, y, z, rest.max(0.0).sqrt()]
}

/// 2 bits for the one that is left out, and 10 for each of the others: the sign and the size
fn smallest_three(mut bits: u32) -> [f32; 4] {
    let largest = (bits >> 30) as usize;
    let mut out = [0f32; 4];
    for i in (0..4).rev().filter(|i| *i != largest) {
        let v = (bits & 511) as f32 / 511.0 * std::f32::consts::FRAC_1_SQRT_2;
        out[i] = if bits & 512 != 0 { -v } else { v };
        bits >>= 10;
    }
    let rest = 1.0 - out.iter().map(|v| v * v).sum::<f32>();
    out[largest] = rest.max(0.0).sqrt();
    out
}
