//! Gaussian splats, packed the way the shader in packages/viewer/src/splats.ts reads them.
//!
//! As the numbers of a file, a splat takes up to 236 bytes. Here it is 32, and up to 64 more for how
//! its color changes with the direction. The importer packs them, so that the large numbers never
//! get to the page.
//!
//! The 8 numbers of a splat:
//! - 0 to 2: the place, as floats
//! - 3: the part of the model that it belongs to (low half), and the opacity (high half)
//! - 4: the rotation, without the largest of its four numbers (w, x, y, z)
//! - 5 to 7: six halves: the size as three powers of two, and the color

/// What an importer puts below `KHR_gaussian_splatting` in a GLB
pub const EXTENSION: &str = "MIRU3D_packed_splats";

/// Of the first spherical harmonic, which is the same in all directions
pub const FLAT: f32 = 0.282_094_8;

/// Numbers in `Splats::data` for every splat
pub const WIDTH: usize = 8;

/// How many colors a degree of spherical harmonics needs besides the flat one
pub const COEFFICIENTS: [usize; 4] = [0, 3, 8, 15];

/// Numbers in `Splats::shine` for every splat, by the degree
pub const SHINE: [usize; 4] = [0, 4, 12, 16];

/// The textures with the numbers are so wide, in texels of 4 numbers.
pub const TEXTURE_WIDTH: usize = 4096;

pub struct Splat {
    pub place: [f32; 3],
    /// x, y, z, w. It does not have to be of length 1.
    pub rotation: [f32; 4],
    /// The powers of two of the size along the three axes
    pub size: [f32; 3],
    /// Without the part that changes with the direction. It can be outside of 0 to 1.
    pub color: [f32; 3],
    pub opacity: f32,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Splats {
    pub data: Vec<u32>,
    /// Colors of the spherical harmonics after the flat one, in the order of the 3DGS files
    pub shine: Vec<u32>,
    /// Of the spherical harmonics, up to 3
    pub degree: usize,
    /// The colors are linear, and not sRGB.
    pub linear: bool,
}

impl Splats {
    pub fn new(degree: usize, count: usize) -> Splats {
        Splats {
            data: Vec::with_capacity(count * WIDTH),
            shine: Vec::with_capacity(count * SHINE[degree]),
            degree,
            linear: false,
        }
    }

    pub fn len(&self) -> usize {
        self.data.len() / WIDTH
    }

