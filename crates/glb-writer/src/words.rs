//! Reads numbers out of a text, 8 letters at a time. Large models as text are mostly numbers.

use crate::STEP;

const ONES: u64 = 0x0101_0101_0101_0101;
const TOPS: u64 = ONES << 7;

/// 10 to the power of the index, all of which a float of 64 bits holds exactly
const POWERS: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// One divided by these, as near as a float of 64 bits comes
const PARTS: [f64; 23] = {
    let mut out = [1.0; 23];
    let mut i = 0;
    while i < 23 {
        out[i] /= POWERS[i];
        i += 1;
    }
    out
};

const WHOLE: [u64; 20] = {
    let mut out = [1; 20];
    let mut i = 1;
    while i < 20 {
        out[i] = out[i - 1] * 10;
        i += 1;
    }
    out
};

/// 8 letters, the first one in the lowest bits. Past the end there are zeros.
#[inline(always)]
fn eight(bytes: &[u8], at: usize) -> u64 {
    match bytes.get(at..).and_then(|rest| rest.first_chunk()) {
        Some(b) => u64::from_le_bytes(*b),
        None => last(bytes, at),
    }
}

#[cold]
fn last(bytes: &[u8], at: usize) -> u64 {
    let rest = bytes.get(at..).unwrap_or_default();
    let mut b = [0; 8];
    b[..rest.len()].copy_from_slice(rest);
    u64::from_le_bytes(b)
}

/// The top bits of the letters that are no digits. Above the first one, others can be wrong.
/// `x` has digits as 0 to 9.
#[inline(always)]
fn no_digits(x: u64) -> u64 {
    // What is above 9 gets its top bit, and a carry only reaches what comes after it.
    (x.wrapping_add(ONES * 0x76) | x) & TOPS
}

/// What digits make that end at the last of the 8 letters, with zeros in front of them
#[inline(always)]
fn add_up(x: u64) -> u64 {
    let x = x.wrapping_mul(10 * (1 << 8) + 1) >> 8;
    let x = (x & 0x00ff_00ff_00ff_00ff).wrapping_mul(100 * (1 << 16) + 1) >> 16;
    (x & 0x0000_ffff_0000_ffff).wrapping_mul(10_000 * (1 << 32) + 1) >> 32
}

/// Up to 7 digits at `at` and how many they are, or 0 when they are not as many
#[inline(always)]
pub fn few_digits(bytes: &[u8], at: usize) -> (u32, usize) {
    let x = eight(bytes, at) ^ (ONES * u64::from(b'0'));
    let bits = no_digits(x).trailing_zeros() & 0x78;
    if bits == 0 || bits == 64 {
        return (0, 0);
    }
    (add_up(x << (64 - bits)) as u32, bits as usize / 8)
}

/// Where `byte` is next, from `at` on
pub fn find(bytes: &[u8], mut at: usize, byte: u8) -> Option<usize> {
    let wanted = ONES * u64::from(byte);
    // The lowest bit of these is right. Above it, a borrow can set others.
    let same = |x: u64| (x ^ wanted).wrapping_sub(ONES) & !(x ^ wanted) & TOPS;
    while at < bytes.len() {
        at = skip(bytes, at, &same);
        let found = same(eight(bytes, at));
        if found != 0 {
            return Some(at + found.trailing_zeros() as usize / 8).filter(|i| *i < bytes.len());
        }
        at += 8;
    }
    None
}

/// Goes on while there is nothing in the next 32 letters, but not for too long in one call.
#[inline(never)]
fn skip(bytes: &[u8], at: usize, same: &impl Fn(u64) -> u64) -> usize {
    let rows = bytes.get(at..).unwrap_or_default().as_chunks::<32>().0;
    let none = |row: &&[u8; 32]| {
        let eight = |i: usize| same(u64::from_le_bytes(row.as_chunks::<8>().0[i]));
        eight(0) | eight(1) | eight(2) | eight(3) == 0
    };
    at + 32 * rows.iter().take(STEP).take_while(none).count()
}

/// The number that the digits at `at` make, and how many they are. From 20 on, it is not right.
pub fn digits(bytes: &[u8], at: usize) -> (u64, usize) {
    let (mut all, mut count) = (0u64, 0);
    loop {
        let x = eight(bytes, at + count) ^ (ONES * u64::from(b'0'));
        let n = no_digits(x).trailing_zeros() as usize / 8;
        if n == 0 {
            return (all, count);
        }
        let x = add_up(x << (64 - 8 * n));
        all = all.wrapping_mul(WHOLE[n]).wrapping_add(x);
        count += n;
        if n < 8 {
            return (all, count);
        }
    }
}

/// The number at `at`, where a word has to start, and where the word ends. Every letter up to the
/// space ends one. It is the same number that `parse` makes, and nothing when that fails.
pub fn float(bytes: &[u8], at: usize) -> (Option<f32>, usize) {
    if let Some((v, end)) = tiny(bytes, at).or_else(|| short(bytes, at)) {
        return (Some(v), end);
    }
    let end = word(bytes, at);
    let text = std::str::from_utf8(&bytes[at..end]);
    (text.ok().and_then(|t| t.parse().ok()), end)
}

/// The end of the word at `at`
pub fn word(bytes: &[u8], at: usize) -> usize {
    let rest = bytes.get(at..).unwrap_or_default();
    at + rest.iter().take_while(|b| **b > b' ').count()
}

