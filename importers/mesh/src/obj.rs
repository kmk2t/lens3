use miru3d_glb_writer::poly::triangulate;
use miru3d_glb_writer::{
    Converted, Failure, Files, Glb, Material, Node, Primitive, Texture, beside, charge, to_linear,
};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

/// The MTL files
pub fn deps(bytes: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| line.trim_ascii_start().strip_prefix(b"mtllib "))
        .map(|rest| String::from_utf8_lossy(rest).trim().to_owned())
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn convert(name: &str, bytes: &[u8], files: &Files) -> Result<Converted, Failure> {
    #[cfg(not(target_arch = "wasm32"))]
    let needed = std::cell::Cell::new(needs(bytes));
    #[cfg(not(target_arch = "wasm32"))]
    miru3d_glb_writer::room(needed.get(), 1)?;
    let text = tidy(bytes)?;
    let options = tobj::LoadOptions {
        single_index: true,
        ignore_points: true,
        ignore_lines: true,
        ..Default::default()
    };
    // tobj numbers the materials over all the MTL files, in the order they are named.
    let found: RefCell<Vec<Mtl>> = RefCell::default();
    let (models, _) = tobj::load_obj_buf(&mut text.as_bytes(), &options, |path: &Path| {
        let name = path.to_string_lossy();
        let bytes = files.get(name.as_ref()).map_or(&[][..], |b| b);
        // Every line that names an MTL reads it again.
        #[cfg(not(target_arch = "wasm32"))]
        {
            needed.set(needed.get().saturating_add(needs(bytes)));
            if miru3d_glb_writer::room(needed.get(), 1).is_err() {
                miru3d_glb_writer::over("the materials of the OBJ need too much memory");
                return Err(tobj::LoadError::GenericFailure);
            }
        }
        let read = mtl(&name, &String::from_utf8_lossy(bytes));
        let materials: Vec<tobj::Material> = read
            .iter()
            .map(|m| tobj::Material {
                name: m.name.clone(),
                ..Default::default()
            })
            .collect();
        let numbers = read.iter().enumerate().map(|(i, m)| (m.name.clone(), i));
        let numbers = numbers.collect();
        found.borrow_mut().extend(read);
        Ok((materials, numbers))
    })
    .map_err(|e| Failure::broken(e.to_string()))?;

    let mut out = Converted {
        format: "OBJ".into(),
        ..Converted::default()
    };
    let starts = |word: &str| text.lines().any(|l| l.trim_start().starts_with(word));
    if starts("l ") || starts("p ") {
        out.skipped.push("lines");
    }
    if starts("curv") || starts("surf ") {
        out.skipped.push("curves");
    }
    let mut glb = Glb::default();
    let mut images = HashMap::new();
    let materials: Vec<usize> = found
        .into_inner()
        .iter()
        .map(|m| material(&mut glb, m, &mut images, &mut out))
        .collect();

    let mut white = None;
    let mut meshes = 0;
    // An object with several materials comes as several models with the same name.
    for object in models.chunk_by(|a, b| a.name == b.name) {
        let parts: Vec<Part> = object.iter().filter_map(|m| part(&m.mesh)).collect();
        let primitives: Vec<Primitive> = parts
            .iter()
            .map(|p| Primitive {
                positions: p.positions,
                normals: p.normals,
                uvs: &p.uvs,
                colors: &p.colors,
                indices: &p.indices,
                material: Some(match p.material.and_then(|i| materials.get(i)) {
                    Some(i) => *i,
                    None if p.colors.is_empty() => glb.plain(),
                    // The colors of the vertices are the whole color, not a tint on gray.
                    None => *white.get_or_insert_with(|| {
                        glb.material(&Material {
                            color: [1.0; 4],
                            ..Material::default()
                        })
                    }),
                }),
                ..Primitive::default()
            })
            .collect();
        if primitives.is_empty() {
            continue;
        }
        let label = match object[0].name.as_str() {
            "unnamed_object" => name,
            own => own,
        };
        let mesh = glb.mesh(label, &primitives, &[]);
        glb.node(Node {
            name: label.into(),
            mesh: Some(mesh),
            ..Node::default()
        });
        meshes += 1;
    }
    if meshes == 0 {
        return Err(Failure::empty("the OBJ has no faces"));
    }
    out.glb = glb.finish();
    Ok(out)
}

/// About how many bytes the lines of an OBJ or an MTL take in memory
#[cfg(not(target_arch = "wasm32"))]
fn needs(bytes: &[u8]) -> usize {
    let line = |line: &[u8]| match line.trim_ascii_start() {
        [] | [b'#', ..] => 0,
        [b'v', ..] => 40,
        [b'o' | b'g' | b'u' | b'm', ..] => 1000,
        [b'n', ..] => 1500,
        // The corners of a face, also when they go on in this line
        rest => 100 * rest.iter().filter(|b| matches!(b, b' ' | b'\t')).count(),
    };
    let lines = bytes.split(|b| *b == b'\n').map(line);
    lines.fold(bytes.len().saturating_mul(3), usize::saturating_add)
}