    /// The height of the larger one of the two textures
    pub fn texture_height(&self) -> usize {
        let numbers = self.data.len().max(self.shine.len());
        numbers.div_ceil(4 * TEXTURE_WIDTH)
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Adds a splat, unless its numbers are broken or it cannot be seen. `shine` has as many colors
    /// as the degree needs.
    pub fn add(&mut self, s: &Splat, shine: &[[f32; 3]]) {
        let finite = |v: &[f32]| v.iter().all(|v| v.is_finite());
        // The size may be 0, whose power is not finite.
        let size = s.size.iter().all(|v| *v < f32::INFINITY);
        if !finite(&s.place) || !finite(&s.rotation) || !size || s.opacity.is_nan() {
            return;
        }
        let opacity = rounded(s.opacity.clamp(0.0, 1.0) * 65535.0) as u32;
        if opacity == 0 {
            return;
        }
        let [px, py, pz] = s.place.map(f32::to_bits);
        let [x, y, z] = s.size.map(|v| half(v.max(-60.0)));
        let [r, g, b] = s.color.map(half);
        let turn = turn(s.rotation);
        let [xy, zr, gb] = [x | y << 16, z | r << 16, g | b << 16];
        let all = [px, py, pz, opacity << 16, turn, xy, zr, gb];
        self.data.extend_from_slice(&all);
        if self.degree == 0 {
            return;
        }
        let count = COEFFICIENTS[self.degree];
        let most = shine.iter().take(count).flatten();
        let most = most.fold(0f32, |most, v| most.max(v.abs()));
        let most = if most.is_finite() { most } else { 0.0 };
        self.shine.push(most.to_bits());
        for i in 0..SHINE[self.degree] - 1 {
            let color = shine.get(i).filter(|_| i < count && most > 0.0);
            let [r, g, b] = color.copied().unwrap_or_default();
            let part = |v: f32, steps: f32| rounded((v / most.max(f32::MIN_POSITIVE)) * steps);
            let [r, g, b] = [part(r, 1023.0), part(g, 511.0), part(b, 1023.0)];
            let bits = |v: i32, zero: i32| (v + zero) as u32;
            self.shine
                .push(bits(r, 1023) << 21 | bits(g, 511) << 11 | bits(b, 1023));
        }
    }

    pub fn places(&self) -> impl Iterator<Item = [f32; 3]> {
        let all = self.data.as_chunks::<WIDTH>().0.iter();
        all.map(|s| [s[0], s[1], s[2]].map(f32::from_bits))
    }

    /// The part of the model that a splat belongs to
    pub fn parts(&self) -> impl Iterator<Item = usize> {
        let all = self.data.as_chunks::<WIDTH>().0.iter();
        all.map(|s| s[3] as usize & 0xffff)
    }

    /// Adds all of another one as a part of its own. The degree becomes the larger one.
    pub fn append(&mut self, other: &Splats, part: u16) {
        if other.degree > self.degree {
            self.shine = widened(&self.shine, self.degree, other.degree, self.len());
            self.degree = other.degree;
        }
        for s in other.data.as_chunks::<WIDTH>().0 {
            let mut s = *s;
            s[3] = s[3] & 0xffff_0000 | part as u32;
            self.data.extend(s);
        }
        let shine = widened(&other.shine, other.degree, self.degree, other.len());
        self.shine.extend(shine);
    }
}

fn widened(shine: &[u32], from: usize, to: usize, count: usize) -> Vec<u32> {
    let (from, to) = (SHINE[from], SHINE[to]);
    // No color at all
    let zero = 1023 << 21 | 511 << 11 | 1023;
    let mut out = Vec::with_capacity(count * to);
    for i in 0..count {
        let own = &shine[i * from..(i + 1) * from];
        out.extend(own);
        if to > from {
            let start = out.len();
            out.resize(start + to - from, zero);
            if from == 0 {
                out[start] = 0;
            }
        }
    }
    out
}

/// 2 bits for which of w, x, y and z is the largest, and 10 for each of the others
fn turn([x, y, z, w]: [f32; 4]) -> u32 {
    let length = (w * w + x * x + y * y + z * z).sqrt();
    if !(length > 1e-12 && length.is_finite()) {
        return turn([0.0, 0.0, 0.0, 1.0]);
    }
    let mut found = (0, w, [x, y, z]);
    for other in [(1, x, [w, y, z]), (2, y, [w, x, z]), (3, z, [w, x, y])] {
        if other.1.abs() > found.1.abs() {
            found = other;
        }
    }
    let (most, largest, others) = found;
    let scale = std::f32::consts::SQRT_2 * 511.0 / length * largest.signum();
    let [a, b, c] = others.map(|v| (rounded(v * scale).clamp(-511, 511) + 511) as u32);
    most << 30 | a << 20 | b << 10 | c
}

/// The nearest whole number. WASM has no instruction for `round`, and this runs for every number.
#[inline]
fn rounded(v: f32) -> i32 {
    (v + 0.5f32.copysign(v)) as i32
}

/// A float in 16 bits. Too large ones become the largest one, and tiny ones 0.
fn half(v: f32) -> u32 {
    let v = if v.is_nan() { 0.0 } else { v };
    let sign = v.to_bits() >> 16 & 0x8000;
    let v = v.abs().min(65504.0);
    if v < 6.103_515_6e-5 {
        return sign;
    }
    // Adding half a step rounds, also to the next power of two.
    let bits = v.to_bits() + (1 << 12);
    sign | ((bits >> 13) - (112 << 10)).min(0x7bff)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(h: u32) -> f32 {
        let sign = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
        match h & 0x7fff {
            0 => 0.0,
            v => sign * f32::from_bits((v << 13) + (112 << 23)),
        }
    }

    fn one() -> Splat {
        Splat {
            place: [1.0, -2.0, 3.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            size: [-3.0, 0.5, f32::NEG_INFINITY],
            color: [1.25, -0.5, 0.3],
            opacity: 0.5,
        }
    }

    #[test]
    fn keeps_the_numbers_of_a_splat() {
        let mut all = Splats::new(0, 1);
        all.add(&one(), &[]);
        assert_eq!(all.places().collect::<Vec<_>>(), [[1.0, -2.0, 3.0]]);
        let d = &all.data;
        assert_eq!(d[3], 32768 << 16);
        let halves = [
            d[5] & 0xffff,
            d[5] >> 16,
            d[6] & 0xffff,
            d[6] >> 16,
            d[7] & 0xffff,
            d[7] >> 16,
        ];
        let want = [-3.0, 0.5, -60.0, 1.25, -0.5, 0.3];
        for (h, want) in halves.into_iter().zip(want) {
            assert!((whole(h) - want).abs() < 2e-4, "{want}");
        }
    }

    #[test]
    fn halves_are_rounded_and_have_an_end() {
        assert_eq!(whole(half(1.0)), 1.0);
        assert_eq!(whole(half(2047.7)), 2048.0);
        assert_eq!(whole(half(-1e9)), -65504.0);
        assert_eq!(half(1e-9), 0);
        assert_eq!(half(f32::NAN), 0);
    }

    #[test]
    fn rotations_come_back() {
        for q in [
            [0.0, 0.0, 0.0, 1.0],
            [0.1, -0.7, 0.2, 0.4],
            [-3.0, 0.5, 0.5, -1.0],
        ] {
            let bits = turn(q);
            let most = (bits >> 30) as usize;
            let mut v = [bits >> 20, bits >> 10, bits]
                .map(|v| ((v & 1023) as f32 - 511.0) / 511.0 / std::f32::consts::SQRT_2)
                .to_vec();
            let rest: f32 = v.iter().map(|v| v * v).sum();
            v.insert(most, (1.0 - rest).sqrt());
            let length = q.iter().map(|v| v * v).sum::<f32>().sqrt();
            let same = v[1] * q[0] + v[2] * q[1] + v[3] * q[2] + v[0] * q[3];
            assert!((same.abs() / length - 1.0).abs() < 1e-5, "{q:?}");
        }
    }

    #[test]
    fn leaves_out_what_is_broken_or_cannot_be_seen() {
        let mut all = Splats::new(0, 0);
        let nan = f32::NAN;
        for s in [
            Splat {
                place: [nan, 0.0, 0.0],
                ..one()
            },
            Splat {
                rotation: [nan; 4],
                ..one()
            },
            Splat {
                size: [f32::INFINITY; 3],
                ..one()
            },
            Splat {
                size: [nan; 3],
                ..one()
            },
            Splat {
                opacity: 0.0,
                ..one()
            },
            Splat {
                opacity: nan,
                ..one()
            },
        ] {
            all.add(&s, &[]);
        }
        assert!(all.is_empty());
    }

    #[test]
    fn parts_with_another_degree_go_together() {
        let mut all = Splats::new(0, 0);
        all.add(&one(), &[]);
        let mut other = Splats::new(1, 0);
        other.add(&one(), &[[0.5, 0.0, -0.5]; 3]);
        all.append(&other, 7);
        assert_eq!(all.degree, 1);
        assert_eq!(all.parts().collect::<Vec<_>>(), [0, 7]);
        assert_eq!(all.shine.len(), 8);
        // No light at all, and the numbers of the other one
        assert_eq!(all.shine[0], 0);
        assert_eq!(f32::from_bits(all.shine[4]), 0.5);
        assert_eq!(all.shine[5], 2046 << 21 | 511 << 11);
    }
}