/// A number of up to 7 letters after its sign, like most of them, or nothing when it is not one
#[inline(always)]
pub fn tiny(bytes: &[u8], at: usize) -> Option<(f32, usize)> {
    let minus = bytes.get(at) == Some(&b'-');
    let at = at + usize::from(minus);
    let x = eight(bytes, at) ^ (ONES * u64::from(b'0'));
    let point = no_digits(x).trailing_zeros() & 0x78;
    if point == 64 {
        return None;
    }
    let (mut x, mut end, mut part) = (x, point, 0);
    if (x >> point) as u8 == b'.' ^ b'0' {
        // The digits before the point move up to those after it, and a zero comes first.
        let before = (1 << point) - 1;
        x = (x & before) << 8 | x & !(before << 8 | 0xff);
        end = no_digits(x).trailing_zeros() & 0x78;
        part = (end - 8 - point) as usize / 8;
        if end == 8 {
            return None;
        }
    }
    if end == 0 || end == 64 || (x >> end) as u8 ^ b'0' > b' ' {
        return None;
    }
    // At most 7 digits, which a float of 64 bits holds. The product is off by less than 2 of its
    // last places. Halfway between two floats of 32 bits, that could be the wrong side.
    let v = add_up(x << (64 - end)) as u32 as f64 * PARTS[part];
    if (v.to_bits() & 0x1fff_ffff).abs_diff(0x1000_0000) < 4 {
        return None;
    }
    let v = v as f32;
    Some((if minus { -v } else { v }, at + end as usize / 8))
}

/// Most other numbers: few enough digits that one division gives the right float
fn short(bytes: &[u8], at: usize) -> Option<(f32, usize)> {
    let byte = |at: usize| bytes.get(at).copied().unwrap_or(b' ');
    let minus = byte(at) == b'-';
    let mut at = at + usize::from(minus);
    let (mut all, mut count) = digits(bytes, at);
    at += count;
    let mut power = 0;
    if byte(at) == b'.' {
        let (part, n) = digits(bytes, at + 1);
        if count + n > 19 {
            return None;
        }
        all = all * WHOLE[n] + part;
        at += 1 + n;
        count += n;
        power = -(n as i32);
    }
    if count == 0 || count > 19 {
        return None;
    }
    if byte(at) | 32 == b'e' {
        let sign = byte(at + 1);
        let start = at + 1 + usize::from(matches!(sign, b'-' | b'+'));
        let (e, n) = digits(bytes, start);
        if n == 0 || n > 3 {
            return None;
        }
        power += if sign == b'-' { -(e as i32) } else { e as i32 };
        at = start + n;
    }
    if byte(at) > b' ' {
        return None;
    }
    let by = *POWERS.get(power.unsigned_abs() as usize)?;
    let v = all as f64;
    let v = if power < 0 { v / by } else { v * by };
    // This is off by less than 2 of its last places. Halfway between two floats of 32 bits, that
    // could be the wrong side.
    let near = (v.to_bits() & 0x1fff_ffff).abs_diff(0x1000_0000) < 4;
    if near || (v != 0.0 && !(1e-37..3e38).contains(&v)) {
        return None;
    }
    let v = v as f32;
    Some((if minus { -v } else { v }, at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_what_the_slow_way_makes_of_them() {
        let mut texts: Vec<String> = [
            "0",
            "-0",
            "7",
            "-1.5",
            "1.",
            ".5",
            "-.25",
            "1e3",
            "1E-3",
            "1.5e+2",
            "1e22",
            "1e23",
            "1e-45",
            "3.4028236e38",
            "1e39",
            "16777217",
            "16777217.0000001",
            "123456789012345678",
            "1234567890123456789012",
            "0.000000000000000000001",
            "0.1000000014901161",
            "9e99",
            "1.00000005960464477539",
            "1.000000059604644775390625",
            "8388609.5",
            "+2.5",
            "nan",
            "inf",
            "-infinity",
            "0.5",
            "-0.25",
            "1234567",
            "-1234567",
            "12.3456",
            "123456.",
            "0.12345",
            ".123456",
            "5.",
            "00000000000000000000012",
            "12345678",
            "123456789",
        ]
        .map(String::from)
        .to_vec();
        // A walk over all kinds of floats, as they are written and with fewer digits
        let mut bits = 1u32;
        for _ in 0..100_000 {
            bits = bits.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = f32::from_bits(bits);
            let small = (bits >> 8) as f32 / 1e6;
            texts.extend([format!("{v}"), format!("{v:e}"), format!("{small:.5}")]);
            texts.push(format!("{}", f64::from(small) / 3.0));
        }
        for text in &texts {
            let (v, end) = float(format!("{text} 8").as_bytes(), 0);
            let want: f32 = text.parse().unwrap();
            assert_eq!(v.map(f32::to_bits), Some(want.to_bits()), "{text}");
            assert_eq!(end, text.len());
            let (v, end) = float(text.as_bytes(), 0);
            assert_eq!(v.map(f32::to_bits), Some(want.to_bits()), "{text}");
            assert_eq!(end, text.len());
        }
        for text in [
            "", "-", ".", "e5", "1e", "1e+", "1x", "1.2.3", "--1", "1_0", "0x10", "1/2",
        ] {
            assert_eq!(float(text.as_bytes(), 0), (None, text.len()), "{text}");
        }
    }

    #[test]
    fn a_letter_is_found_wherever_it_is() {
        for len in 0..40 {
            for at in 0..len {
                let mut text = vec![b'n'; len];
                text[at] = b'm';
                assert_eq!(find(&text, 0, b'm'), Some(at));
                assert_eq!(find(&text, at + 1, b'm'), None);
            }
            assert_eq!(find(&vec![b'n'; len], 0, 0), None);
        }
    }
}