struct Part<'a> {
    positions: &'a [f32],
    normals: &'a [f32],
    uvs: [Vec<f32>; 1],
    colors: Vec<f32>,
    indices: Vec<u32>,
    material: Option<usize>,
}

/// Nothing without faces
fn part(m: &tobj::Mesh) -> Option<Part<'_>> {
    let mut indices = vec![];
    if m.face_arities.is_empty() {
        indices.clone_from(&m.indices);
    } else {
        let positions = m.positions.as_chunks::<3>().0;
        let mut left = &m.indices[..];
        for count in &m.face_arities {
            let (face, rest) = left.split_at_checked(*count as usize)?;
            triangulate(positions, face, &mut indices);
            left = rest;
        }
    }
    if indices.is_empty() {
        return None;
    }
    // The V axis of OBJ points up.
    let uvs = m.texcoords.as_chunks::<2>().0.iter();
    let colors = m.vertex_color.as_chunks::<3>().0.iter();
    Some(Part {
        positions: &m.positions,
        normals: &m.normals,
        uvs: [uvs.flat_map(|[u, v]| [*u, 1.0 - v]).collect()],
        colors: colors
            .flat_map(|c| [to_linear(c[0]), to_linear(c[1]), to_linear(c[2]), 1.0])
            .collect(),
        indices,
        material: m.material_id,
    })
}

/// What tobj does not take, in a form that it does: other text than UTF-8, lines that go on in the
/// next one, colors on only some of the vertices or with an alpha, one number for a place on an
/// image, and a material without a name. Faces with and without UVs or normals become parts of
/// their own, because tobj leaves the holes out.
fn tidy(bytes: &[u8]) -> Result<String, Failure> {
    let text = String::from_utf8_lossy(bytes);
    let colored = text.lines().any(|l| {
        let mut words = l.split_ascii_whitespace();
        words.next() == Some("v") && words.nth(5).is_some()
    });
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut object = "o unnamed_object".to_owned();
    let mut layout = None;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let mut line = Cow::from(line.trim());
        if line.starts_with('#') {
            continue;
        }
        while line.ends_with('\\') {
            let Some(next) = lines.next() else { break };
            let long = line.to_mut();
            long.pop();
            long.push(' ');
            long.push_str(next.trim());
        }
        let mut words = line.split_ascii_whitespace();
        let word = words.next().unwrap_or_default();
        if word == "usemtl" {
            // tobj makes a model of it, with the name of the object.
            charge(object.len())?;
        }
        let (keep, fill) = match word {
            "v" if colored => (6, "1"),
            "v" => (3, ""),
            "vt" => (2, "0"),
            "usemtl" if line == "usemtl" => (1, "unnamed"),
            "o" | "g" => {
                object = line.to_string();
                layout = None;
                (0, "")
            }
            "f" => {
                let mut corner = line
                    .split_ascii_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .split('/');
                let mut has = |n| corner.nth(n).is_some_and(|i| !i.is_empty());
                let now = Some((has(1), has(0)));
                if layout.is_some() && layout != now {
                    charge(4 * object.len() + 1000)?;
                    out += &object;
                    out.push('\n');
                }
                layout = now;
                // Such a number overflows in tobj, which has only 32 bits in WASM.
                if line.split([' ', '\t', '/']).any(|i| i.len() > 9) {
                    return Err(Failure::broken(
                        "a face of the OBJ has a vertex that does not exist",
                    ));
                }
                (0, "")
            }
            _ => (0, ""),
        };
        if keep == 0 {
            out += &line;
        } else {
            out += word;
            let given = words.by_ref().take(keep);
            let mut count = 0;
            for w in given {
                out.push(' ');
                out += w;
                count += 1;
            }
            // Too few numbers for a position are an error, which tobj finds.
            let short = word == "v" && count < 3;
            for _ in count..if short || fill.is_empty() {
                count
            } else {
                keep
            } {
                out.push(' ');
                out += fill;
            }
        }
        out.push('\n');
    }
    Ok(out)
}

/// A material of an MTL. The part of tobj for it panics when a color has less than three numbers,
/// and does not know the options before the names of images.
#[derive(Default)]
struct Mtl {
    name: String,
    diffuse: Option<[f32; 3]>,
    emissive: [f32; 3],
    alpha: Option<f32>,
    shininess: Option<f32>,
    roughness: Option<f32>,
    metalness: f32,
    map: Option<Image>,
    emissive_map: Option<Image>,
    normal_map: Option<Image>,
    alpha_map: Option<Image>,
    skipped: Vec<&'static str>,
}

struct Image {
    name: String,
    offset: [f32; 2],
    scale: [f32; 2],
    clamp: bool,
}

