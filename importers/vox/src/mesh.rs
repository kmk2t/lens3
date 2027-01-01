//! The surface of a model of voxels.

use crate::scene::Model;
use miru3d_glb_writer::{Failure, room, to_linear};

/// The sides with one material
#[derive(Default)]
pub struct Surface {
    pub positions: Vec<f32>,
    pub colors: Vec<f32>,
    pub indices: Vec<u32>,
}

/// The sides of all voxels that can be seen, by the number of the color in `material_of`. Sides next
/// to each other with the same color are one rectangle. `clear` has the colors to look through.
pub fn surfaces(
    model: &Model,
    palette: &[[u8; 4]; 256],
    material_of: &[usize; 256],
    clear: &[bool; 256],
) -> Result<Vec<Surface>, Failure> {
    let count = material_of.iter().max().map_or(0, |m| m + 1);
    let mut out: Vec<Surface> = (0..count).map(|_| Surface::default()).collect();
    let size = model.size;
    let place = |at: [usize; 3]| at[0] + size[0] * (at[1] + size[1] * at[2]);
    let mut grid = vec![0u8; size.iter().product()];
    let other = |axis: usize| ((axis + 1) % 3, (axis + 2) % 3);
    // For every axis, which rows of its layers have voxels. Most models are nearly empty.
    let mut used = [0, 1, 2].map(|axis| vec![false; size[axis] * size[other(axis).1]]);
    for [x, y, z, color] in &model.voxels {
        let at = [*x, *y, *z].map(usize::from);
        if at.iter().zip(size).all(|(a, s)| *a < s) {
            grid[place(at)] = *color;
            for (axis, used) in used.iter_mut().enumerate() {
                let v = other(axis).1;
                used[at[axis] * size[v] + at[v]] = true;
            }
        }
    }
    for (axis, used) in used.iter().enumerate() {
        let (u, v) = other(axis);
        let mut mask = vec![0u8; size[u] * size[v]];
        for layer in 0..size[axis] {
            let used = &used[layer * size[v]..][..size[v]];
            let rows = || (0..size[v]).filter(|row| used[*row]);
            if rows().next().is_none() {
                continue;
            }
            for up in [false, true] {
                let beyond = if up {
                    Some(layer + 1).filter(|n| *n < size[axis])
                } else {
                    layer.checked_sub(1)
                };
                let mut at = [0; 3];
                for i in rows().flat_map(|row| row * size[u]..(row + 1) * size[u]) {
                    (at[axis], at[u], at[v]) = (layer, i % size[u], i / size[u]);
                    let own = grid[place(at)];
                    let next = beyond.map_or(0, |n| {
                        at[axis] = n;
                        grid[place(at)]
                    });
                    // Nothing is seen through a voxel, unless it is clear and this one is not.
                    let hidden = next != 0 && (!clear[next as usize] || clear[own as usize]);
                    mask[i] = if hidden { 0 } else { own };
                }
                let depth = layer + usize::from(up);
                rectangles(&mut mask, size[u], rows(), |color, from, to| {
                    let corner = |a: usize, b: usize| {
                        let mut p = [0.0; 3];
                        (p[axis], p[u], p[v]) = (depth as f32, a as f32, b as f32);
                        p
                    };
                    let surface = &mut out[material_of[color as usize]];
                    let first = (surface.positions.len() / 3) as u32;
                    for (a, b) in [
                        (from[0], from[1]),
                        (to[0], from[1]),
                        (to[0], to[1]),
                        (from[0], to[1]),
                    ] {
                        surface.positions.extend(corner(a, b));
                        let [r, g, b, _] = palette[color as usize];
                        surface
                            .colors
                            .extend([r, g, b].map(|c| to_linear(f32::from(c) / 255.0)));
                        surface.colors.push(1.0);
                    }
                    let turn = if up {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [0, 2, 1, 0, 3, 2]
                    };
                    surface.indices.extend(turn.map(|i| first + i));
                });
            }
            // Where voxels hardly touch, their sides take far more memory than they do.
            let sides: usize = out.iter().map(|s| s.indices.len() / 6).sum();
            room(sides, 250)?;
        }
    }
    Ok(out)
}

/// Calls `found` with the color, the start and the end of every rectangle, and clears the mask.
/// Only `rows` have something.
fn rectangles(
    mask: &mut [u8],
    width: usize,
    rows: impl Iterator<Item = usize>,
    mut found: impl FnMut(u8, [usize; 2], [usize; 2]),
) {
    if width == 0 {
        return;
    }
    let height = mask.len() / width;
    for y in rows {
        let mut x = 0;
        while x < width {
            let color = mask[y * width + x];
            if color == 0 {
                x += 1;
                continue;
            }
            let row = &mask[y * width + x..(y + 1) * width];
            let wide = row.iter().take_while(|c| **c == color).count();
            let same = |y: usize| {
                let from = y * width + x;
                mask[from..from + wide].iter().all(|c| *c == color)
            };
            let high = 1 + (y + 1..height).take_while(|y| same(*y)).count();
            for y in y..y + high {
                mask[y * width + x..][..wide].fill(0);
            }
            found(color, [x, y], [x + wide, y + high]);
            x += wide;
        }
    }
}
