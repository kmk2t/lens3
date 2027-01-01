use baozi_core::{
    AnimationChannel, AnimationClip, AnimationInterpolation, AnimationTarget, AnimationValues,
    EulerBakeConfig, Scene, lower_bezier_to_cubic_spline, lower_euler_rotation_channel,
};
use miru3d_glb_writer::{Channel, Curve, Failure, Path, charge};
use std::collections::{BTreeMap, HashMap};

/// The channels of one animation, which starts at 0. `shown` has the nodes of every instance of a
/// mesh.
pub fn read(
    scene: &Scene,
    clip: &AnimationClip,
    shown: &HashMap<usize, Vec<usize>>,
    skipped: &mut Vec<&'static str>,
) -> Result<Vec<Channel>, Failure> {
    let first = clip.channels.iter().filter_map(|c| c.timestamps.first());
    let start = first.copied().fold(f64::INFINITY, f64::min);
    if !start.is_finite() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    // The weights that come one by one, by instance and number
    let mut single: BTreeMap<usize, Vec<(usize, Channel)>> = BTreeMap::new();
    for source in &clip.channels {
        let Some(c) = plain(source) else {
            skipped.push("animations");
            continue;
        };
        match c.target {
            AnimationTarget::NodeTranslation(n) => {
                out.extend(channel(&c, n.index(), Path::Translation, 3, start));
            }
            AnimationTarget::NodeRotation(n) => {
                out.extend(channel(&c, n.index(), Path::Rotation, 4, start));
            }
            AnimationTarget::NodeScale(n) => {
                out.extend(channel(&c, n.index(), Path::Scale, 3, start));
            }
            AnimationTarget::MeshInstanceMorphWeights(i) => {
                let count = targets(scene, i.index());
                for node in shown.get(&i.index()).into_iter().flatten() {
                    // Each has times and weights of its own.
                    charge(c.timestamps.len().saturating_mul(12 * count + 4))?;
                    out.extend(channel(&c, *node, Path::Weights, count, start));
                }
            }
            AnimationTarget::SparseMorphWeight {
                instance,
                target_index,
            } => {
                let to = single.entry(instance.index()).or_default();
                let one = channel(&c, 0, Path::Weights, 1, start);
                to.extend(one.map(|c| (target_index as usize, c)));
            }
            _ => skipped.push("animations"),
        }
    }
    for (instance, channels) in &single {
        for node in shown.get(instance).into_iter().flatten() {
            out.extend(together(scene, *instance, *node, channels)?);
        }
    }
    out.retain(|c| moves(scene, c));
    hold(&mut out, (clip.duration - start) as f32);
    Ok(out)
}

/// Without angles and Bézier curves, which glTF does not have
fn plain(c: &AnimationChannel) -> Option<AnimationChannel> {
    if matches!(c.target, AnimationTarget::NodeEulerRotation { .. }) {
        let done = lower_euler_rotation_channel(c, EulerBakeConfig::default(), || false);
        return Some(done.ok()??.channel);
    }
    lower_bezier_to_cubic_spline(c).ok()
}

fn channel(
    c: &AnimationChannel,
    node: usize,
    path: Path,
    parts: usize,
    start: f64,
) -> Option<Channel> {
    let all = match &c.values {
        AnimationValues::Scalar(v) => &v[..],
        AnimationValues::Vec3(v) => v.as_flattened(),
        AnimationValues::Quat(v) | AnimationValues::Vec4(v) => v.as_flattened(),
        AnimationValues::MorphWeights { values, .. } => &values[..],
        _ => return None,
    };
    let curve = match c.interpolation {
        AnimationInterpolation::Step => Curve::Step,
        AnimationInterpolation::CubicSpline => Curve::Cubic,
        _ => Curve::Linear,
    };
    let parts = if curve == Curve::Cubic {
        parts * 3
    } else {
        parts
    };
    if parts == 0 || all.len() != c.timestamps.len() * parts {
        return None;
    }
    let mut out = Channel {
        node,
        path,
        curve,
        times: vec![],
        values: vec![],
    };
    for (time, value) in c.timestamps.iter().zip(all.chunks_exact(parts)) {
        let time = (*time - start) as f32;
        if time.is_finite() && out.times.last().is_none_or(|last| time > *last) {
            out.times.push(time);
            out.values.extend(value);
        }
    }
    (!out.times.is_empty()).then_some(out)
}

