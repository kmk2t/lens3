//! Reads Ogawa, the container of Alembic: groups of groups and of data, by their place in the file.

use miru3d_glb_writer::{Bytes, Failure, charge, room};
use std::cell::Cell;

/// Set when a place is that of data, and not of a group
const DATA: u64 = 1 << 63;
/// In front of every sample is a number that only tells equal ones apart.
const KEY: usize = 16;
/// How many objects a file may have, and how deep they may lie in each other
const OBJECTS: usize = 500_000;
const DEPTH: usize = 200;
/// How long their names with those around them may be together
const LETTERS: usize = 100_000_000;
/// How many bytes are read at most, because many parts can share a large one
const READ: usize = 4_000_000_000;

pub struct Archive<'a> {
    bytes: &'a [u8],
    /// Notes that many objects and properties share
    notes: Vec<&'a [u8]>,
    pub objects: Vec<Object<'a>>,
    letters: usize,
    left: Cell<usize>,
}

pub struct Object<'a> {
    pub name: String,
    /// With the names of those around it
    pub path: String,
    note: &'a [u8],
    pub children: Vec<usize>,
    /// Where its properties are
    properties: Option<u64>,
}

/// The kinds of numbers and texts, in the order of the format
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pod {
    Flag,
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F16,
    F32,
    F64,
    String,
    Other,
}

pub struct Property<'a> {
    pub name: String,
    note: &'a [u8],
    compound: bool,
    pod: Pod,
    /// How many numbers belong together
    pub extent: usize,
    /// Whether later samples are different
    pub moves: bool,
    samples: u32,
    /// Its place in the file. Two with the same one are the same.
    pub at: u64,
}

const BROKEN: &str = "the parts of the Alembic do not fit together";

