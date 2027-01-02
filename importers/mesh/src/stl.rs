//! STL is short enough to be read here: triangles, as text or as numbers.

use miru3d_glb_writer::words::{find, float, word};
use miru3d_glb_writer::{Converted, Failure, Glb, Node, Primitive, STEP, room};

pub fn convert(name: &str, bytes: &[u8]) -> Result<Converted, Failure> {
    let mut out = Converted {
        format: "STL".into(),
        ..Converted::default()
    };
    room(bytes.len(), 3)?;
    let corners = if is_text(bytes) {
        text(bytes)?
    } else {
        binary(bytes, &mut out)?
    };
    if corners.is_empty() {
        return Err(Failure::empty("the STL has no triangles"));
    }
    // The normals are often wrong, so they come from the triangles.
    let mut glb = Glb::default();
    let primitive = Primitive {
        positions: corners.as_flattened(),
        material: Some(glb.plain()),
        ..Primitive::default()
    };
    let mesh = glb.mesh(name, &[primitive], &[]);
    glb.node(Node {
        name: name.into(),
        mesh: Some(mesh),
        ..Node::default()
    });
    out.glb = glb.finish();
    Ok(out)
}

fn count(bytes: &[u8]) -> Option<usize> {
    let n = bytes.get(80..84)?;
    Some(u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize)
}

/// Some programs begin the binary kind with "solid" too, so its length is looked at first.
fn is_text(bytes: &[u8]) -> bool {
    let whole = count(bytes).and_then(|n| n.checked_mul(50)?.checked_add(84));
    let start = bytes.trim_ascii_start();
    let solid = start
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case(b"solid"));
    solid && whole != Some(bytes.len()) && !bytes[..bytes.len().min(512)].contains(&0)
}

fn text(text: &[u8]) -> Result<Vec<[f32; 3]>, Failure> {
    let (mut out, mut ended, mut at) = (vec![], false, 0);
    while at < text.len() {
        for _ in 0..STEP {
            at = line(text, at, &mut out, &mut ended)?;
        }
    }
    if !ended {
        return Err(Failure::truncated("the STL has no \"endsolid\""));
    }
    if out.len() % 3 != 0 {
        return Err(Failure::broken(
            "a triangle of the STL does not have three corners",
        ));
    }
    Ok(out)
}

/// Reads the line at `at`, and tells where the next one is.
#[inline(never)]
fn line(
    text: &[u8],
    at: usize,
    out: &mut Vec<[f32; 3]>,
    ended: &mut bool,
) -> Result<usize, Failure> {
    // Up to the next word of the line
    let skip = |mut at: usize| {
        while text.get(at).is_some_and(|b| *b <= b' ' && *b != b'\n') {
            at += 1;
        }
        at
    };
    let start = skip(at);
    let mut at = word(text, start);
    let first = &text[start.min(text.len())..at.min(text.len())];
    if first.eq_ignore_ascii_case(b"vertex") {
        let mut corner = [0.0; 3];
        for to in &mut corner {
            let (v, end) = float(text, skip(at));
            at = end;
            let Some(v) = v else {
                // A file that was cut off mostly ends inside a line.
                let Some(end) = find(text, at, b'\n').filter(|i| i + 1 < text.len()) else {
                    return Err(Failure::truncated(
                        "the STL ends in the middle of a triangle",
                    ));
                };
                let line = text[..end].iter().filter(|b| **b == b'\n').count() + 1;
                let why = format!("line {line} of the STL has no three numbers");
                return Err(Failure::broken(why));
            };
            *to = v;
        }
        out.push(up(corner));
    } else if first.eq_ignore_ascii_case(b"endsolid") {
        *ended = true;
    } else if first.eq_ignore_ascii_case(b"solid") || first.eq_ignore_ascii_case(b"facet") {
        *ended = false;
    }
    Ok(find(text, at, b'\n').map_or(text.len(), |i| i + 1))
}

fn binary(bytes: &[u8], out: &mut Converted) -> Result<Vec<[f32; 3]>, Failure> {
    let count =
        count(bytes).ok_or_else(|| Failure::truncated("the STL is shorter than its header"))?;
    let triangles = bytes[84..].as_chunks::<50>().0;
    let Some(triangles) = triangles.get(..count) else {
        let there = triangles.len();
        return Err(Failure::truncated(format!(
            "the STL has {there} of {count} triangles"
        )));
    };
    // The two bytes at the end were not meant for it, but some programs keep a color there.
    if triangles.chunks(STEP).any(colored) {
        out.skipped.push("face-colors");
    }
    let mut corners = Vec::with_capacity(count * 3);
    for some in triangles.chunks(STEP) {
        add(some, &mut corners);
    }
    Ok(corners)
}

#[inline(never)]
fn colored(triangles: &[[u8; 50]]) -> bool {
    triangles.iter().fold(0, |all, t| all | t[48] | t[49]) != 0
}

#[inline(never)]
fn add(triangles: &[[u8; 50]], out: &mut Vec<[f32; 3]>) {
    let corners = triangles.iter().flat_map(|t| {
        // The first is the normal.
        let [_, a, b, c] = [0, 12, 24, 36].map(|at| {
            let number = |at: usize| f32::from_le_bytes([t[at], t[at + 1], t[at + 2], t[at + 3]]);
            up([number(at), number(at + 4), number(at + 8)])
        });
        [a, b, c]
    });
    out.extend(corners);
}

/// Z is up in STL.
fn up([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, z, -y]
}