fn targets(scene: &Scene, instance: usize) -> usize {
    let mesh = scene.mesh_instances.get(instance).map(|i| i.mesh);
    mesh.and_then(|m| scene.mesh(m))
        .map_or(0, |m| m.morph_targets.len())
}

/// The weights of all the morph targets of a mesh. glTF has them on the same times.
fn together(
    scene: &Scene,
    instance: usize,
    node: usize,
    channels: &[(usize, Channel)],
) -> Result<Option<Channel>, Failure> {
    let own = &scene.mesh_instances[instance];
    let Some(mesh) = scene.mesh(own.mesh) else {
        return Ok(None);
    };
    let mut rest = own
        .morph_weights
        .clone()
        .unwrap_or_else(|| mesh.default_morph_weights.clone());
    rest.resize(mesh.morph_targets.len(), 0.0);
    let mut times: Vec<f32> = channels
        .iter()
        .flat_map(|(_, c)| c.times.iter().copied())
        .collect();
    times.sort_by(f32::total_cmp);
    times.dedup();
    if times.len() * rest.len() > 10_000_000 {
        return Ok(None);
    }
    charge(4 * times.len() * (rest.len() + 1))?;
    let mut values = Vec::with_capacity(times.len() * rest.len());
    for t in &times {
        let from = values.len();
        values.extend(&rest);
        for (target, c) in channels {
            if let Some(to) = values.get_mut(from + target) {
                *to = value(c, *t);
            }
        }
    }
    let steps = channels.iter().all(|(_, c)| c.curve == Curve::Step);
    Ok(Some(Channel {
        node,
        path: Path::Weights,
        curve: if steps { Curve::Step } else { Curve::Linear },
        times,
        values,
    }))
}

/// One number at a time
fn value(c: &Channel, t: f32) -> f32 {
    let each = c.values.len() / c.times.len();
    let at = |i: usize| c.values[i * each + each / 2];
    let next = c.times.partition_point(|k| *k <= t);
    if next == 0 {
        return at(0);
    }
    if next == c.times.len() || c.curve == Curve::Step {
        return at(next - 1);
    }
    let (a, b) = (c.times[next - 1], c.times[next]);
    at(next - 1) + (at(next) - at(next - 1)) * (t - a) / (b - a)
}

/// Whether the channel does more than the node does by itself
fn moves(scene: &Scene, c: &Channel) -> bool {
    let trs = scene
        .nodes
        .get(c.node)
        .and_then(|n| n.transform.try_to_trs());
    let Some((t, r, s)) = trs.filter(|_| c.path != Path::Weights) else {
        return true;
    };
    let (t, r, s) = (t.to_array(), r.to_array(), s.to_array());
    let rest = match c.path {
        Path::Translation => &t[..],
        Path::Rotation => &r[..],
        _ => &s[..],
    };
    let far = |v: &[f32], sign: f32| v.iter().zip(rest).any(|(a, b)| (a - b * sign).abs() > 1e-6);
    // Turned by the other sign, a rotation is the same.
    let other = if c.path == Path::Rotation { -1.0 } else { 1.0 };
    c.curve == Curve::Cubic
        || (c.values.chunks_exact(rest.len())).any(|v| far(v, 1.0) && far(v, other))
}

/// An animation can go on after its last key. glTF says how long it is only with its keys.
fn hold(channels: &mut [Channel], end: f32) {
    let last = |c: &Channel| c.times.last().copied().unwrap_or(0.0);
    if !end.is_finite() || channels.iter().any(|c| last(c) + 1e-4 >= end) {
        return;
    }
    // The slopes of a curve would go on, too.
    if let Some(c) = channels.iter_mut().find(|c| c.curve != Curve::Cubic) {
        let parts = c.values.len() / c.times.len();
        c.times.push(end);
        c.values.extend_from_within(c.values.len() - parts..);
    }
}
