//! STL is short enough to be read here: triangles, as text or as numbers.

use miru3d_glb_writer::{Converted, Failure, Glb, Node, Primitive, room};

pub fn convert(name: &str, bytes: &[u8]) -> Result<Converted, Failure> {
    let mut out = Converted {
        format: "STL".into(),
        ..Converted::default()
    };
    room(bytes.len(), 3)?;
    let corners = if is_text(bytes) {
        text(&String::from_utf8_lossy(bytes))?
    } else {
        binary(bytes, &mut out)?
    };
    if corners.is_empty() {
        return Err(Failure::empty("the STL has no triangles"));
    }
    // Z is up in STL. Its normals are often wrong, so they come from the triangles.
    let positions: Vec<f32> = corners.iter().flat_map(|[x, y, z]| [*x, *z, -*y]).collect();
    let mut glb = Glb::default();
    let primitive = Primitive {
        positions: &positions,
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

fn text(text: &str) -> Result<Vec<[f32; 3]>, Failure> {
    let mut out = vec![];
    let mut ended = false;
    for (i, line) in text.lines().enumerate() {
        let mut words = line.split_ascii_whitespace();
        let word = words.next().unwrap_or_default().to_ascii_lowercase();
        match word.as_str() {
            "vertex" => {
                let mut next = || words.next()?.parse::<f32>().ok();
                let corner = (|| Some([next()?, next()?, next()?]))();
                // A file that was cut off mostly ends inside a line.
                let lost = || match text.lines().nth(i + 1) {
                    Some(_) => {
                        Failure::broken(format!("line {} of the STL has no three numbers", i + 1))
                    }
                    None => Failure::truncated("the STL ends in the middle of a triangle"),
                };
                out.push(corner.ok_or_else(lost)?);
            }
            "endsolid" => ended = true,
            "solid" | "facet" => ended = false,
            _ => {}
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
    if triangles.iter().any(|t| t[48..] != [0, 0]) {
        out.skipped.push("face-colors");
    }
    let number = |b: &[u8; 4]| f32::from_le_bytes(*b);
    let corners = triangles.iter().flat_map(|t| t[12..48].as_chunks::<12>().0);
    Ok(corners
        .map(|c| {
            let n = c.as_chunks::<4>().0;
            [number(&n[0]), number(&n[1]), number(&n[2])]
        })
        .collect())
}
