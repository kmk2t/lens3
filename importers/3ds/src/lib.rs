//! Turns 3DS, the old format of 3D Studio, into GLB.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.3ds");
//! // `path` is a 3DS file.
//! let done = miru3d_import_3ds::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod read;

use miru3d_glb_writer::{
    Corner, Corners, Glb, Material, Node, Texture, beside, check, importer, smooth,
};
use read::Paint;
use std::collections::BTreeMap;

importer!(deps, convert);

/// Images are not among them. The viewer looks for those by itself.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let file = read::read(bytes)?;
    let mut glb = Glb::default();
    let paints: Vec<usize> = (file.paints.iter())
        .map(|p| material(&mut glb, main, p))
        .collect();
    // Later materials with the same name do not count, as in other programs.
    let mut known = BTreeMap::new();
    for (paint, i) in file.paints.iter().zip(&paints) {
        known.entry(&paint.name[..]).or_insert((*i, paint));
    }

    let mut children = vec![];
    for shape in &file.shapes {
        check()?;
        let there = |t: &[u32; 3]| t.iter().all(|i| (*i as usize) < shape.positions.len());
        if !shape.triangles.iter().all(there) {
            let name = &shape.name;
            return Err(Failure::broken(format!(
                "a face of {name:?} has a vertex that does not exist"
            )));
        }
        let groups = |face: usize| shape.groups.get(face).copied().unwrap_or(0);
        let normals = smooth(&shape.positions, &shape.triangles, |a, b, _| {
            groups(a) & groups(b) != 0
        });
        let mut parts: BTreeMap<Option<usize>, Corners> = BTreeMap::new();
        for (face, t) in shape.triangles.iter().enumerate() {
            let name = shape.paints.get(face).copied().flatten();
            let paint = name.and_then(|i| known.get(&shape.names[i][..]));
            let part = parts.entry(paint.map(|p| p.0)).or_default();
            for (i, normal) in t.iter().zip(normals[face]) {
                let i = *i as usize;
                let uv = shape.uvs.get(i).copied().unwrap_or_default();
                part.add(&Corner {
                    position: shape.positions[i],
                    normal,
                    uv: [uv[0], 1.0 - uv[1]],
                    color: [1.0; 4],
                });
            }
        }
        if parts.is_empty() {
            continue;
        }
        let parts: Vec<_> = (parts.iter())
            .map(|(material, part)| part.primitive(material.unwrap_or_else(|| glb.plain())))
            .collect();
        let mesh = glb.mesh(&shape.name, &parts, &[]);
        children.push(glb.node(Node {
            name: shape.name.clone(),
            mesh: Some(mesh),
            ..Node::default()
        }));
    }
    if children.is_empty() {
        return Err(Failure::empty("the 3DS has no faces to show"));
    }
    let half = std::f32::consts::FRAC_1_SQRT_2;
    glb.node(Node {
        name: "3DS".into(),
        // Z is up in the file.
        rotation: [-half, 0.0, 0.0, half],
        children,
        ..Node::default()
    });
    let mut skipped = file.skipped;
    skipped.sort_unstable();
    skipped.dedup();
    Ok(Converted {
        glb: glb.finish(),
        format: "3DS".into(),
        unit: false,
        skipped,
    })
}

fn material(glb: &mut Glb, main: &str, p: &Paint) -> usize {
    let mut map = |m: &Option<read::Map>| {
        let m = m.as_ref().filter(|m| !m.file.is_empty())?;
        let image = glb.image_file(&beside(main, &m.file));
        // The UVs are scaled, turned around the middle of the image, and then moved.
        let (sin, cos) = f64::from(m.angle).to_radians().sin_cos();
        let [u, v] = m.scale.map(f64::from);
        let [x, y] = m.offset.map(f64::from);
        let placed = [
            [u * cos, v * sin, 0.5 - (cos + sin) / 2.0 + x],
            [-u * sin, v * cos, 0.5 - (cos - sin) / 2.0 + y],
        ];
        let still = m.angle == 0.0 && m.scale == [1.0; 2] && m.offset == [0.0; 2];
        let texture = Texture {
            clamp: [m.once; 2],
            ..Texture::new(image)
        };
        Some(if still {
            texture
        } else {
            texture.placed(placed)
        })
    };
    let colors = map(&p.map);
    let emissive_map = map(&p.glow_map);
    let [r, g, b] = if colors.is_some() { [1.0; 3] } else { p.color };
    let emissive = if emissive_map.is_some() {
        [1.0; 3]
    } else {
        p.color.map(|c| c * p.glow)
    };
    glb.material(&Material {
        name: p.name.clone(),
        color: [r, g, b, 1.0 - p.clear],
        // From how narrow a highlight is, as in other programs that read the old kind of material
        roughness: (1.0 - p.shine).clamp(0.2, 1.0),
        emissive,
        map: colors,
        emissive_map,
        ..Material::default()
    })
}
