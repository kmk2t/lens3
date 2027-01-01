//! PCD, from the Point Cloud Library: a header of text, and the points as text or as bytes

use crate::{Cloud, Point, lzf};
use miru3d_glb_writer::{Bytes, Failure, most, room, unpacked as allowed};

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"# .PCD") || bytes.starts_with(b"VERSION ") || bytes.starts_with(b"FIELDS ")
}

/// What a number of a point is for
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Place(usize),
    Normal(usize),
    /// Red, green and blue in one number
    Rgb,
    Color(usize),
    Intensity,
    Nothing,
}

struct Field {
    kind: u8,
    size: usize,
    count: usize,
    of: Use,
}

fn use_of(name: &str) -> Use {
    match name {
        "x" => Use::Place(0),
        "y" => Use::Place(1),
        "z" => Use::Place(2),
        "normal_x" | "nx" => Use::Normal(0),
        "normal_y" | "ny" => Use::Normal(1),
        "normal_z" | "nz" => Use::Normal(2),
        "rgb" | "rgba" => Use::Rgb,
        "r" | "red" => Use::Color(0),
        "g" | "green" => Use::Color(1),
        "b" | "blue" => Use::Color(2),
        "intensity" | "i" => Use::Intensity,
        _ => Use::Nothing,
    }
}

#[derive(Default)]
struct Header {
    fields: Vec<Field>,
    points: usize,
    data: String,
}

pub fn read(bytes: &[u8]) -> Result<Cloud, Failure> {
    let mut rest = bytes;
    let mut header = header(&mut rest)?;
    header.fields.retain(|f| f.count > 0);
    let has = |of: Use| header.fields.iter().any(|f| f.of == of);
    if !(0..3).all(|k| has(Use::Place(k))) {
        return Err(Failure::broken("the points of the PCD have no x, y and z"));
    }
    let mut cloud = Cloud {
        has_normals: (0..3).all(|k| has(Use::Normal(k))),
        has_colors: has(Use::Rgb) || (0..3).all(|k| has(Use::Color(k))),
        has_intensity: has(Use::Intensity),
        ..Cloud::default()
    };
    let size = (header.fields.iter())
        .try_fold(0usize, |sum, f| {
            sum.checked_add(f.size.checked_mul(f.count)?)
        })
        .ok_or_else(|| Failure::too_large("a point of the PCD has too many numbers"))?;
    let count = header.points;
    let lost = || Failure::truncated(format!("the PCD has less than {count} points"));
    match &header.data[..] {
        "ascii" => {
            let mut lines = rest
                .split(|b| *b == b'\n')
                .map(<[u8]>::trim_ascii)
                .filter(|l| !l.is_empty());
            for _ in 0..count {
                text_point(lines.next().ok_or_else(lost)?, &header.fields, &mut cloud)?;
            }
        }
        "binary" => {
            for i in 0..count {
                let at = i
                    .checked_mul(size)
                    .and_then(|at| rest.get(at..)?.get(..size));
                let bytes = at.ok_or_else(lost)?;
                let mut point = Point::default();
                let mut at = 0;
                for f in &header.fields {
                    set(&mut point, f, &bytes[at..]);
                    at += f.size * f.count;
                }
                cloud.add(&point)?;
            }
        }
        "binary_compressed" => {
            let mut b = Bytes::new(rest);
            let [packed, unpacked] = [b.u32()?, b.u32()?];
            let packed = b.take(packed as usize)?;
            if count.checked_mul(size) != Some(unpacked as usize) {
                return Err(Failure::broken(
                    "the size of the points of the PCD does not fit",
                ));
            }
            if unpacked as usize > allowed(most(usize::MAX, 1)) {
                return Err(Failure::too_large(
                    "the points of the PCD unpack to too much",
                ));
            }
            let all = lzf::unpack(packed, unpacked as usize)?;
            for i in 0..count {
                let mut point = Point::default();
                // All numbers of a field, then those of the next one
                let mut at = 0;
                for f in &header.fields {
                    let step = f.size * f.count;
                    set(&mut point, f, &all[at + i * step..]);
                    at += step * count;
                }
                cloud.add(&point)?;
            }
        }
        other => {
            return Err(Failure::format(format!(
                "the points of the PCD are \"{other}\""
            )));
        }
    }
    Ok(cloud)
}

