//! EXT_meshopt_compression and KHR_meshopt_compression: the three codecs and the four filters.
//! Gives the same bytes as the official decoder without SIMD (see the tests in crates/core). Its SIMD build rounds
//! a few filtered numbers differently.
//! Broken data gives `None`.
//!
//! Without SIMD, several bytes are still worked on at once: they go side by side into one number.

/// How many triangles or vertices one call works on at most. Browsers start with slow machine code for
/// WebAssembly, and a call that runs already never changes to the fast one. So nothing here is one
/// long loop: it calls a function that is not inlined again and again.
const STEP: usize = 4096;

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
        "TRIANGLES" | "INDICES" => match stride {
            2 => indices(src, count, mode, |v| (v as u16).to_le_bytes()),
            4 => indices(src, count, mode, u32::to_le_bytes),
            _ => None,
        },
        _ => None,
    }
}

fn indices<const N: usize>(
    src: &[u8],
    count: usize,
    mode: &str,
    bytes: impl Fn(u32) -> [u8; N],
) -> Option<Vec<u8>> {
    let mut out = vec![0; count.checked_mul(N)?];
    let to = out.as_chunks_mut().0;
    if mode == "INDICES" {
        sequence(src, to, bytes)?;
    } else {
        triangles(src, to, bytes)?;
    }
    Some(out)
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
        let b = *self.src.get(self.at)?;
        self.at += 1;
        Some(b)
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
            r.at += plane(
                src.get(r.at..)?,
                head,
                bits,
                &mut deltas.as_chunks_mut().0[..groups],
            )?;
            // A group may have read on into the end, which is long enough for that.
            if r.at > end {
                return None;
            }
        }
        let planes = deltas.as_chunks::<{ BLOCK * 4 }>().0.iter();
        for (c, (last, planes)) in last
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(planes)
            .enumerate()
        {
            let mode = channels.get(c).copied().unwrap_or(0);
            let turn = mode as u32 >> 4;
            let out = Column {
                out: &mut *out,
                stride,
                at: c * 4,
            };
            match mode & 3 {
                0 => out.add_up(planes, last, |last, d| {
                    let d = (d >> 1 & 0x7f7f_7f7f) ^ ((d & 0x0101_0101) * 0xff);
                    add::<0x8080_8080>(last, d)
                }),
                1 => out.add_up(planes, last, |last, d| {
                    let d = (d >> 1 & 0x7fff_7fff) ^ ((d & 0x0001_0001) * 0xffff);
                    add::<0x8000_8000>(last, d)
                }),
                2 => out.add_up(planes, last, |last, d| last ^ d.rotate_right(turn)),
                _ => return None,
            }
        }
    }
    (r.at == end).then_some(())
}

/// One byte of the vertices of a block. `head` has which of `bits` each group takes. Gives how many
/// bytes that took.
#[inline(never)]
fn plane(src: &[u8], head: &[u8], bits: [u8; 4], out: &mut [[u8; 16]]) -> Option<usize> {
    let mut at = 0;
    for (out, head) in out.chunks_mut(4).zip(head) {
        for (g, out) in out.iter_mut().enumerate() {
            at += group(src.get(at..)?, bits[(head >> (g * 2) & 3) as usize], out)?;
        }
    }
    Some(at)
}

/// Adds the numbers that are side by side in `a` and `b`. `TOP` has the highest bit of each, which is
/// what would go on into the next one.
fn add<const TOP: u32>(a: u32, b: u32) -> u32 {
    ((a & !TOP) + (b & !TOP)) ^ ((a ^ b) & TOP)
}

/// The same 4 bytes of every vertex
struct Column<'a> {
    out: &'a mut [u8],
    stride: usize,
    at: usize,
}

impl Column<'_> {
    /// `planes` has what to add to the vertex before: first the lowest byte for all vertices, then the
    /// next one.
    #[inline(never)]
    fn add_up(self, planes: &[u8; BLOCK * 4], last: &mut [u8; 4], add: impl Fn(u32, u32) -> u32) {
        let plane = |b: usize| planes.as_chunks::<BLOCK>().0[b].as_chunks::<8>().0;
        let planes = [plane(0), plane(1), plane(2), plane(3)];
        let mut now = u32::from_le_bytes(*last);
        for (k, out) in self.out.chunks_mut(self.stride * 8).enumerate() {
            let deltas = across(planes.map(|p| u64::from_le_bytes(p[k])));
            for (out, d) in out.chunks_exact_mut(self.stride).zip(deltas) {
                now = add(now, d);
                out[self.at..self.at + 4].copy_from_slice(&now.to_le_bytes());
            }
        }
        *last = now.to_le_bytes();
    }
}

/// From 4 rows of 8 bytes to 8 rows of 4 bytes
fn across([a, b, c, d]: [u64; 4]) -> [u32; 8] {
    const BYTES: u64 = 0x00ff_00ff_00ff_00ff;
    const PAIRS: u64 = 0x0000_ffff_0000_ffff;
    let bytes = |a: u64, b: u64| {
        let even = (a & BYTES) | (b & BYTES) << 8;
        (even, (a >> 8 & BYTES) | (b & !BYTES))
    };
    let pairs = |a: u64, b: u64| {
        let even = (a & PAIRS) | (b & PAIRS) << 16;
        (even, (a >> 16 & PAIRS) | (b & !PAIRS))
    };
    let ((ab0, ab1), (cd0, cd1)) = (bytes(a, b), bytes(c, d));
    let ((v0, v2), (v1, v3)) = (pairs(ab0, cd0), pairs(ab1, cd1));
    let low = [v0, v1, v2, v3].map(|v| v as u32);
    let high = [v0, v1, v2, v3].map(|v| (v >> 32) as u32);
    [
        low[0], low[1], low[2], low[3], high[0], high[1], high[2], high[3],
    ]
}

