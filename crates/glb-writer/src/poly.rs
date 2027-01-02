/// Longer outlines are cut from one corner, because the time grows with the square of their length.
const LONGEST: usize = 1024;
/// How often every corner is looked at, on average, before the rest is cut from one corner. Without
/// a limit, an outline made for it takes the cube of its length.
const TRIES: usize = 16;

/// Cuts a flat polygon, which may be concave, into triangles. `corners` are vertices of
/// `positions`, and all of them exist.
pub fn triangulate(positions: &[[f32; 3]], corners: &[u32], out: &mut Vec<u32>) {
    if corners.len() <= 3 || corners.len() > LONGEST {
        for i in 2..corners.len() {
            out.extend([corners[0], corners[i - 1], corners[i]]);
        }
        return;
    }
    // Most have few corners, and there are many of them.
    const FEW: usize = 8;
    if corners.len() <= FEW {
        let (mut points, mut left) = ([[0.0; 2]; FEW], [0; FEW]);
        let n = corners.len();
        return cut(positions, corners, &mut points[..n], &mut left[..n], out);
    }
    let (mut points, mut left) = (vec![[0.0; 2]; corners.len()], vec![0; corners.len()]);
    cut(positions, corners, &mut points, &mut left, out);
}

/// `points` and `left` have room for every corner.
fn cut(
    positions: &[[f32; 3]],
    corners: &[u32],
    points: &mut [[f64; 2]],
    mut left: &mut [usize],
    out: &mut Vec<u32>,
) {
    flat(positions, corners, points);
    left.iter_mut().enumerate().for_each(|(i, to)| *to = i);
    let mut tries = corners.len() * TRIES;
    let mut from = 0;
    while left.len() > 3 && tries > 0 {
        let n = left.len();
        let around = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        // Without an ear the outline crosses itself or has no area. Then any corner will do.
        let mut next = (0..n).map(|i| (from + i) % n);
        let i = next.find(|i| {
            tries = tries.saturating_sub(1);
            tries == 0 || is_ear(points, left, around(*i))
        });
        let i = i.unwrap_or(0);
        out.extend(around(i).map(|k| corners[k]));
        left.copy_within(i + 1.., i);
        left = &mut left[..n - 1];
        from = i;
    }
    for i in 2..left.len() {
        out.extend([left[0], left[i - 1], left[i]].map(|k| corners[k]));
    }
}

/// The outline as seen from its front, where it goes counterclockwise
fn flat(positions: &[[f32; 3]], corners: &[u32], points: &mut [[f64; 2]]) {
    let at = |i: usize| positions[corners[i % corners.len()] as usize].map(f64::from);
    let mut normal = [0.0; 3];
    for i in 0..corners.len() {
        let (a, b) = (at(i), at(i + 1));
        for (k, n) in normal.iter_mut().enumerate() {
            let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            *n += (a[u] - b[u]) * (a[v] + b[v]);
        }
    }
    let k = (0..3)
        .max_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()))
        .unwrap_or(2);
    let (u, v) = ((k + 1) % 3, (k + 2) % 3);
    let (u, v) = if normal[k] < 0.0 { (v, u) } else { (u, v) };
    for (i, to) in points.iter_mut().enumerate() {
        let p = at(i);
        *to = [p[u], p[v]];
    }
}

fn is_ear(points: &[[f64; 2]], left: &[usize], [a, b, c]: [usize; 3]) -> bool {
    let (a, b, c) = (points[a], points[b], points[c]);
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let inside = |p: [f64; 2]| {
        ![a, b, c].contains(&p)
            && side(a, b, p) >= 0.0
            && side(b, c, p) >= 0.0
            && side(c, a, p) >= 0.0
    };
    side(a, b, c) > 0.0 && !left.iter().any(|i| inside(points[*i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[[f32; 3]], t: &[u32]) -> f32 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| p[i as usize]);
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / 2.0
    }

    #[test]
    fn a_concave_outline_is_covered_once() {
        // An L with an area of 3, starting where a fan from the first corner would be wrong
        let l = [
            [2.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 2.0, 0.0],
            [0.0, 2.0, 0.0],
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
        ];
        for start in 0..6 {
            let corners: Vec<u32> = (0..6).map(|i| (i + start) % 6).collect();
            let mut out = vec![];
            triangulate(&l, &corners, &mut out);
            assert_eq!(out.len(), 12);
            let areas: Vec<f32> = out.chunks(3).map(|t| area(&l, t)).collect();
            assert!(areas.iter().all(|a| *a > 0.0), "{areas:?}");
            assert_eq!(areas.iter().sum::<f32>(), 3.0);
        }
    }

    #[test]
    fn an_outline_without_ears_ends_soon() {
        // It jumps a third of a circle every time, and has its center as a corner.
        let n = 1024;
        let place = |i: u32| (f64::from(i) * 341.0 / 1023.0 * std::f64::consts::TAU).sin_cos();
        let mut star: Vec<[f32; 3]> = (0..n - 1)
            .map(|i| [place(i).0 as f32, place(i).1 as f32, 0.0])
            .collect();
        star.push([0.0; 3]);
        let corners: Vec<u32> = (0..n).collect();
        let start = std::time::Instant::now();
        let mut out = vec![];
        for _ in 0..10 {
            out.clear();
            triangulate(&star, &corners, &mut out);
            assert_eq!(out.len(), (n as usize - 2) * 3);
        }
        assert!(start.elapsed().as_secs() < 10);
    }

    #[test]
    fn an_outline_without_area_ends() {
        let mut out = vec![];
        triangulate(&[[0.0; 3]; 5], &[0, 1, 2, 3, 4], &mut out);
        assert_eq!(out.len(), 9);
    }
}
