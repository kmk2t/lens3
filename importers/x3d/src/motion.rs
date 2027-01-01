//! Clocks, and what they move: a TimeSensor goes to an interpolator, and that to a Transform.

use crate::shape::{MOST, turn};
use crate::tree::{Id, Tree};
use glam::{Quat, Vec3};
use miru3d_glb_writer::{Channel, Curve, Failure, Glb, Path, charge, check, most};
use std::collections::{HashMap, HashSet};

/// Where a node of the file ended up
pub struct Placed {
    pub node: usize,
    /// What its translation has to have added
    pub center: Vec3,
    /// What its rotation has to have after it
    pub after: Quat,
}

struct Clip {
    name: String,
    seconds: f32,
    channels: Vec<Channel>,
    moved: HashSet<(usize, u8)>,
}

/// Returns whether something else moves too, which is not shown.
pub fn animations(
    tree: &Tree,
    placed: &HashMap<Id, Vec<Placed>>,
    glb: &mut Glb,
) -> Result<bool, Failure> {
    let mut routes: HashMap<&str, Vec<[&str; 3]>> = HashMap::new();
    for [from, out, to, into] in &tree.routes {
        routes.entry(from).or_default().push([out, to, into]);
    }
    let from = |name: &str| routes.get(name).into_iter().flatten();
    let mut left = false;
    let mut clips: Vec<Clip> = vec![];
    let mut room = most(MOST, 16);
    // Many clocks, routes and nodes can have the same name, and then all go to all.
    let mut spend = |count: usize| -> Result<(), Failure> {
        let lost = || Failure::too_large("the animations have too many parts");
        room = room.checked_sub(count).ok_or_else(lost)?;
        Ok(())
    };
    for clock in tree.items.iter().filter(|i| i.kind == "TimeSensor") {
        spend(clock.weight())?;
        let seconds = clock.number("cycleInterval", 1.0)?;
        if clock.name.is_empty() || seconds <= 0.0 {
            continue;
        }
        let mut channels = vec![];
        let mut moved = HashSet::new();
        for [out, name, _] in from(clock.name) {
            spend(1)?;
            if !out.starts_with("fraction") {
                continue;
            }
            let Some(curve) = tree.named.get(name).map(|i| &tree.items[*i]) else {
                continue;
            };
            for [out, to, into] in from(name) {
                spend(1)?;
                if !out.starts_with("value") {
                    continue;
                }
                let into = into.strip_prefix("set_").unwrap_or(into);
                let into = into.strip_suffix("_changed").unwrap_or(into);
                let (path, key) = match (curve.kind, into) {
                    ("PositionInterpolator", "translation") => (Path::Translation, 0),
                    ("OrientationInterpolator", "rotation") => (Path::Rotation, 1),
                    ("PositionInterpolator", "scale") => (Path::Scale, 2),
                    _ => {
                        left = true;
                        continue;
                    }
                };
                let places = tree.named.get(to).and_then(|id| placed.get(id));
                for place in places.into_iter().flatten() {
                    spend(1)?;
                    // Two that move the same thing: the later one of them is what is seen.
                    if !moved.insert((place.node, key)) {
                        continue;
                    }
                    spend(curve.weight())?;
                    let mut times: Vec<f32> = curve.numbers("key")?;
                    let mut values: Vec<f32> = match path {
                        Path::Rotation => {
                            let turns = curve.groups::<4>("keyValue")?;
                            let turns = halfway(&mut times, turns);
                            let turns = turns.into_iter().map(|t| turn(t) * place.after);
                            turns.flat_map(|q| q.to_array()).collect()
                        }
                        Path::Translation => {
                            let places = curve.groups::<3>("keyValue")?.into_iter();
                            let places = places.map(|v| Vec3::from(v) + place.center);
                            places.flat_map(|v| v.to_array()).collect()
                        }
                        _ => curve.groups::<3>("keyValue")?.into_flattened(),
                    };
                    let size = if path == Path::Rotation { 4 } else { 3 };
                    times.truncate(values.len() / size);
                    values.truncate(times.len() * size);
                    let Some(last) = times.last().copied() else {
                        continue;
                    };
                    // It stays there until the clock starts again.
                    if last < 1.0 {
                        times.push(1.0);
                        values.extend_from_within(values.len() - size..);
                    }
                    let mut before = -1.0f32;
                    for t in &mut times {
                        // Two values at one time make it jump.
                        *t = (*t * seconds).max(before.next_up()).max(0.0);
                        before = *t;
                    }
                    spend(values.len())?;
                    charge(4 * (times.len() + values.len()) + 200)?;
                    channels.push(Channel {
                        node: place.node,
                        path,
                        curve: Curve::Linear,
                        times,
                        values,
                    });
                }
            }
        }
        if channels.is_empty() {
            continue;
        }
        // The wheels of a car may have a clock each. They belong together as long as they run
        // equally long and no two move the same thing.
        let same = |c: &&mut Clip| c.seconds == seconds && c.moved.is_disjoint(&moved);
        match clips.iter_mut().find(same) {
            Some(clip) => {
                clip.channels.extend(channels);
                clip.moved.extend(moved);
            }
            None => clips.push(Clip {
                name: clock.name.into(),
                seconds,
                channels,
                moved,
            }),
        }
    }
    for clip in clips {
        glb.animation(&clip.name, &clip.channels);
        check()?;
    }
    Ok(left)
}

/// Half a turn has no shorter way, and with 3.1416 for it, it would go back. So it gets a value in
/// the middle.
fn halfway(times: &mut Vec<f32>, turns: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
    let mut out: Vec<[f32; 4]> = vec![];
    let mut at = vec![];
    for (time, turn) in times.iter().zip(turns) {
        if let (Some(before), Some(start)) = (out.last().copied(), at.last().copied()) {
            let [x, y, z, a] = before;
            let far = (turn[3] - a).abs();
            if [x, y, z] == turn[..3] && (3.1..3.2).contains(&far) {
                out.push([x, y, z, (a + turn[3]) / 2.0]);
                at.push((start + time) / 2.0);
            }
        }
        out.push(turn);
        at.push(*time);
    }
    *times = at;
    out
}
