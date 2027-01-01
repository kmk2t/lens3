//! Turns OFF, the text format of Geomview, into GLB.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.off");
//! // `path` is an OFF file.
//! let done = miru3d_import_off::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

use miru3d_glb_writer::poly::triangulate;
use miru3d_glb_writer::{
    Corner, Corners, Glb, Material, Node, Primitive, Shape, importer, room, to_linear,
};

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// What the first word says about every vertex
#[derive(Default)]
struct Kind {
    colors: bool,
    normals: bool,
    uvs: bool,
}

struct Vertices {
    places: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

struct Face {
    corners: Vec<u32>,
    color: Option<[f32; 4]>,
}

/// Of a face without a color, when others have one: as gray as a model without any
const GRAY: [f32; 4] = [0.8, 0.8, 0.8, 1.0];

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text
        .split(['\n', '\r'])
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty());
    let (kind, counts) = head(&mut lines)?;
    let mut skipped = vec![];
    let mut next = |what: &str| -> Result<Vec<f32>, Failure> {
        let line = lines
            .next()
            .ok_or_else(|| Failure::truncated(format!("the OFF has too few {what}")))?;
        line.split_ascii_whitespace()
            .map(|w| w.parse().ok())
            .collect::<Option<_>>()
            .ok_or_else(|| {
                Failure::broken(format!(
                    "one of the {what} of the OFF is not made of numbers"
                ))
            })
    };
    let mut vertices = Vertices {
        places: vec![],
        normals: vec![],
        colors: vec![],
    };
    // Normals and colors take no more than their text does.
    room(counts[0].min(bytes.len() / 6), 30)?;
    for _ in 0..counts[0] {
        vertex(&next("vertices")?, &kind, &mut vertices)?;
    }
    let mut faces = vec![];
    let mut all = 0usize;
    for _ in 0..counts[1] {
        let line = next("faces")?;
        all += 1 + line.len();
        room(all, 40)?;
        let size = line[0];
        let corners = line.get(1..).unwrap_or(&[]);
        if size < 0.0 || size.fract() != 0.0 || size as usize > corners.len() {
            return Err(Failure::broken(
                "a face of the OFF has less corners than it says",
            ));
        }
        let (corners, color) = corners.split_at(size as usize);
        let there = |i: &f32| *i >= 0.0 && i.fract() == 0.0 && (*i as usize) < counts[0];
        if !corners.iter().all(there) {
            return Err(Failure::broken(
                "a face of the OFF has a vertex that does not exist",
            ));
        }
        if corners.len() < 3 {
            skipped.push(if corners.len() == 2 { "lines" } else { "parts" });
            continue;
        }
        let color = match *color {
            [r, g, b] => Some([r, g, b, f32::NAN]),
            [r, g, b, a, ..] => Some([r, g, b, a]),
            // A number in a list of colors that is in another file
            [_, ..] => {
                skipped.push("face-colors");
                None
            }
            [] => None,
        };
        faces.push(Face {
            corners: corners.iter().map(|i| *i as u32).collect(),
            color,
        });
    }
    if !vertices.places.iter().flatten().all(|v| v.is_finite()) {
        return Err(Failure::broken("a vertex of the OFF is nowhere"));
    }
    scale(&mut vertices.colors.iter_mut().collect::<Vec<_>>());
    scale(
        &mut faces
            .iter_mut()
            .filter_map(|f| f.color.as_mut())
            .collect::<Vec<_>>(),
    );

    let mut glb = Glb::default();
    let mesh = if faces.is_empty() {
        points(&mut glb, main, &vertices)?
    } else {
        surface(&mut glb, main, &vertices, &faces)?
    };
    glb.node(Node {
        name: main.into(),
        mesh: Some(mesh),
        ..Node::default()
    });
    skipped.sort_unstable();
    skipped.dedup();
    Ok(Converted {
        glb: glb.finish(),
        format: "OFF".into(),
        skipped,
        ..Converted::default()
    })
}

