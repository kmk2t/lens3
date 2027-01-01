//! Turns BVH, which is bones and how they move, into GLB. The bones are lines.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.bvh");
//! // `path` is a BVH file.
//! let done = miru3d_import_bvh::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod parse;

use miru3d_glb_writer::{
    Channel, Curve, Glb, Material, Node, Path, Primitive, Shape, importer, room,
};
use parse::{Axis, Joint, Motion};

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let (joints, motion) = parse::read(&String::from_utf8_lossy(bytes))?;

    let ends: usize = joints.iter().map(|j| j.ends.len()).sum();
    room(joints.len(), 500)?;
    room(ends, 200)?;
    // Every bone is a line from its joint to the next one, and both ends follow their own joint.
    let mut places: Vec<[f32; 3]> = vec![];
    let (mut positions, mut held) = (vec![], vec![]);
    let mut line = |a: ([f32; 3], usize), b: ([f32; 3], usize)| {
        for (at, joint) in [a, b] {
            positions.extend(at);
            held.extend([joint as u16, 0, 0, 0]);
        }
    };
    for (i, j) in joints.iter().enumerate() {
        let above = j.parent.map_or([0.0; 3], |p| places[p]);
        let at = add(above, j.offset);
        if let Some(parent) = j.parent {
            line((above, parent), (at, i));
        }
        for end in &j.ends {
            line((at, i), (add(at, *end), i));
        }
        places.push(at);
    }
    if positions.is_empty() {
        return Err(Failure::empty("the BVH has no bones"));
    }

    let mut glb = Glb::default();
    let mut nodes: Vec<Node> = (joints.iter())
        .map(|j| Node {
            name: j.name.clone(),
            translation: j.offset,
            ..Node::default()
        })
        .collect();
    for (i, j) in joints.iter().enumerate() {
        if let Some(parent) = j.parent {
            nodes[parent].children.push(i);
        }
    }
    // Without the animation it stands as in the first frame, which may be far from the offsets.
    let channels = channels(&joints, &motion);
    for c in &channels {
        match c.path {
            Path::Rotation => nodes[c.node].rotation.copy_from_slice(&c.values[..4]),
            _ => nodes[c.node].translation.copy_from_slice(&c.values[..3]),
        }
    }
    let material = glb.material(&Material {
        name: "Bones".into(),
        color: [0.9, 0.3, 0.05, 1.0],
        ..Material::default()
    });
    let weights = [1.0, 0.0, 0.0, 0.0].repeat(positions.len() / 3);
    let bones = Primitive {
        shape: Shape::Lines,
        positions: &positions,
        joints: &held,
        weights: &weights,
        material: Some(material),
        ..Primitive::default()
    };
    let mesh = glb.mesh("Bones", &[bones], &[]);
    let inverse: Vec<[f32; 16]> = places.iter().map(|p| away(*p)).collect();
    let all: Vec<usize> = (0..joints.len()).collect();
    let skin = glb.skin(&all, &inverse);
    nodes.push(Node {
        name: "Bones".into(),
        mesh: Some(mesh),
        skin: Some(skin),
        ..Node::default()
    });
    for node in nodes {
        glb.node(node);
    }
    if !channels.is_empty() {
        glb.animation("Motion", &channels);
    }
    Ok(Converted {
        glb: glb.finish(),
        format: "BVH".into(),
        unit: false,
        skipped: vec![],
    })
}

fn channels(joints: &[Joint], motion: &Motion) -> Vec<Channel> {
    let width: usize = joints.iter().map(|j| j.channels.len()).sum();
    if width == 0 || motion.values.len() < width {
        return vec![];
    }
    let frames = motion.values.chunks_exact(width);
    let times: Vec<f32> = (0..frames.len())
        .map(|i| (i as f64 * motion.step) as f32)
        .collect();
    let mut out = vec![];
    let mut first = 0;
    for (node, j) in joints.iter().enumerate() {
        let own = first..first + j.channels.len();
        first = own.end;
        let rows = frames.clone().map(|f| &f[own.clone()]);
        let mut add = |path, values| {
            out.push(Channel {
                node,
                path,
                curve: Curve::Linear,
                times: times.clone(),
                values,
            });
        };
        if j.channels.iter().any(|(turns, _)| !turns) {
            let instead = rows.clone().next().is_none_or(|row| replaces(j, row));
            let places = rows.clone().flat_map(|row| place(j, row, instead));
            add(Path::Translation, places.collect());
        }
        if j.channels.iter().any(|(turns, _)| *turns) {
            let mut last = [0.0, 0.0, 0.0, 1.0];
            let turned = rows.flat_map(|row| {
                let q = turn(j, row);
                // The same rotation has two signs. The next one is the nearer of them.
                let near: f32 = q.iter().zip(&last).map(|(a, b)| a * b).sum();
                last = if near < 0.0 { q.map(|v| -v) } else { q };
                last
            });
            add(Path::Rotation, turned.collect());
        }
    }
    out
}

