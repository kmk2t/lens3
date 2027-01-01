//! PLY with splats, as the program that came with the paper writes it, and the smaller one of
//! PlayCanvas, whose splats are in groups of 256 with whole numbers.

use crate::{degree_of, room};
use miru3d_glb_writer::Failure;
use miru3d_splats::{COEFFICIENTS, FLAT, Splat, Splats};
use std::borrow::Cow;
use std::f32::consts::LOG2_E;

#[derive(Clone, Copy)]
enum Kind {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Kind {
    fn new(name: &str) -> Option<Kind> {
        Some(match name {
            "char" | "int8" => Kind::I8,
            "uchar" | "uint8" => Kind::U8,
            "short" | "int16" => Kind::I16,
            "ushort" | "uint16" => Kind::U16,
            "int" | "int32" => Kind::I32,
            "uint" | "uint32" => Kind::U32,
            "float" | "float32" => Kind::F32,
            "double" | "float64" => Kind::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Kind::I8 | Kind::U8 => 1,
            Kind::I16 | Kind::U16 => 2,
            Kind::I32 | Kind::U32 | Kind::F32 => 4,
            Kind::F64 => 8,
        }
    }

    fn read(self, b: &[u8], big: bool) -> f64 {
        let mut all = [0; 8];
        for (i, to) in all[..self.size()].iter_mut().enumerate() {
            *to = b[if big { self.size() - 1 - i } else { i }];
        }
        let [a, b, c, d, ..] = all;
        match self {
            Kind::I8 => (a as i8).into(),
            Kind::U8 => a.into(),
            Kind::I16 => i16::from_le_bytes([a, b]).into(),
            Kind::U16 => u16::from_le_bytes([a, b]).into(),
            Kind::I32 => i32::from_le_bytes([a, b, c, d]).into(),
            Kind::U32 => u32::from_le_bytes([a, b, c, d]).into(),
            Kind::F32 => f32::from_le_bytes([a, b, c, d]).into(),
            Kind::F64 => f64::from_le_bytes(all),
        }
    }
}

struct Column {
    name: String,
    kind: Kind,
    at: usize,
}

/// All elements of one name
struct Table<'a> {
    name: String,
    count: usize,
    columns: Vec<Column>,
    /// Bytes for every element
    width: usize,
    big: bool,
    data: Cow<'a, [u8]>,
}

impl Table<'_> {
    fn column(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    fn need(&self, name: &str) -> Result<&Column, Failure> {
        let missing = || Failure::broken(format!("the splats have no {name}"));
        self.column(name).ok_or_else(missing)
    }

    fn all<const N: usize>(&self, names: [&str; N]) -> Result<[&Column; N], Failure> {
        let found: Result<Vec<&Column>, Failure> = names.iter().map(|n| self.need(n)).collect();
        found?.try_into().map_err(|_| Failure::broken("columns"))
    }

    fn get(&self, row: usize, c: &Column) -> f64 {
        c.kind.read(&self.data[row * self.width + c.at..], self.big)
    }

    fn float(&self, row: usize, c: &Column) -> f32 {
        self.get(row, c) as f32
    }
}

/// Whether the file can be told to be one by its bytes
pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ply\n") || bytes.starts_with(b"ply\r")
}

