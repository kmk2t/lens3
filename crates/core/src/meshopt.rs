//! EXT_meshopt_compression and KHR_meshopt_compression: the three codecs and the four filters.
//! Gives the same bytes as the official decoder without SIMD (see the tests). Its SIMD build rounds
//! a few filtered numbers differently.
//! Broken data gives `None`.

/// `mode` and `filter` are the words of the glTF extension.
pub fn decode(
    src: &[u8],
    count: usize,
    stride: usize,
    mode: &str,
    filter: &str,
) -> Option<Vec<u8>> {
    match mode {
        "ATTRIBUTES" => {
            let mut out = vec![0; count.checked_mul(stride)?];
            vertices(src, stride, &mut out)?;
            unfilter(&mut out, stride, filter)?;
            Some(out)
        }
        "TRIANGLES" | "INDICES" => {
            let values = if mode == "INDICES" {
                sequence(src, count)?
            } else {
                triangles(src, count)?
            };
            match stride {
                2 => Some(
                    values
                        .iter()
                        .flat_map(|v| (*v as u16).to_le_bytes())
                        .collect(),
                ),
                4 => Some(values.iter().flat_map(|v| v.to_le_bytes()).collect()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn dezig(v: u32) -> u32 {
    (v >> 1) ^ (v & 1).wrapping_neg()
}

struct Reader<'a> {
    src: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.src.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn leb(&mut self) -> Option<u32> {
        let mut v = 0;
        for shift in [0, 7, 14, 21, 28] {
            let b = self.byte()? as u32;
            v |= (b & 0x7f) << shift;
            if b < 0x80 {
                return Some(v);
            }
        }
        None
    }
}

const BLOCK: usize = 256;

fn vertices(src: &[u8], stride: usize, out: &mut [u8]) -> Option<()> {
    if stride == 0 || stride > 256 || !stride.is_multiple_of(4) {
        return None;
    }
    let version = match src.first()? {
        0xa0 => 0,
        0xa1 => 1,
        _ => return None,
    };
    // The end holds the first vertex, and the mode of every 4 bytes of a vertex.
    let tail = stride + version * stride / 4;
    let tail_at = src.len().checked_sub(tail)?;
    let mut last = src[tail_at..tail_at + stride].to_vec();
    let channels = &src[tail_at + stride..];
    let end = src
        .len()
        .checked_sub(tail.max(if version == 0 { 32 } else { 24 }))?;
    let mut r = Reader {
        src: &src[..end],
        at: 1,
    };
    let block = ((8192 / stride) & !15).min(BLOCK);
    let mut deltas = vec![0u8; stride * BLOCK];
    for out in out.chunks_mut(block * stride) {
        let count = out.len() / stride;
        let control = r.take(version * stride / 4)?;
        for (k, deltas) in deltas.as_chunks_mut::<BLOCK>().0.iter_mut().enumerate() {
            let bits: [u8; 4] = match control.get(k / 4).map(|c| c >> (k % 4 * 2) & 3) {
                None => [0, 2, 4, 8],
                Some(0) => [0, 1, 2, 4],
                Some(1) => [1, 2, 4, 8],
                Some(2) => {
                    deltas.fill(0);
                    continue;
                }
                Some(_) => {
                    deltas[..count].copy_from_slice(r.take(count)?);
                    continue;
                }
            };
            let groups = count.div_ceil(16);
            let head = r.take(groups.div_ceil(4))?;
            let slots = &mut deltas.as_chunks_mut::<16>().0[..groups];
            for (g, out) in slots.iter_mut().enumerate() {
                group(&mut r, bits[(head[g / 4] >> (g % 4 * 2) & 3) as usize], out)?;
            }
        }
        for (i, vertex) in out.chunks_exact_mut(stride).enumerate() {
            let parts = last.as_chunks_mut::<4>().0.iter_mut();
            for (c, (last, out)) in parts.zip(vertex.as_chunks_mut::<4>().0).enumerate() {
                let d: [u8; 4] = std::array::from_fn(|b| deltas[(c * 4 + b) * BLOCK + i]);
                let mode = channels.get(c).copied().unwrap_or(0);
                *last = match mode & 3 {
                    0 => std::array::from_fn(|b| last[b].wrapping_add(dezig(d[b] as u32) as u8)),
                    1 => {
                        let half = |b: usize| {
                            let d = u16::from_le_bytes([d[b], d[b + 1]]);
                            u16::from_le_bytes([last[b], last[b + 1]])
                                .wrapping_add(dezig(d as u32) as u16)
                                .to_le_bytes()
                        };
                        let [[a, b], [c, d]] = [half(0), half(2)];
                        [a, b, c, d]
                    }
                    2 => {
                        let turned = u32::from_le_bytes(d).rotate_right(mode as u32 >> 4);
                        (u32::from_le_bytes(*last) ^ turned).to_le_bytes()
                    }
                    _ => return None,
                };
                *out = *last;
            }
        }
    }
    (r.at == end).then_some(())
}

/// 16 values of `bits` bits each. A value with all bits set means that a whole byte follows.
fn group(r: &mut Reader, bits: u8, out: &mut [u8; 16]) -> Option<()> {
    match bits {
        0 => out.fill(0),
        8 => out.copy_from_slice(r.take(16)?),
        _ => {
            let packed = r.take(bits as usize * 2)?;
            let all = (1u8 << bits) - 1;
            let per = 8 / bits as usize;
            for (i, out) in out.iter_mut().enumerate() {
                let k = (i % per) as u8 * bits;
                // Single bits count from the lowest bit, the others from the highest.
                let shift = if bits == 1 { k } else { 8 - bits - k };
                let v = packed[i / per] >> shift & all;
                *out = if v == all { r.byte()? } else { v };
            }
        }
    }
    Some(())
}

/// The last 16 values that were seen; codes point back to them.
struct Seen<T> {
    items: [T; 16],
    at: usize,
}

impl<T: Copy + Default> Seen<T> {
    fn new() -> Self {
        Seen {
            items: [T::default(); 16],
            at: 0,
        }
    }
    fn push(&mut self, v: T) {
        self.items[self.at % 16] = v;
        self.at += 1;
    }
    fn back(&self, n: usize) -> T {
        self.items[(self.at + 31 - n) % 16]
    }
}

struct Indices<'a> {
    data: Reader<'a>,
    next: u32,
    last: u32,
    seen: Seen<u32>,
}

impl Indices<'_> {
    fn new_vertex(&mut self) -> u32 {
        self.next = self.next.wrapping_add(1);
        self.next.wrapping_sub(1)
    }
    fn near_last(&mut self, by: u32) -> u32 {
        self.last = self.last.wrapping_add(by);
        self.last
    }
    fn read(&mut self) -> Option<u32> {
        let by = dezig(self.data.leb()?);
        Some(self.near_last(by))
    }
}

fn triangles(src: &[u8], count: usize) -> Option<Vec<u32>> {
    let faces = count / 3;
    let aux_at = src.len().checked_sub(16)?;
    if !count.is_multiple_of(3) || src[0] != 0xe1 || 1 + faces > aux_at {
        return None;
    }
    let aux = &src[aux_at..];
    let mut s = Indices {
        data: Reader {
            src: &src[..aux_at],
            at: 1 + faces,
        },
        next: 0,
        last: 0,
        seen: Seen::new(),
    };
    let mut edges = Seen::<(u32, u32)>::new();
    let mut out = Vec::with_capacity(count);
    for code in &src[1..1 + faces] {
        let (hi, lo) = ((code >> 4) as usize, (code & 15) as usize);
        if hi < 15 {
            // It shares an edge with an earlier triangle.
            let (a, b) = edges.back(hi);
            let c = match lo {
                0 => s.new_vertex(),
                1..=12 => s.seen.back(lo),
                13 => s.near_last(u32::MAX),
                14 => s.near_last(1),
                _ => s.read()?,
            };
            if !(1..=12).contains(&lo) {
                s.seen.push(c);
            }
            edges.push((c, b));
            edges.push((a, c));
            out.extend([a, b, c]);
            continue;
        }
        let e = if lo < 14 { aux[lo] } else { s.data.byte()? };
        if lo >= 14 && e == 0 {
            s.next = 0;
        }
        let a = if lo == 15 { s.read()? } else { s.new_vertex() };
        let mut other = |code: u8| -> Option<(u32, bool)> {
            Some(match code {
                0 => (s.new_vertex(), true),
                15 if lo >= 14 => (s.read()?, true),
                n => (s.seen.back(n as usize - 1), false),
            })
        };
        let (b, b_is_new) = other(e >> 4)?;
        let (c, c_is_new) = other(e & 15)?;
        for (v, is_new) in [(a, true), (b, b_is_new), (c, c_is_new)] {
            if is_new {
                s.seen.push(v);
            }
        }
        for edge in [(b, a), (c, b), (a, c)] {
            edges.push(edge);
        }
        out.extend([a, b, c]);
    }
    Some(out)
}

fn sequence(src: &[u8], count: usize) -> Option<Vec<u32>> {
    let end = src.len().checked_sub(4)?;
    if src[0] != 0xd1 || count > end {
        return None;
    }
    let mut r = Reader {
        src: &src[..end],
        at: 1,
    };
    let mut last = [0u32; 2];
    (0..count)
        .map(|_| {
            let v = r.leb()?;
            let last = &mut last[(v & 1) as usize];
            *last = last.wrapping_add(dezig(v >> 1));
            Some(*last)
        })
        .collect()
}

fn round(v: f32) -> i32 {
    (v + if v >= 0.0 { 0.5 } else { -0.5 }) as i32
}

/// Runs `f` on vertices of 4 numbers of 1 or 2 bytes. It gets them as signed and as unsigned
/// numbers, and how many bits they have.
fn each4(
    out: &mut [u8],
    stride: usize,
    f: impl Fn([i32; 4], [i32; 4], u32) -> [i32; 4],
) -> Option<()> {
    match stride {
        4 => {
            for v in out.as_chunks_mut::<4>().0 {
                *v = f(v.map(|b| b as i8 as i32), v.map(|b| b as i32), 8).map(|x| x as u8);
            }
        }
        8 => {
            for v in out.as_chunks_mut::<8>().0 {
                let u: [u16; 4] =
                    std::array::from_fn(|i| u16::from_le_bytes([v[i * 2], v[i * 2 + 1]]));
                let r = f(u.map(|x| x as i16 as i32), u.map(|x| x as i32), 16);
                for (i, x) in r.iter().enumerate() {
                    v[i * 2..i * 2 + 2].copy_from_slice(&(*x as u16).to_le_bytes());
                }
            }
        }
        _ => return None,
    }
    Some(())
}

fn unfilter(out: &mut [u8], stride: usize, filter: &str) -> Option<()> {
    match filter {
        "" | "NONE" => Some(()),
        "OCTAHEDRAL" => each4(out, stride, |v, _, bits| {
            let max = ((1 << (bits - 1)) - 1) as f32;
            let [x, y, one] = [v[0], v[1], v[2]].map(|v| v as f32);
            let z = one - x.abs() - y.abs();
            let t = z.min(0.0);
            let x = x + if x >= 0.0 { t } else { -t };
            let y = y + if y >= 0.0 { t } else { -t };
            let s = max / (x * x + y * y + z * z).sqrt();
            [round(x * s), round(y * s), round(z * s), v[3]]
        }),
        "QUATERNION" if stride == 8 => each4(out, stride, |v, _, _| {
            let s = 32767.0 / std::f32::consts::SQRT_2 / (v[3] | 3) as f32;
            let [x, y, z] = [v[0], v[1], v[2]].map(|v| v as f32 * s);
            let w = (32767.0 * 32767.0 - x * x - y * y - z * z).max(0.0).sqrt();
            // The largest part was left out of the data. The lowest bits tell which one it is.
            let place = v[3] as usize;
            let mut q = [0; 4];
            for (i, part) in [w, x, y, z].into_iter().enumerate() {
                q[(place + i) & 3] = round(part);
            }
            q
        }),
        "EXPONENTIAL" => {
            for v in out.as_chunks_mut::<4>().0 {
                let n = i32::from_le_bytes(*v);
                let scale = f32::from_bits((((n >> 24) + 127) as u32) << 23);
                *v = (scale * (n << 8 >> 8) as f32).to_le_bytes();
            }
            Some(())
        }
        "COLOR" => each4(out, stride, |s, u, bits| {
            let max = ((1u32 << bits) - 1) as f32;
            // The highest bit of alpha tells the scale of all four.
            let scale = ((1u64 << (32 - (u[3] as u32).leading_zeros())) - 1) as i32;
            let (y, co, cg) = (u[0], s[1], s[2]);
            let a = (u[3] << 1 & scale) | (u[3] & 1);
            let k = max / scale as f32;
            [y + co - cg, y + cg, y - co - cg, a].map(|v| (v as f32 * k + 0.5) as i32)
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::{json::Json, uri};

    fn cases() -> Json {
        let text = include_str!("../../../fixtures/meshopt.json");
        Json::parse(text).unwrap()
    }

    fn bytes(v: &Json) -> Vec<u8> {
        let uri = format!("data:;base64,{}", v.str());
        uri::data(&uri).unwrap().1
    }

    #[test]
    fn gives_the_bytes_of_the_official_decoder() {
        let all = cases();
        assert_eq!(all.items().len(), 30);
        for (i, c) in all.items().iter().enumerate() {
            let number = |key| c.get(key).index().unwrap();
            let (mode, filter) = (c.get("mode").str(), c.get("filter").str());
            let got = super::decode(
                &bytes(c.get("data")),
                number("count"),
                number("stride"),
                mode,
                filter,
            );
            assert!(
                got == Some(bytes(c.get("expected"))),
                "case {i}: {mode} {filter}"
            );
        }
    }

    #[test]
    fn data_that_is_cut_off_gives_nothing() {
        for c in cases().items() {
            let data = bytes(c.get("data"));
            let number = |key| c.get(key).index().unwrap();
            for end in [0, 1, data.len() / 2, data.len() - 1] {
                let mode = c.get("mode").str();
                let got = super::decode(
                    &data[..end],
                    number("count"),
                    number("stride"),
                    mode,
                    "NONE",
                );
                assert!(got.is_none(), "{mode} {end}");
            }
        }
    }
}