impl<'a> Archive<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Archive<'a>, Failure> {
        if bytes.starts_with(b"\x89HDF") {
            return Err(Failure::version(
                "this Alembic is of the old kind (HDF5), not Ogawa",
            ));
        }
        let mut b = Bytes::new(bytes);
        if b.take(5)? != b"Ogawa" {
            return Err(Failure::format("the file is not an Alembic"));
        }
        // The program that writes it sets this at the very end.
        if b.u8()? != 0xff {
            return Err(Failure::truncated("the Alembic was not written to its end"));
        }
        b.u16()?;
        let mut out = Archive {
            bytes,
            notes: vec![b""],
            objects: vec![],
            letters: LETTERS,
            left: Cell::new(READ),
        };
        let root = out.group(b.u64()?)?;
        let [_, _, top, _, _, notes, ..] = root[..] else {
            return Err(Failure::broken(BROKEN));
        };
        let mut notes = Bytes::new(out.data(notes)?);
        while notes.left() > 0 {
            let length = notes.u8()?;
            out.notes.push(notes.take(length.into())?);
        }
        out.object(String::new(), String::new(), b"", top, 0)?;
        Ok(out)
    }

    fn spend(&self, bytes: usize) -> Result<(), Failure> {
        let left = self.left.get().checked_sub(bytes);
        self.left
            .set(left.ok_or_else(|| Failure::too_large("the Alembic uses its parts too often"))?);
        Ok(())
    }

    fn part(&self, at: u64) -> Result<(u64, Bytes<'a>), Failure> {
        let at = usize::try_from(at & !DATA).ok();
        let rest = at.and_then(|at| self.bytes.get(at..));
        let mut b =
            Bytes::new(rest.ok_or_else(|| Failure::truncated("a part of the Alembic is missing"))?);
        Ok((b.u64()?, b))
    }

    /// The places of what is in a group
    fn group(&self, at: u64) -> Result<Vec<u64>, Failure> {
        if at == 0 {
            return Ok(vec![]);
        }
        if at & DATA != 0 {
            return Err(Failure::broken(BROKEN));
        }
        let (count, mut b) = self.part(at)?;
        if count > (b.left() / 8) as u64 {
            return Err(Failure::truncated("a part of the Alembic is missing"));
        }
        self.spend(count as usize * 8)?;
        (0..count).map(|_| b.u64()).collect()
    }

    fn data(&self, at: u64) -> Result<&'a [u8], Failure> {
        if at == DATA {
            return Ok(&[]);
        }
        if at & DATA == 0 {
            return Err(Failure::broken(BROKEN));
        }
        let (size, mut b) = self.part(at)?;
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let data = b.take(size)?;
        self.spend(size)?;
        Ok(data)
    }

    fn note(&self, index: u8) -> Result<&'a [u8], Failure> {
        let note = self.notes.get(usize::from(index));
        note.copied().ok_or_else(|| Failure::broken(BROKEN))
    }

    fn object(
        &mut self,
        name: String,
        path: String,
        note: &'a [u8],
        at: u64,
        depth: usize,
    ) -> Result<usize, Failure> {
        if depth > DEPTH || self.objects.len() >= OBJECTS {
            return Err(Failure::too_large(
                "the Alembic has too many objects in each other",
            ));
        }
        let left = self.letters.checked_sub(name.len() + path.len());
        self.letters =
            left.ok_or_else(|| Failure::too_large("the names in the Alembic are too long"))?;
        charge(name.len() + path.len() + 200)?;
        let id = self.objects.len();
        let group = self.group(at)?;
        self.objects.push(Object {
            name,
            path: path.clone(),
            note,
            children: vec![],
            properties: group.first().copied().filter(|p| p & DATA == 0),
        });
        // Last are the names of the objects in it.
        let Some(heads) = group.last().filter(|p| *p & DATA != 0) else {
            return Ok(id);
        };
        let heads = self.data(*heads)?;
        let heads = &heads[..heads.len().saturating_sub(32)];
        let mut heads = Bytes::new(heads);
        let mut children = vec![];
        while heads.left() > 0 {
            let length = heads.u32()?;
            let name = String::from_utf8_lossy(heads.take(length as usize)?).into_owned();
            let note = match heads.u8()? {
                0xff => {
                    let length = heads.u32()?;
                    heads.take(length as usize)?
                }
                index => self.note(index)?,
            };
            let at = *group
                .get(1 + children.len())
                .ok_or_else(|| Failure::broken(BROKEN))?;
            let path = format!("{path}/{name}");
            children.push(self.object(name, path, note, at, depth + 1)?);
        }
        self.objects[id].children = children;
        Ok(id)
    }

    pub fn properties(&self, object: &Object) -> Result<Vec<Property<'a>>, Failure> {
        self.spend(object.note.len())?;
        object.properties.map_or(Ok(vec![]), |at| self.compound(at))
    }

    /// The properties in one that is made of others. One that is not has none.
    pub fn inside(&self, property: &Property) -> Result<Vec<Property<'a>>, Failure> {
        if property.compound {
            self.compound(property.at)
        } else {
            Ok(vec![])
        }
    }

    fn compound(&self, at: u64) -> Result<Vec<Property<'a>>, Failure> {
        let group = self.group(at)?;
        let Some(heads) = group.last().filter(|p| *p & DATA != 0) else {
            return Ok(vec![]);
        };
        let mut b = Bytes::new(self.data(*heads)?);
        let mut out = vec![];
        while b.left() > 0 {
            let info = b.u32()?;
            let compound = info & 3 == 0;
            let size = info >> 2 & 3;
            let number = |b: &mut Bytes| -> Result<u32, Failure> {
                Ok(match size {
                    0 => b.u8()?.into(),
                    1 => b.u16()?.into(),
                    _ => b.u32()?,
                })
            };
            let (mut samples, mut moves) = (0, false);
            if !compound {
                samples = number(&mut b)?;
                moves = samples > 1 && info & 0x800 == 0;
                if info & 0x200 != 0 {
                    // The first and the last sample that differ from the one before
                    let first = number(&mut b)?;
                    number(&mut b)?;
                    moves = first > 0;
                }
                if info & 0x100 != 0 {
                    // Which times they are of
                    number(&mut b)?;
                }
            }
            let length = number(&mut b)?;
            let name = String::from_utf8_lossy(b.take(length as usize)?).into_owned();
            let note = match (info >> 20) as u8 {
                0xff => {
                    let length = number(&mut b)?;
                    b.take(length as usize)?
                }
                index => self.note(index)?,
            };
            room(out.len(), 1000)?;
            out.push(Property {
                name,
                note,
                compound,
                pod: match info >> 4 & 15 {
                    0 => Pod::Flag,
                    1 => Pod::U8,
                    2 => Pod::I8,
                    3 => Pod::U16,
                    4 => Pod::I16,
                    5 => Pod::U32,
                    6 => Pod::I32,
                    9 => Pod::F16,
                    10 => Pod::F32,
                    11 => Pod::F64,
                    12 => Pod::String,
                    _ => Pod::Other,
                },
                extent: (info >> 12 & 0xff) as usize,
                moves,
                samples,
                at: *group
                    .get(out.len())
                    .ok_or_else(|| Failure::broken(BROKEN))?,
            });
        }
        Ok(out)
    }

    /// The bytes of the first sample
    fn first(&self, p: &Property) -> Result<&'a [u8], Failure> {
        if p.compound || p.samples == 0 {
            return Ok(&[]);
        }
        let group = self.group(p.at)?;
        let data = self.data(*group.first().ok_or_else(|| Failure::broken(BROKEN))?)?;
        Ok(data.get(KEY..).unwrap_or_default())
    }

    fn values(&self, p: &Property) -> Result<Vec<f64>, Failure> {
        let b = self.first(p)?;
        let size = match p.pod {
            Pod::Flag | Pod::U8 | Pod::I8 => 1,
            Pod::U16 | Pod::I16 | Pod::F16 => 2,
            Pod::U32 | Pod::I32 | Pod::F32 => 4,
            _ => 8,
        };
        // Places, normals, colors and places on images are there at once.
        room(b.len() / size, 32)?;
        let two = || b.as_chunks::<2>().0.iter().copied();
        let four = || b.as_chunks::<4>().0.iter().copied();
        Ok(match p.pod {
            Pod::Flag | Pod::U8 => b.iter().map(|v| f64::from(*v)).collect(),
            Pod::I8 => b.iter().map(|v| f64::from(*v as i8)).collect(),
            Pod::U16 => two().map(|v| u16::from_le_bytes(v).into()).collect(),
            Pod::I16 => two().map(|v| i16::from_le_bytes(v).into()).collect(),
            Pod::U32 => four().map(|v| u32::from_le_bytes(v).into()).collect(),
            Pod::I32 => four().map(|v| i32::from_le_bytes(v).into()).collect(),
            Pod::F16 => two().map(|v| half(u16::from_le_bytes(v))).collect(),
            Pod::F32 => four().map(|v| f32::from_le_bytes(v).into()).collect(),
            Pod::F64 => {
                let eight = b.as_chunks::<8>().0.iter();
                eight.map(|v| f64::from_le_bytes(*v)).collect()
            }
            Pod::String | Pod::Other => vec![],
        })
    }

    /// Numbers that may be missing here and there, such as the normal of a face without a size
    pub fn numbers_or_0(&self, p: &Property) -> Result<Vec<f64>, Failure> {
        let mut out = self.values(p)?;
        out.iter_mut()
            .filter(|v| !v.is_finite())
            .for_each(|v| *v = 0.0);
        Ok(out)
    }

    pub fn numbers(&self, p: &Property) -> Result<Vec<f64>, Failure> {
        let out = self.values(p)?;
        if out.iter().all(|v| v.is_finite()) {
            return Ok(out);
        }
        Err(Failure::broken(format!(
            "{} has a number without an end",
            p.name
        )))
    }

    /// Numbers of things. Those below 0 become one that nothing has.
    pub fn indices(&self, p: &Property) -> Result<Vec<u32>, Failure> {
        if !matches!(p.pod, Pod::I32 | Pod::U32) {
            return Err(Failure::broken(format!(
                "{} is not made of whole numbers",
                p.name
            )));
        }
        let four = self.first(p)?.as_chunks::<4>().0.iter();
        Ok(four.map(|v| u32::from_le_bytes(*v)).collect())
    }

    pub fn text(&self, p: &Property) -> Result<String, Failure> {
        let b = self.first(p)?;
        let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        Ok(String::from_utf8_lossy(&b[..end]).into_owned())
    }

    /// Whether the numbers are bytes, where 255 is the most
    pub fn is_bytes(p: &Property) -> bool {
        p.pod == Pod::U8
    }
}