fn header(rest: &mut &[u8]) -> Result<Header, Failure> {
    let mut out = Header::default();
    let mut names: Vec<&str> = vec![];
    let [mut sizes, mut counts] = [vec![], vec![]];
    let mut kinds: Vec<u8> = vec![];
    let mut grid = [None, None];
    let mut points = None;
    let whole = |v: &str| v.parse::<usize>().map_err(|_| wrong(v));
    while out.data.is_empty() {
        let end = rest.iter().position(|b| *b == b'\n');
        let end = end.ok_or_else(|| Failure::truncated("the header of the PCD does not end"))?;
        let line = std::str::from_utf8(&rest[..end]).unwrap_or("#").trim();
        *rest = &rest[end + 1..];
        // A word takes far more memory than its letters.
        room(line.len(), 40)?;
        let mut words = line.split_ascii_whitespace();
        let word = words.next().unwrap_or("#");
        match word {
            "FIELDS" | "COLUMNS" => names = words.collect(),
            "SIZE" => sizes = words.map(whole).collect::<Result<_, _>>()?,
            "TYPE" => kinds = words.map(|w| w.as_bytes()[0]).collect(),
            "COUNT" => counts = words.map(whole).collect::<Result<_, _>>()?,
            "WIDTH" => grid[0] = words.next().map(whole).transpose()?,
            "HEIGHT" => grid[1] = words.next().map(whole).transpose()?,
            "POINTS" => points = words.next().map(whole).transpose()?,
            "DATA" => out.data = words.next().ok_or_else(|| wrong(line))?.into(),
            // Where the scanner was does not move the points.
            "VERSION" | "VIEWPOINT" => {}
            w if w.starts_with('#') => {}
            _ => return Err(wrong(line)),
        }
    }
    let on_grid = || grid[0]?.checked_mul(grid[1].unwrap_or(1));
    out.points = points
        .or_else(on_grid)
        .ok_or_else(|| Failure::broken("the PCD does not say how many points it has"))?;
    if counts.is_empty() {
        counts = vec![1; names.len()];
    }
    if [sizes.len(), kinds.len(), counts.len()] != [names.len(); 3] {
        return Err(Failure::broken("the fields of the PCD do not fit together"));
    }
    for (i, name) in names.iter().enumerate() {
        let (size, kind, count) = (sizes[i], kinds[i], counts[i]);
        let good = matches!((kind, size), (b'F', 4 | 8) | (b'I' | b'U', 1 | 2 | 4 | 8));
        // Some have a histogram of a few hundred numbers for every point.
        if !good || count > 1 << 16 {
            return Err(wrong(name));
        }
        out.fields.push(Field {
            kind,
            size,
            count,
            of: use_of(name),
        });
    }
    Ok(out)
}

fn wrong(what: &str) -> Failure {
    let what: String = what.chars().take(40).collect();
    Failure::broken(format!("the header of the PCD has \"{what}\""))
}

fn text_point(line: &[u8], fields: &[Field], cloud: &mut Cloud) -> Result<(), Failure> {
    let mut words = line
        .split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty())
        .map(|w| {
            std::str::from_utf8(w)
                .ok()
                .and_then(|w| w.parse::<f64>().ok())
        });
    let mut point = Point::default();
    for f in fields {
        for k in 0..f.count {
            let v = words.next().flatten();
            let v = v.ok_or_else(|| {
                Failure::broken("a point of the PCD has something that is not a number")
            })?;
            if k > 0 {
                continue;
            }
            // A color is the bits of the number, also when that has a fraction.
            let bits = if f.kind == b'F' {
                (v as f32).to_bits()
            } else {
                v as i64 as u32
            };
            put(&mut point, f, v, bits);
        }
    }
    cloud.add(&point)
}

