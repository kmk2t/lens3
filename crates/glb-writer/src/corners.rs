//! For formats that say something about the corners of every face, and not about whole vertices.

use crate::{Primitive, most, over};
use std::collections::HashMap;

/// How many faces around one corner are looked at to make it smooth. Without a limit, a shape with
/// all faces at one point takes the square of their number.
const AROUND: usize = 256;
/// How many bytes a vertex takes while they are gathered, with its place in the map
const VERTEX: usize = 180;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// Linear
    pub color: [f32; 4],
}

/// The corners of triangles. Equal ones become one vertex.
#[derive(Default)]
pub struct Corners {
    known: HashMap<[u32; 12], u32>,
    positions: Vec<f32>,
    normals: Vec<f32>,
    uvs: [Vec<f32>; 1],
    colors: Vec<f32>,
    indices: Vec<u32>,
}

impl Corners {
    pub fn add(&mut self, c: &Corner) {
        let mut key = [0; 12];
        let parts = [&c.position[..], &c.normal, &c.uv, &c.color];
        for (k, v) in key.iter_mut().zip(parts.into_iter().flatten()) {
            *k = v.to_bits();
        }
        let next = self.known.len() as u32;
        let i = *self.known.entry(key).or_insert(next);
        if i == next {
            if self.known.len() > most(usize::MAX, VERTEX) {
                over("a shape has too many corners");
                self.known.remove(&key);
                return;
            }
            self.positions.extend(c.position);
            self.normals.extend(c.normal);
            self.uvs[0].extend(c.uv);
            self.colors.extend(c.color);
        }
        self.indices.push(i);
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// What all corners have in the same way is of no use, and is left out: UVs of 0 and white.
    pub fn primitive(&self, material: usize) -> Primitive<'_> {
        let uvs = self.uvs[0].iter().any(|v| *v != 0.0);
        let colors = self.colors.iter().any(|v| *v != 1.0);
        let normals = self.normals.iter().any(|v| *v != 0.0);
        Primitive {
            positions: &self.positions,
            normals: if normals { &self.normals } else { &[] },
            uvs: if uvs { &self.uvs } else { &[] },
            colors: if colors { &self.colors } else { &[] },
            indices: &self.indices,
            material: Some(material),
            ..Primitive::default()
        }
    }
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| {
        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
        a[u] * b[v] - a[v] * b[u]
    })
}

pub fn unit(v: [f32; 3]) -> [f32; 3] {
    // The numbers may be so small or so large that their squares are not numbers any more.
    let most = v.iter().fold(0f32, |m, c| m.max(c.abs()));
    if most == 0.0 || !most.is_finite() {
        return [0.0; 3];
    }
    let v = v.map(|c| c / most);
    let length = v.iter().map(|c| c * c).sum::<f32>().sqrt();
    v.map(|c| c / length)
}

/// A normal for each corner of the triangles, which are vertices of `positions` that exist. Faces
/// that meet there count when `together` says so for the two of them, given how much they look the
/// same way (the cosine).
pub fn smooth(
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
    together: impl Fn(usize, usize, f32) -> bool,
) -> Vec<[[f32; 3]; 3]> {
    let key = |i: u32| positions[i as usize].map(|v| (v + 0.0).to_bits());
    let normals: Vec<[f32; 3]> = (triangles.iter())
        .map(|t| {
            let [a, b, c] = t.map(|i| positions[i as usize]);
            let side = |p: [f32; 3]| [0, 1, 2].map(|k| p[k] - a[k]);
            unit(cross(side(b), side(c)))
        })
        .collect();
    // By place, because the same point can be several vertices
    let mut around: HashMap<[u32; 3], Vec<u32>> = HashMap::new();
    for (face, t) in triangles.iter().enumerate() {
        for i in t {
            let faces = around.entry(key(*i)).or_default();
            if faces.len() < AROUND && faces.last() != Some(&(face as u32)) {
                faces.push(face as u32);
            }
        }
    }
    let own = |face: usize, i: u32| {
        let n = normals[face];
        let mut sum = n;
        for other in &around[&key(i)] {
            let other = *other as usize;
            let m = normals[other];
            let same = n[0] * m[0] + n[1] * m[1] + n[2] * m[2];
            if other != face && together(face, other, same) {
                sum = [0, 1, 2].map(|k| sum[k] + m[k]);
            }
        }
        // Faces that look away from each other leave nothing.
        match unit(sum) {
            [0.0, 0.0, 0.0] => n,
            sum => sum,
        }
    };
    (triangles.iter().enumerate())
        .map(|(face, t)| t.map(|i| own(face, i)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_are_smooth_only_together() {
        // Two faces of a box, which share an edge by place but not by number
        let positions = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let triangles = [[0, 1, 2], [3, 4, 5]];
        let flat = smooth(&positions, &triangles, |_, _, _| false);
        assert_eq!(flat, [[[0.0, 0.0, 1.0]; 3], [[1.0, 0.0, 0.0]; 3]]);
        let round = smooth(&positions, &triangles, |_, _, same| same > -0.1);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6);
        assert!(near(round[0][0], [half, 0.0, half]));
        assert!(near(round[0][1], [0.0, 0.0, 1.0]));
        assert!(near(round[1][1], round[0][2]));
    }

    #[test]
    fn equal_corners_are_one_vertex() {
        let mut all = Corners::default();
        for x in [0.0, 1.0, 2.0, 2.0, 1.0, 3.0] {
            all.add(&Corner {
                position: [x, 0.0, 0.0],
                color: [1.0; 4],
                ..Corner::default()
            });
        }
        let p = all.primitive(0);
        assert_eq!(p.indices, [0, 1, 2, 2, 1, 3]);
        assert_eq!(p.positions.len(), 12);
        assert!(p.uvs.is_empty() && p.colors.is_empty() && p.normals.is_empty());
    }
}
