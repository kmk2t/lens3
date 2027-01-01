//! XYZ: a line of numbers for every point. Nothing says what follows the place, so the numbers of the
//! first lines have to tell.

use crate::{Cloud, Point};
use miru3d_glb_writer::Failure;

/// How many lines are looked at
const LOOK: usize = 1000;
/// How many numbers of a line are read
const WIDE: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Three {
    /// From 0 to 255
    Bytes,
    /// From 0 to 1
    Parts,
    Normal,
}

pub fn read(bytes: &[u8]) -> Result<Cloud, Failure> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let lines = || {
        bytes
            .split(|b| matches!(b, b'\n' | b'\r'))
            .map(<[u8]>::trim_ascii)
            .filter(|l| !l.is_empty() && !l.starts_with(b"#") && !l.starts_with(b"//"))
    };
    // The names of the columns, or how many points there are
    let heads = lines().take_while(|l| numbers(l).is_none_or(|(_, n)| n == 1));
    let heads = heads.take(3).count();
    // In chemistry, files of this name have a number, a title and the atoms.
    if lines().take(3).any(is_atom) {
        return Err(Failure::format("this XYZ has the atoms of a molecule"));
    }
    if heads == 3 {
        return Err(Failure::broken(
            "the XYZ does not begin with lines of numbers",
        ));
    }
    let first: Vec<_> = lines().skip(heads).take(LOOK).filter_map(numbers).collect();
    let wide = first.iter().map(|(_, n)| *n).min().unwrap_or(0);
    if wide == 0 {
        return Err(Failure::empty("the XYZ has no points"));
    }
    if wide < 3 {
        return Err(Failure::broken(
            "the points of the XYZ have less than 3 numbers",
        ));
    }
    let tell = |at: usize| -> Option<Three> {
        let some = first.iter().map(|(v, _)| [v[at], v[at + 1], v[at + 2]]);
        three(some)
    };
    let mut color = None;
    let mut normal = None;
    // The strength of the light may come before the color, or after it.
    let starts: &[usize] = match wide {
        ..6 => &[],
        6 => &[3],
        7 | 8 => &[4, 3],
        9 => &[3, 6],
        _ => &[4, 7, 3, 6],
    };
    let mut taken: Vec<usize> = vec![];
    for &at in starts {
        if at + 3 > wide || taken.iter().any(|t| t.abs_diff(at) < 3) {
            continue;
        }
        match tell(at) {
            Some(Three::Normal) if normal.is_none() => normal = Some(at),
            Some(Three::Bytes) if color.is_none() => color = Some((at, 255.0)),
            Some(Three::Parts) if color.is_none() => color = Some((at, 1.0)),
            _ => continue,
        }
        taken.push(at);
    }
    let mut cloud = Cloud {
        has_normals: normal.is_some(),
        has_colors: color.is_some(),
        has_intensity: wide == 4 || (wide == 7 && taken.len() == 1),
        ..Cloud::default()
    };
    for (i, line) in lines().enumerate().skip(heads) {
        let (v, n) = numbers(line).unwrap_or_default();
        if n < 3 {
            return Err(Failure::broken(format!(
                "line {} of the XYZ is not a point",
                i + 1
            )));
        }
        let part = |at: usize| [v[at], v[at + 1], v[at + 2]];
        cloud.add(&Point {
            place: part(0),
            normal: normal.map_or([0.0; 3], |at| part(at).map(|v| v as f32)),
            color: color.map_or([0.0; 3], |(at, whole)| part(at).map(|v| (v / whole) as f32)),
        })?;
    }
    Ok(cloud)
}

/// The numbers of a line and how many there are, or nothing if there is something else in it
fn numbers(line: &[u8]) -> Option<([f64; WIDE], usize)> {
    let line = std::str::from_utf8(line).ok()?;
    let mut out = [0.0; WIDE];
    let mut n = 0;
    let words = line
        .split(|c: char| c.is_ascii_whitespace() || c == ',' || c == ';')
        .filter(|w| !w.is_empty());
    for word in words.take(WIDE) {
        out[n] = word.parse().ok()?;
        n += 1;
    }
    Some((out, n))
}