/// The first word, which some files leave out, and how many vertices and faces follow
fn head<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Result<(Kind, [usize; 2]), Failure> {
    let empty = || Failure::truncated("the OFF ends before its counts");
    let mut line = lines
        .next()
        .ok_or_else(empty)?
        .trim_start_matches('\u{feff}');
    let mut kind = Kind::default();
    // A well known collection of models has the counts right behind the word, without a space.
    let word = line.trim_end_matches(|c: char| !c.is_ascii_alphabetic());
    if let Some(at) = word.find("OFF") {
        if word[at + 3..].contains("BINARY") {
            return Err(Failure::format("this OFF is not text"));
        }
        let before = &word[..at];
        // With 4 numbers for a place, or as many as the file says
        if before.contains(['4', 'n']) {
            return Err(Failure::format("this OFF has more than 3 dimensions"));
        }
        kind.colors = before.contains('C');
        kind.normals = before.contains('N');
        kind.uvs = before.contains("ST");
        line = line[at + 3..].trim();
        if line.is_empty() {
            line = lines.next().ok_or_else(empty)?;
        }
    }
    let wrong = || Failure::broken("the OFF does not begin with its counts");
    let counts: Option<Vec<usize>> = line
        .split_ascii_whitespace()
        .take(2)
        .map(|w| w.parse().ok())
        .collect();
    let counts = counts.ok_or_else(wrong)?.try_into().map_err(|_| wrong())?;
    Ok((kind, counts))
}

fn vertex(line: &[f32], kind: &Kind, out: &mut Vertices) -> Result<(), Failure> {
    let short = || Failure::broken("a vertex of the OFF has too few numbers");
    let (place, mut rest) = line.split_first_chunk::<3>().ok_or_else(short)?;
    out.places.push(*place);
    if kind.normals {
        let (normal, other) = rest.split_first_chunk::<3>().ok_or_else(short)?;
        out.normals.push(*normal);
        rest = other;
    }
    if kind.uvs {
        // There is no way to say which image they are for.
        rest = &rest[..rest.len().saturating_sub(2)];
    }
    // Some programs write colors and do not say so.
    match *rest {
        [r, g, b] => out.colors.push([r, g, b, f32::NAN]),
        [r, g, b, a, ..] => out.colors.push([r, g, b, a]),
        _ if kind.colors => return Err(short()),
        _ => {}
    }
    if ![0, out.places.len()].contains(&out.colors.len()) {
        return Err(Failure::broken(
            "only some vertices of the OFF have a color",
        ));
    }
    Ok(())
}

/// Colors go up to 1 or to 255, and only their size tells which. They become linear, and those that
/// do not say how clear they are become opaque.
fn scale(colors: &mut [&mut [f32; 4]]) {
    let bytes = colors.iter().any(|c| c.iter().any(|v| *v > 1.0));
    let whole = if bytes { 255.0 } else { 1.0 };
    for c in colors {
        let [r, g, b, a] = c.map(|v| (v / whole).clamp(0.0, 1.0));
        let a = if a.is_nan() { 1.0 } else { a };
        // Something else than a number is black.
        **c = [r, g, b, a].map(|v| if v.is_nan() { 0.0 } else { v });
        for v in &mut c[..3] {
            *v = to_linear(*v);
        }
    }
}

fn points(glb: &mut Glb, name: &str, v: &Vertices) -> Result<usize, Failure> {
    if v.places.is_empty() {
        return Err(Failure::empty("the OFF has nothing to show"));
    }
    let material = paint(glb, !v.colors.is_empty(), false);
    let points = Primitive {
        shape: Shape::Points,
        positions: v.places.as_flattened(),
        normals: v.normals.as_flattened(),
        colors: v.colors.as_flattened(),
        material: Some(material),
        ..Primitive::default()
    };
    Ok(glb.mesh(name, &[points], &[]))
}