/// `bytes` has all of the field.
fn set(point: &mut Point, f: &Field, bytes: &[u8]) {
    if f.of == Use::Nothing || f.count == 0 {
        return;
    }
    let mut all = [0; 8];
    all[..f.size].copy_from_slice(&bytes[..f.size]);
    let bits = u64::from_le_bytes(all);
    let v = match (f.kind, f.size) {
        (b'F', 4) => f32::from_bits(bits as u32).into(),
        (b'F', _) => f64::from_bits(bits),
        (b'I', 1) => (bits as i8).into(),
        (b'I', 2) => (bits as i16).into(),
        (b'I', 4) => (bits as i32).into(),
        (b'I', _) => bits as i64 as f64,
        _ => bits as f64,
    };
    put(point, f, v, bits as u32);
}

fn put(point: &mut Point, f: &Field, v: f64, bits: u32) {
    match f.of {
        Use::Place(k) => point.place[k] = v,
        Use::Normal(k) => point.normal[k] = v as f32,
        Use::Rgb => {
            let [b, g, r, _] = bits.to_le_bytes();
            point.color = [r, g, b].map(|c| f32::from(c) / 255.0);
        }
        Use::Color(k) => {
            let whole = if f.kind == b'F' { 1.0 } else { 255.0 };
            point.color[k] = (v / whole) as f32;
        }
        Use::Intensity | Use::Nothing => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_glb_writer::Code;

    const TEXT: &str = "# .PCD v0.7 - Point Cloud Data file format
VERSION 0.7
FIELDS x y z rgb ring
SIZE 4 4 4 4 2
TYPE F F F U U
COUNT 1 1 1 1 2
WIDTH 3
HEIGHT 1
VIEWPOINT 0 0 0 1 0 0 0
POINTS 3
DATA ascii
1 2 3 16711680 7 7
nan nan nan 0 7 7
4 5 6 65280 7 7
";

    fn check(c: &Cloud) {
        assert_eq!(c.positions, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        assert_eq!(c.colors, [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0]);
        assert!(!c.has_normals && !c.has_intensity);
    }

    #[test]
    fn reads_text() {
        assert!(is(TEXT.as_bytes()));
        check(&read(TEXT.as_bytes()).unwrap());
        check(&read(TEXT.replace('\n', "\r\n").as_bytes()).unwrap());
        // The same colors, as the numbers with those bits
        let float = TEXT
            .replace("F F F U", "F F F F")
            .replace("16711680", "2.3418052e-38")
            .replace("65280", "9.147676e-41");
        check(&read(float.as_bytes()).unwrap());
    }

    #[test]
    fn reads_bytes() {
        let head = TEXT.split("ascii").next().unwrap();
        let mut file = format!("{head}binary\n").into_bytes();
        for (place, color) in [
            ([1.0, 2.0, 3.0], 0xff0000u32),
            ([f32::NAN; 3], 0),
            ([4.0, 5.0, 6.0], 0xff00),
        ] {
            file.extend(place.iter().flat_map(|v| v.to_le_bytes()));
            file.extend(color.to_le_bytes());
            file.extend([7, 0, 7, 0]);
        }
        check(&read(&file).unwrap());
        let e = read(&file[..file.len() - 1]).err().unwrap();
        assert_eq!(e.code, Code::Truncated, "{e}");
    }

    #[test]
    fn refuses_what_does_not_fit() {
        for (from, to) in [
            ("FIELDS x", "FIELDS a"),
            ("SIZE 4", "SIZE 3"),
            ("SIZE 4 4", "SIZE 4"),
            ("COUNT 1", "COUNT 99999999999"),
            ("POINTS 3", "POINTS 4"),
            ("4 5 6", "4 5 x"),
            ("DATA ascii", "DATA zip"),
        ] {
            assert!(read(TEXT.replace(from, to).as_bytes()).is_err(), "{to}");
        }
    }
}