/// The short name of an element, and where it is
fn is_atom(line: &[u8]) -> bool {
    let end = line.iter().position(u8::is_ascii_whitespace);
    let (name, rest) = line.split_at(end.unwrap_or(line.len()));
    let short = name.len() <= 2 && name.iter().all(u8::is_ascii_alphabetic);
    short && numbers(rest).is_some_and(|(_, n)| n >= 3)
}

fn three(all: impl Iterator<Item = [f64; 3]> + Clone) -> Option<Three> {
    let long = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    if all.clone().all(|v| (long(v) - 1.0).abs() < 0.01) {
        // Pure red, green and blue are as long as a normal. But a surface that only looks along the
        // axes, and never back, is no more likely than such colors.
        let pure = all
            .clone()
            .all(|v| v.iter().all(|c| *c == 0.0 || *c == 1.0));
        return Some(if pure { Three::Parts } else { Three::Normal });
    }
    let mut numbers = all.flatten();
    if numbers.clone().all(|c| (0.0..=1.0).contains(&c)) {
        return Some(Three::Parts);
    }
    let byte = |c: f64| (0.0..=255.0).contains(&c) && c.fract() == 0.0;
    numbers.all(byte).then_some(Three::Bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_glb_writer::Code;

    #[test]
    fn tells_what_the_numbers_are() {
        let read = |t: &str| read(t.as_bytes()).unwrap();
        let bare = read("1 2 3\r\n4 5 6\r\n");
        assert_eq!(bare.positions, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert!(!bare.has_colors && !bare.has_normals && !bare.has_intensity);
        let c = read("// X Y Z R G B\n1,2,3,255,0,0\n4,5,6,0,255,0\n");
        assert_eq!(c.colors, [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0]);
        let c = read("x;y;z;r;g;b\n1;2;3;1;0;0\n4;5;6;0;0.5;0.2\n");
        assert_eq!(c.colors[..4], [1.0, 0.0, 0.0, 1.0]);
        let c = read("1 2 3 0 0 -1\n4 5 6 0.6 0 0.8\n");
        assert_eq!(c.normals, [0.0, 0.0, -1.0, 0.6, 0.0, 0.8]);
        assert!(!c.has_colors);
        // With a count, and with the strength of the light before the color
        let c = read("2\n1 2 3 -1200 255 0 0\n4 5 6 80 0 255 0\n");
        assert_eq!(c.colors, [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0]);
        assert!(c.has_intensity);
        let c = read("1 2 3 255 0 0 0.6 0 0.8\n4 5 6 0 255 0 0 1 0\n");
        assert!(c.has_colors && c.has_normals);
        assert!(read("1 2 3 0.5\n4 5 6 0.7\n").has_intensity);
    }

    #[test]
    fn keeps_the_detail_of_places_far_away() {
        let c = read(b"500000.125 4649776.25 10.5\n500001.375 4649775.5 11\n").unwrap();
        assert_eq!(c.positions, [0.125, 0.25, -0.5, 1.375, -0.5, 0.0]);
    }

    #[test]
    fn says_what_is_wrong() {
        let code = |t: &str| read(t.as_bytes()).err().unwrap().code;
        assert_eq!(code("3\nwater\nO 0 0 0\nH 0 0 1\nH 0 1 0\n"), Code::Format);
        assert_eq!(code("1\n\nHe 0 0 0\n"), Code::Format);
        assert_eq!(code("one\ntwo\nthree\nfour"), Code::Broken);
        assert_eq!(code("1 2\n3 4\n"), Code::Broken);
        assert_eq!(code("1 2 3\n4 5\n6 7 8"), Code::Broken);
        assert_eq!(code("1 2 3\n4 5 6\nend\n"), Code::Broken);
        assert_eq!(code("# nothing\n"), Code::Empty);
    }
}