fn surface(glb: &mut Glb, name: &str, v: &Vertices, faces: &[Face]) -> Result<usize, Failure> {
    let colored = !v.colors.is_empty() || faces.iter().any(|f| f.color.is_some());
    // Opaque and clear
    let mut parts = [Corners::default(), Corners::default()];
    let mut triangles = vec![];
    for f in faces {
        triangles.clear();
        triangulate(&v.places, &f.corners, &mut triangles);
        let color = |i: usize| match (f.color, v.colors.get(i)) {
            (Some(c), _) | (None, Some(&c)) => c,
            _ if colored => GRAY,
            _ => [1.0; 4],
        };
        let clear = f.corners.iter().any(|i| color(*i as usize)[3] < 1.0);
        for i in &triangles {
            let i = *i as usize;
            parts[usize::from(clear)].add(&Corner {
                position: v.places[i],
                normal: v.normals.get(i).copied().unwrap_or_default(),
                color: color(i),
                ..Corner::default()
            });
        }
    }
    let mut primitives = vec![];
    for (part, clear) in parts.iter().zip([false, true]) {
        if !part.is_empty() {
            primitives.push(part.primitive(paint(glb, colored, clear)));
        }
    }
    if primitives.is_empty() {
        return Err(Failure::empty("the faces of the OFF have no area"));
    }
    Ok(glb.mesh(name, &primitives, &[]))
}

fn paint(glb: &mut Glb, colored: bool, clear: bool) -> usize {
    if !colored {
        return glb.plain();
    }
    glb.material(&Material {
        color: [1.0; 4],
        blend: clear,
        ..Material::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(text: &str) -> Result<Converted, Failure> {
        convert("a.off", &Files::from([("a.off".into(), text.into())]))
    }

    const FACE: &str = "3 1 0\n0 0 0\n1 0 0\n0 1 0\n3 0 1 2";

    #[test]
    fn reads_the_ways_to_begin() {
        let plain = open(&format!("OFF\n{FACE}")).unwrap();
        for text in [
            format!("OFF {FACE}"),
            format!("OFF{FACE}"),
            FACE.to_owned(),
            format!(
                "# made by hand\r\nOFF # yes\r\n\r\n{}",
                FACE.replace('\n', "\r\n")
            ),
        ] {
            assert!(open(&text).unwrap().glb == plain.glb, "{text}");
        }
        let has = |text: &str, what: &str| {
            let glb = open(text).unwrap().glb;
            String::from_utf8_lossy(&glb).contains(what)
        };
        assert!(!has(FACE, "COLOR_0") && !has(FACE, "NORMAL"));
        let normals = "NOFF\n3 1 0\n0 0 0 0 0 1\n1 0 0 0 0 1\n0 1 0 0 0 1\n3 0 1 2";
        assert!(has(normals, "NORMAL") && !has(normals, "COLOR_0"));
        let colors = "3 1 0\n0 0 0 255 0 0\n1 0 0 0 255 0\n0 1 0 0 0 255\n3 0 1 2";
        assert!(has(&format!("COFF\n{colors}"), "COLOR_0"));
        assert!(has(&format!("OFF\n{colors}"), "COLOR_0"));
        assert!(has(&format!("{FACE} 0.5 0.5 1 0.5"), "BLEND"));
        assert!(!has(&format!("{FACE} 0.5 0.5 1"), "BLEND"));
    }

    #[test]
    fn scales_colors() {
        let half = to_linear(0.2);
        for (given, whole) in [
            ([51.0, 0.0, 255.0, f32::NAN], 1.0),
            ([0.2, 0.0, 1.0, 0.4], 0.4),
        ] {
            let mut c = given;
            scale(&mut [&mut c]);
            assert_eq!(c, [half, 0.0, 1.0, whole]);
        }
    }

    #[test]
    fn says_what_is_wrong() {
        let code = |t: &str| open(t).err().unwrap().code;
        assert_eq!(code("OFF"), Code::Truncated);
        assert_eq!(code("OFF BINARY\n1"), Code::Format);
        assert_eq!(code("4OFF\n1 1 1"), Code::Format);
        assert_eq!(code("hello"), Code::Broken);
        assert_eq!(code("OFF\n4 1 0\n0 0 0\n1 0 0\n0 1 0"), Code::Truncated);
        assert_eq!(code(&FACE.replace("0 1 2", "0 1 3")), Code::Broken);
        assert_eq!(code(&FACE.replace("0 1 2", "0 1")), Code::Broken);
        assert_eq!(code(&FACE.replace("0 1 0", "0 1 x")), Code::Broken);
        assert_eq!(code("OFF\n0 0 0"), Code::Empty);
        assert_eq!(code("OFF\n99999999999 1 0\n0 0 0"), Code::Truncated);
    }
}