/// What a note says about `key`: it is a list of `key=value;`.
fn said<'a>(note: &'a [u8], key: &str) -> &'a str {
    let pairs = std::str::from_utf8(note).unwrap_or("").split(';');
    let mut pairs = pairs.filter_map(|p| p.split_once('='));
    pairs.find(|p| p.0 == key).map_or("", |p| p.1)
}

impl<'a> Object<'a> {
    pub fn said(&self, key: &str) -> &'a str {
        said(self.note, key)
    }
}

impl<'a> Property<'a> {
    pub fn said(&self, key: &str) -> &'a str {
        said(self.note, key)
    }
}

/// A number of 16 bits
fn half(v: u16) -> f64 {
    let sign = if v & 0x8000 == 0 { 1.0 } else { -1.0 };
    let (power, rest) = (i32::from(v >> 10 & 31), f64::from(v & 0x3ff) / 1024.0);
    sign * match power {
        0 => rest * 2f64.powi(-14),
        31 => f64::INFINITY,
        _ => (1.0 + rest) * 2f64.powi(power - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_glb_writer::Code;

    #[test]
    fn reads_small_numbers_and_notes() {
        assert_eq!(
            [0x3c00, 0xc000, 0x3800, 1].map(half),
            [1.0, -2.0, 0.5, 2f64.powi(-24)]
        );
        assert!(half(0x7c00).is_infinite());
        assert_eq!(
            said(b"schema=AbcGeom_PolyMesh_v1;geoScope=fvr", "geoScope"),
            "fvr"
        );
        assert_eq!(said(b"a;b=1", "a"), "");
    }

    #[test]
    fn reads_flags() {
        let file = include_bytes!("../../../fixtures/tube.abc");
        let a = Archive::open(file).unwrap();
        let find = |all: Vec<Property<'static>>, name| all.into_iter().find(|p| p.name == name);
        let mut found = 0;
        for o in &a.objects {
            if let Some(p) = find(a.properties(o).unwrap(), ".xform") {
                let p = find(a.inside(&p).unwrap(), ".inherits").unwrap();
                assert_eq!(a.numbers(&p), Ok(vec![1.0]));
                found += 1;
            }
        }
        assert!(found > 0);
    }

    #[test]
    fn says_what_is_wrong() {
        let code = |b: &[u8]| Archive::open(b).err().unwrap().code;
        assert_eq!(code(b"\x89HDF\r\n\x1a\n"), Code::Version);
        assert_eq!(code(b"Something else"), Code::Format);
        assert_eq!(code(b"Ogawa\0\0\x01\x10\0\0\0\0\0\0\0"), Code::Truncated);
        // A group that holds itself
        let mut round = b"Ogawa\xff\0\x01\x10\0\0\0\0\0\0\0".to_vec();
        for v in [6, DATA, DATA, 72, DATA, DATA, DATA] {
            round.extend(u64::to_le_bytes(v));
        }
        for v in [3, 0, 72, DATA | 104] {
            round.extend(u64::to_le_bytes(v));
        }
        round.extend(u64::to_le_bytes(4 + 1 + 1 + 32));
        round.extend(b"\x01\0\0\0a\0");
        round.extend([0; 32]);
        assert_eq!(code(&round), Code::TooLarge);
    }
}
