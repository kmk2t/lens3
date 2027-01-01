use crate::{allocator, failure, mesh, quat, vec3};
use miru3d_glb_writer::{Channel, Curve, Failure, Node, Path, room};
use ufbx::{AnimStack, BakedAnim, BakedVec3, Scene};

/// The keys of one animation. FBX has curves of many kinds, on layers and on angles; ufbx gives
/// them as straight lines between enough points.
pub fn read(scene: &Scene, stack: &AnimStack, nodes: &[Node]) -> Result<Vec<Channel>, Failure> {
    let options = ufbx::BakeOpts {
        trim_start_time: true,
        key_reduction_enabled: true,
        key_reduction_rotation: true,
        temp_allocator: allocator(4),
        result_allocator: allocator(4),
        ..Default::default()
    };
    let baked = ufbx::bake_anim(scene, &stack.anim, options).map_err(failure)?;
    let mut out = vec![];
    for b in baked.nodes.iter() {
        let i = b.typed_id as usize;
        let Some(rest) = nodes.get(i) else { continue };
        let keys = b.translation_keys.iter().map(|k| (k.time, vec3(&k.value)));
        out.extend(channel(i, Path::Translation, keys, rest.translation));
        let keys = b.rotation_keys.iter().map(|k| (k.time, quat(&k.value)));
        out.extend(channel(i, Path::Rotation, keys, rest.rotation));
        let keys = b.scale_keys.iter().map(|k| (k.time, vec3(&k.value)));
        out.extend(channel(i, Path::Scale, keys, rest.scale));
    }
    // Many nodes may have the same mesh, and each has weights of its own.
    let mut all = 0;
    for (i, n) in scene.nodes.iter().enumerate() {
        if let Some(m) = n.mesh.as_ref().filter(|_| nodes[i].mesh.is_some()) {
            out.extend(weights(i, m, &baked, &mut all)?);
        }
    }
    hold(&mut out, baked.playback_duration as f32);
    Ok(out)
}

/// Nothing for a property that stays as it is without the animation
fn channel<const N: usize>(
    node: usize,
    path: Path,
    keys: impl Iterator<Item = (f64, [f32; N])>,
    rest: [f32; N],
) -> Option<Channel> {
    let mut out = Channel {
        node,
        path,
        curve: Curve::Linear,
        times: vec![],
        values: vec![],
    };
    let mut moves = false;
    for (time, value) in keys {
        let time = (time as f32).max(0.0);
        // Steps have two keys that are very close.
        if out.times.last().is_some_and(|last| time <= *last) {
            continue;
        }
        moves |= value.iter().zip(&rest).any(|(a, b)| (a - b).abs() > 1e-6);
        out.times.push(time);
        out.values.extend(value);
    }
    moves.then_some(out)
}

/// The weights of all the morph targets of a mesh. glTF has them on the same times.
fn weights(
    node: usize,
    m: &ufbx::Mesh,
    baked: &BakedAnim,
    all: &mut usize,
) -> Result<Option<Channel>, Failure> {
    let keys: Vec<(&[BakedVec3], f32)> = mesh::channels(m)
        .map(|c| {
            let e = baked.elements.iter();
            let keys = e
                .filter(|e| e.element_id == c.element.element_id)
                .flat_map(|e| e.props.iter())
                .find(|p| *p.name == *"DeformPercent")
                .map_or(&[][..], |p| &p.keys);
            (keys, c.weight as f32)
        })
        .collect();
    let mut times: Vec<f64> = keys
        .iter()
        .flat_map(|(k, _)| k.iter().map(|k| k.time))
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by_key(|t| *t as f32);
    // Every target has a weight at the times of all others.
    *all = all.saturating_add(times.len().saturating_mul(keys.len()));
    room(*all, 8)?;
    let values = times.iter().flat_map(|t| {
        keys.iter().map(|(keys, rest)| {
            if keys.is_empty() {
                *rest
            } else {
                (ufbx::evaluate_baked_vec3(keys, *t).x / 100.0) as f32
            }
        })
    });
    let values = values.collect();
    Ok((!times.is_empty()).then(|| Channel {
        node,
        path: Path::Weights,
        curve: Curve::Linear,
        times: times.iter().map(|t| (*t as f32).max(0.0)).collect(),
        values,
    }))
}

/// An animation can go on after its last key. glTF says how long it is only with its keys.
fn hold(channels: &mut [Channel], end: f32) {
    let last = |c: &Channel| c.times.last().copied().unwrap_or(0.0);
    if channels.iter().any(|c| last(c) + 1e-4 >= end) {
        return;
    }
    if let Some(c) = channels.first_mut() {
        let parts = c.values.len() / c.times.len();
        c.times.push(end);
        c.values.extend_from_within(c.values.len() - parts..);
    }
}