fn tables(bytes: &[u8]) -> Result<Vec<Table<'_>>, Failure> {
    let end = b"end_header";
    let end = bytes.windows(end.len()).position(|w| w == end);
    let end = end.ok_or_else(|| Failure::truncated("the header of the PLY has no end"))? + 10;
    // A line takes far more memory than its letters.
    miru3d_glb_writer::room(end, 20)?;
    let header = String::from_utf8_lossy(&bytes[..end]);
    // The body starts behind the end of the line, which has one or two characters.
    let mut body = &bytes[end..];
    for c in b"\r\n" {
        body = body.strip_prefix(&[*c]).unwrap_or(body);
    }
    let mut out: Vec<Table> = vec![];
    let mut format = "";
    for line in header.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["format", name, ..] => format = name,
            ["element", name, count] => out.push(Table {
                name: name.into(),
                count: count
                    .parse()
                    .map_err(|_| Failure::broken("a count in the PLY"))?,
                columns: vec![],
                width: 0,
                big: false,
                data: Cow::default(),
            }),
            ["property", "list", ..] => {
                return Err(Failure::broken("a PLY with splats has no lists"));
            }
            ["property", kind, name] => {
                let kind = Kind::new(kind)
                    .ok_or_else(|| Failure::broken("a type in the PLY is not known"))?;
                let table = out
                    .last_mut()
                    .ok_or_else(|| Failure::broken("the header of the PLY"))?;
                table.columns.push(Column {
                    name: name.into(),
                    kind,
                    at: table.width,
                });
                table.width += kind.size();
            }
            _ => {}
        }
    }
    let short =
        |t: &Table| Failure::truncated(format!("the PLY has less than {} {}", t.count, t.name));
    if format == "ascii" {
        let text = String::from_utf8_lossy(body);
        let mut words = text.split_ascii_whitespace();
        for t in &mut out {
            t.columns.iter_mut().enumerate().for_each(|(i, c)| {
                (c.kind, c.at) = (Kind::F64, i * 8);
            });
            t.width = t.columns.len() * 8;
            let mut data = vec![];
            for _ in 0..t.count.saturating_mul(t.columns.len()) {
                let word = words.next().ok_or_else(|| short(t))?;
                let v: f64 = word
                    .parse()
                    .map_err(|_| Failure::broken("a number in the PLY"))?;
                data.extend(v.to_le_bytes());
            }
            t.data = data.into();
        }
        return Ok(out);
    }
    for t in &mut out {
        t.big = format == "binary_big_endian";
        let size = t.count.checked_mul(t.width);
        let parts = size.and_then(|size| body.split_at_checked(size));
        let (own, rest) = parts.ok_or_else(|| short(t))?;
        t.data = own.into();
        body = rest;
    }
    Ok(out)
}

pub fn read(bytes: &[u8]) -> Result<Splats, Failure> {
    let all = tables(bytes)?;
    let table = |name: &str| all.iter().find(|t| t.name == name);
    let vertices = table("vertex").ok_or_else(|| Failure::empty("the PLY has no vertices"))?;
    if vertices.column("packed_position").is_some() {
        let chunks = table("chunk").ok_or_else(|| Failure::broken("the splats have no groups"))?;
        return packed(vertices, chunks, table("sh"));
    }
    plain(vertices)
}

/// The columns `f_rest_0`, `f_rest_1`, …: all of red, then all of green, then all of blue. Gives the
/// degree, and for every color the three columns.
fn rest(t: Option<&Table>) -> (usize, Vec<[usize; 3]>) {
    let Some(t) = t else {
        return (0, vec![]);
    };
    let at = |i: usize| {
        let name = format!("f_rest_{i}");
        t.columns.iter().position(|c| c.name == name)
    };
    let columns: Vec<usize> = (0..).map_while(at).collect();
    let each = columns.len() / 3;
    let degree = degree_of(each);
    let color = |i: usize| [columns[i], columns[i + each], columns[i + each * 2]];
    (degree, (0..COEFFICIENTS[degree]).map(color).collect())
}