fn mtl(name: &str, text: &str) -> Vec<Mtl> {
    let mut out: Vec<Mtl> = vec![];
    for line in text.lines() {
        let line = line.trim();
        let (word, rest) = line.split_once([' ', '\t']).unwrap_or((line, ""));
        let rest = rest.trim();
        if word == "newmtl" {
            out.push(Mtl {
                name: rest.into(),
                ..Mtl::default()
            });
        }
        let Some(m) = out.last_mut() else { continue };
        let one = || rest.split_ascii_whitespace().next()?.parse::<f32>().ok();
        let three = || {
            let mut words = rest.split_ascii_whitespace();
            let mut next = || words.next()?.parse::<f32>().ok();
            let r = next()?;
            // One number is for all three.
            let g = next().unwrap_or(r);
            Some([r, g, next().unwrap_or(g)])
        };
        match word.to_ascii_lowercase().as_str() {
            "kd" => m.diffuse = three(),
            "ke" => m.emissive = three().unwrap_or_default(),
            "d" => m.alpha = one(),
            "tr" => m.alpha = one().map(|t| 1.0 - t),
            "ns" => m.shininess = one(),
            "pr" => m.roughness = one(),
            "pm" => m.metalness = one().unwrap_or(0.0),
            "map_kd" => m.map = image(name, rest),
            "map_ke" => m.emissive_map = image(name, rest),
            "norm" => m.normal_map = image(name, rest),
            "map_d" => m.alpha_map = image(name, rest),
            "map_bump" | "bump" => m.skipped.push("bump-maps"),
            "map_pr" | "map_pm" | "map_ns" => m.skipped.push("roughness-maps"),
            _ => {}
        }
    }
    out
}

/// `-s 2 2 1 -clamp on wood dark.png`
fn image(from: &str, mut rest: &str) -> Option<Image> {
    let mut out = Image {
        name: String::new(),
        offset: [0.0; 2],
        scale: [1.0; 2],
        clamp: false,
    };
    let word = |text: &mut &str| -> String {
        let (word, after) = text.split_once([' ', '\t']).unwrap_or((*text, ""));
        let word = word.to_owned();
        *text = after.trim_start();
        word
    };
    while rest.starts_with('-') {
        let option = word(&mut rest);
        match option.as_str() {
            "-s" | "-o" | "-t" => {
                let to = match option.as_str() {
                    "-s" => &mut out.scale,
                    "-o" => &mut out.offset,
                    _ => &mut [0.0; 2],
                };
                // The third number is for textures with a depth.
                for to in to.iter_mut().chain([&mut 0.0]) {
                    let mut after = rest;
                    let Ok(v) = word(&mut after).parse() else {
                        break;
                    };
                    rest = after;
                    *to = v;
                }
            }
            "-mm" => {
                word(&mut rest);
                word(&mut rest);
            }
            "-clamp" => out.clamp = word(&mut rest) == "on",
            _ => {
                word(&mut rest);
            }
        }
    }
    out.name = beside(from, rest);
    (!rest.is_empty()).then_some(out)
}

fn material(
    glb: &mut Glb,
    m: &Mtl,
    images: &mut HashMap<String, usize>,
    out: &mut Converted,
) -> usize {
    let mut texture = |i: &Option<Image>| {
        let i = i.as_ref()?;
        let image = *images
            .entry(i.name.clone())
            .or_insert_with(|| glb.image_file(&i.name));
        let [across, up] = i.scale;
        Some(Texture {
            offset: [i.offset[0], 1.0 - up - i.offset[1]],
            scale: [across, up],
            clamp: [i.clamp; 2],
            ..Texture::new(image)
        })
    };
    let map = texture(&m.map);
    let normal_map = texture(&m.normal_map);
    let emissive_map = texture(&m.emissive_map);
    let name = |i: &Option<Image>| i.as_ref().map(|i| i.name.clone());
    let cutout = m.alpha_map.is_some() && name(&m.alpha_map) == name(&m.map);
    out.skipped.extend(&m.skipped);
    if m.alpha_map.is_some() && !cutout {
        out.skipped.push("opacity-maps");
    }
    let [r, g, b] = if map.is_some() {
        [1.0; 3]
    } else {
        m.diffuse.unwrap_or([0.8; 3])
    };
    // Blender writes roughness as Ns = (1 - roughness)^2 * 1000.
    let shiny = |ns: f32| 1.0 - (ns.clamp(0.0, 1000.0) / 1000.0).sqrt();
    glb.material(&Material {
        name: m.name.clone(),
        color: [r, g, b, m.alpha.unwrap_or(1.0).clamp(0.0, 1.0)],
        metalness: m.metalness.clamp(0.0, 1.0),
        roughness: (m.roughness.or(m.shininess.map(shiny)))
            .unwrap_or(0.8)
            .clamp(0.0, 1.0),
        emissive: if emissive_map.is_some() {
            [1.0; 3]
        } else {
            m.emissive.map(|c| c.clamp(0.0, 1.0))
        },
        map,
        normal_map,
        emissive_map,
        cutout: cutout.then_some(0.5),
        ..Material::default()
    })
}