/// Programs do not agree whether the position in the motion is on top of the offset, or instead of
/// it. It is the one that keeps the bone closer to its length.
fn replaces(j: &Joint, row: &[f32]) -> bool {
    let far = |v: [f32; 3]| v.iter().map(|v| v * v).sum::<f32>();
    let whole = place(j, row, true);
    let moved = [0, 1, 2].map(|k| whole[k] - j.offset[k]);
    far(moved) <= far(whole)
}

fn place(j: &Joint, row: &[f32], instead: bool) -> [f32; 3] {
    let mut out = j.offset;
    for ((_, axis), v) in j.channels.iter().zip(row).filter(|((turns, _), _)| !turns) {
        let k = *axis as usize;
        out[k] = if instead { *v } else { j.offset[k] + v };
    }
    out
}

/// The rotations one after the other, each around the axes that the ones before have turned
fn turn(j: &Joint, row: &[f32]) -> [f32; 4] {
    let mut q = [0.0f64, 0.0, 0.0, 1.0];
    for ((_, axis), v) in j.channels.iter().zip(row).filter(|((turns, _), _)| *turns) {
        let (sin, cos) = (f64::from(*v).to_radians() / 2.0).sin_cos();
        let [x, y, z, w] = q;
        q = match axis {
            Axis::X => [
                w * sin + x * cos,
                y * cos + z * sin,
                z * cos - y * sin,
                w * cos - x * sin,
            ],
            Axis::Y => [
                x * cos - z * sin,
                w * sin + y * cos,
                z * cos + x * sin,
                w * cos - y * sin,
            ],
            Axis::Z => [
                x * cos + y * sin,
                y * cos - x * sin,
                w * sin + z * cos,
                w * cos - z * sin,
            ],
        };
    }
    q.map(|v| v as f32)
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The matrix that moves `p` to the origin
#[rustfmt::skip]
fn away(p: [f32; 3]) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        -p[0], -p[1], -p[2], 1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joint(offset: [f32; 3], channels: &[(bool, Axis)]) -> Joint {
        Joint {
            offset,
            channels: channels.to_vec(),
            ..Joint::default()
        }
    }

    #[test]
    fn rotations_go_in_the_order_of_the_file() {
        let j = joint([0.0; 3], &[(true, Axis::Z), (true, Axis::X)]);
        // Z then X, both a quarter: what was X ends at Y, what was Y ends at Z.
        let q = turn(&j, &[90.0, 90.0]);
        assert!(q.iter().all(|v| (v - 0.5).abs() < 1e-6), "{q:?}");
    }

    #[test]
    fn a_position_is_instead_of_the_offset_or_on_top_of_it() {
        let axes = [(false, Axis::X), (false, Axis::Y), (false, Axis::Z)];
        let j = joint([0.0, 9.0, 0.0], &axes);
        for row in [[0.0, 9.5, 0.0], [0.0, 0.5, 0.0]] {
            let at = place(&j, &row, replaces(&j, &row));
            assert_eq!(at, [0.0, 9.5, 0.0]);
        }
    }

    fn open(text: &str) -> Result<Converted, Failure> {
        convert("a.bvh", &Files::from([("a.bvh".into(), text.into())]))
    }

    #[test]
    fn joints_without_channels_and_many_roots() {
        let done = open(
            "HIERARCHY\nROOT The hips {\nOFFSET 0 0 0\nCHANNELS 0\nEnd Site\n{ OFFSET 0 1 0 } }\n\
             ROOT Other\n{\nOFFSET 1 0 0\nCHANNELS 1 Yrotation\nEnd Site\n{\nOFFSET 0 1 0\n}\n}\n\
             MOTION\nFrames: 2\nFrame Time: 0.5\n10\n20\n",
        );
        let glb = String::from_utf8_lossy(&done.unwrap().glb).into_owned();
        assert!(glb.contains(r#""name":"The hips""#) && glb.contains(r#""name":"Motion""#));
    }

    #[test]
    fn says_what_is_wrong() {
        let bones = "HIERARCHY\nROOT a\n{\nOFFSET 0 0 0\nCHANNELS 1 Xrotation\n";
        for (text, code) in [
            ("".into(), Code::Format),
            (bones.into(), Code::Truncated),
            (format!("{bones}}}\nMOTION\nFrames: 0\n"), Code::Empty),
            (format!("{bones}What 1\n}}"), Code::Broken),
            (
                format!(
                    "{bones}End Site\n{{\nOFFSET 0 1 0\n}}\n}}\nMOTION\nFrames: 3\nFrame Time: 0.1\n1\n2\n"
                ),
                Code::Truncated,
            ),
        ] {
            let e = open(&text).unwrap_err();
            assert_eq!(e.code, code, "{text}: {e}");
        }
    }
}