/// 16 values of `bits` bits each. A value with all bits set means that a whole byte follows. Gives how
/// many bytes that took.
#[inline(always)]
fn group(src: &[u8], bits: u8, out: &mut [u8; 16]) -> Option<usize> {
    let src: &[u8; 24] = src.first_chunk()?;
    let low = u32::from_le_bytes([src[0], src[1], src[2], src[3]]) as u64;
    let high = u32::from_le_bytes([src[4], src[5], src[6], src[7]]) as u64;
    // The values side by side, 8 in each of the two numbers
    let [a, b] = match bits {
        0 => {
            out.fill(0);
            return Some(0);
        }
        // Single bits count from the lowest bit, the others from the highest.
        1 => {
            let spread = |v: u64| ((v & 255) * 0x0101_0101_0101_0101) & 0x8040_2010_0804_0201;
            let ones = |v: u64| ((v + 0x7f7f_7f7f_7f7f_7f7f) | v) >> 7 & 0x0101_0101_0101_0101;
            [low, low >> 8].map(|v| ones(spread(v)))
        }
        2 => {
            let spread = |v: u64| {
                let v = (v & 255) | (v & 0xff00) << 24;
                (v >> 6 & 0x03_0000_0003)
                    | (v & 0x30_0000_0030) << 4
                    | (v & 0x0c_0000_000c) << 14
                    | (v & 0x03_0000_0003) << 24
            };
            [low, low >> 16].map(spread)
        }
        4 => {
            let spread = |v: u64| {
                let v = (v | v << 16) & 0x0000_ffff_0000_ffff;
                let v = (v | v << 8) & 0x00ff_00ff_00ff_00ff;
                (v >> 4 | v << 8) & 0x0f0f_0f0f_0f0f_0f0f
            };
            [low, high].map(spread)
        }
        _ => {
            out.copy_from_slice(&src[..16]);
            return Some(16);
        }
    };
    let mut at = bits as usize * 2;
    for (out, values) in out.as_chunks_mut::<8>().0.iter_mut().zip([a, b]) {
        *out = values.to_le_bytes();
        // Those with all bits set are the only ones that one more would bring to the next bit.
        let one = 0x0101_0101_0101_0101;
        let mut whole = (values + one) >> bits & one;
        while whole != 0 {
            out[whole.trailing_zeros() as usize / 8] = *src.get(at)?;
            at += 1;
            whole &= whole - 1;
        }
    }
    Some(at)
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
    edges: Seen<(u32, u32)>,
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

fn triangles<const N: usize>(
    src: &[u8],
    out: &mut [[u8; N]],
    bytes: impl Fn(u32) -> [u8; N],
) -> Option<()> {
    let (out, rest) = out.as_chunks_mut::<3>();
    let faces = out.len();
    let aux_at = src.len().checked_sub(16)?;
    if !rest.is_empty() || src[0] != 0xe1 || 1 + faces > aux_at {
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
        edges: Seen::new(),
    };
    let codes = src[1..1 + faces].chunks(STEP);
    codes
        .zip(out.chunks_mut(STEP))
        .try_for_each(|(codes, out)| some_triangles(&mut s, codes, aux, out, &bytes))
}

#[inline(never)]
fn some_triangles<const N: usize>(
    s: &mut Indices,
    codes: &[u8],
    aux: &[u8],
    out: &mut [[[u8; N]; 3]],
    bytes: impl Fn(u32) -> [u8; N],
) -> Option<()> {
    for (code, out) in codes.iter().zip(out) {
        let (hi, lo) = ((code >> 4) as usize, (code & 15) as usize);
        if hi < 15 {
            // It shares an edge with an earlier triangle.
            let (a, b) = s.edges.back(hi);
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
            s.edges.push((c, b));
            s.edges.push((a, c));
            *out = [a, b, c].map(&bytes);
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
            s.edges.push(edge);
        }
        *out = [a, b, c].map(&bytes);
    }
    Some(())
}

fn sequence<const N: usize>(
    src: &[u8],
    out: &mut [[u8; N]],
    bytes: impl Fn(u32) -> [u8; N],
) -> Option<()> {
    let end = src.len().checked_sub(4)?;
    if src[0] != 0xd1 || out.len() > end {
        return None;
    }
    let mut r = Reader {
        src: &src[..end],
        at: 1,
    };
    let mut last = [0u32; 2];
    out.chunks_mut(STEP)
        .try_for_each(|out| some_of_sequence(&mut r, &mut last, out, &bytes))
}

#[inline(never)]
fn some_of_sequence<const N: usize>(
    r: &mut Reader,
    last: &mut [u32; 2],
    out: &mut [[u8; N]],
    bytes: impl Fn(u32) -> [u8; N],
) -> Option<()> {
    for out in out {
        let v = r.leb()?;
        let last = &mut last[(v & 1) as usize];
        *last = last.wrapping_add(dezig(v >> 1));
        *out = bytes(*last);
    }
    Some(())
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
    let mut some = out.chunks_mut(STEP * 8);
    some.try_for_each(|out| some_each4(out, stride, &f))
}

#[inline(never)]
fn some_each4(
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
            out.chunks_mut(STEP * 4).for_each(exponential);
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

#[inline(never)]
fn exponential(out: &mut [u8]) {
    for v in out.as_chunks_mut::<4>().0 {
        let n = i32::from_le_bytes(*v);
        let scale = f32::from_bits((((n >> 24) + 127) as u32) << 23);
        *v = (scale * (n << 8 >> 8) as f32).to_le_bytes();
    }
}