fn plain(t: &Table) -> Result<Splats, Failure> {
    let place = t.all(["x", "y", "z"])?;
    let flat = t.all(["f_dc_0", "f_dc_1", "f_dc_2"])?;
    let turn = t.all(["rot_1", "rot_2", "rot_3", "rot_0"])?;
    let sides = t.all(["scale_0", "scale_1"])?;
    // Flat splats, which some programs make, have no third one.
    let depth = t.column("scale_2");
    let opacity = t.need("opacity")?;
    let (degree, rest) = rest(Some(t));
    let mut out = room(degree, t.count)?;
    let mut own = vec![];
    for i in 0..t.count {
        let of = |c: &Column| t.float(i, c);
        own.clear();
        own.extend(rest.iter().map(|c| c.map(|c| of(&t.columns[c]))));
        let [a, b] = sides.map(|c| of(c) * LOG2_E);
        let splat = Splat {
            place: place.map(of),
            rotation: turn.map(of),
            size: [a, b, depth.map_or(f32::NEG_INFINITY, |c| of(c) * LOG2_E)],
            color: flat.map(|c| 0.5 + FLAT * of(c)),
            opacity: 1.0 / (1.0 + (-of(opacity)).exp()),
        };
        out.add(&splat, &own);
    }
    Ok(out)
}

fn packed(t: &Table, chunks: &Table, shine: Option<&Table>) -> Result<Splats, Failure> {
    let columns = ["position", "rotation", "scale", "color"];
    let columns = columns.map(|n| format!("packed_{n}"));
    let columns = t.all([&columns[0], &columns[1], &columns[2], &columns[3]])?;
    let range = |name: &str| -> Result<[[&Column; 3]; 2], Failure> {
        let of = |end: &str| {
            let names = ["x", "y", "z"].map(|axis| format!("{end}_{name}{axis}"));
            chunks.all([&names[0], &names[1], &names[2]])
        };
        Ok([of("min")?, of("max")?])
    };
    let (places, sizes) = (range("")?, range("scale_")?);
    // Older files have the colors from 0 to 1.
    let names = |end: &str| ["r", "g", "b"].map(|c| format!("{end}_{c}"));
    let colors = |end: &str| {
        let n = names(end);
        chunks.all([&n[0], &n[1], &n[2]]).ok()
    };
    let colors = colors("min").zip(colors("max"));
    if chunks.count < t.count.div_ceil(256) {
        return Err(Failure::truncated("groups of splats are missing"));
    }
    let shine = shine.filter(|s| s.count >= t.count);
    let (degree, rest) = rest(shine);
    let mut out = room(degree, t.count)?;
    let mut own = vec![];
    for i in 0..t.count {
        let [place, turn, size, color] = columns.map(|c| t.get(i, c) as u32);
        let between = |v: [f32; 3], [min, max]: [[&Column; 3]; 2]| {
            let of = |c: &Column| chunks.float(i / 256, c);
            [0, 1, 2].map(|k| of(min[k]) * (1.0 - v[k]) + of(max[k]) * v[k])
        };
        let part = |v: u32, at: u32, bits: u32| {
            let most = (1u32 << bits) - 1;
            (v >> at & most) as f32 / most as f32
        };
        let three = |v: u32| [part(v, 21, 11), part(v, 11, 10), part(v, 0, 11)];
        let rgb = [part(color, 24, 8), part(color, 16, 8), part(color, 8, 8)];
        own.clear();
        if let Some(s) = shine {
            let of = |c: usize| s.float(i, &s.columns[c]) * (8.0 / 255.0) - 4.0;
            own.extend(rest.iter().map(|c| c.map(of)));
        }
        let splat = Splat {
            place: between(three(place), places),
            size: between(three(size), sizes).map(|v| v * LOG2_E),
            color: colors.map_or(rgb, |(min, max)| between(rgb, [min, max])),
            opacity: part(color, 0, 8),
            rotation: {
                let v = [part(turn, 20, 10), part(turn, 10, 10), part(turn, 0, 10)];
                let v = v.map(|v| (v - 0.5) * std::f32::consts::SQRT_2);
                let most = 1.0 - v.iter().map(|v| v * v).sum::<f32>();
                let mut q = v.to_vec();
                q.insert((turn >> 30) as usize, most.max(0.0).sqrt());
                [q[1], q[2], q[3], q[0]]
            },
        };
        out.add(&splat, &own);
    }
    Ok(out)
}
