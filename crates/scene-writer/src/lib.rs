//! Turns a scene of baozi, which reads USD, COLLADA and 3MF, into GLB. The importers of those
//! formats are this and one reader each.

mod animation;
mod material;
mod mesh;

use baozi_core::{Axis, Mat4, MeshInstance, NodeId, Scene};
use baozi_import::{
    AssetPath, DependencyKind, FormatImporter, FormatRegistry, ImageLoadPolicy, ImportError,
    ImportErrorKind, ImportOptions, Importer, MemoryAssetIo,
};
use lens3_glb_writer::{Code, Converted, Failure, Files, Glb, Node, check};
use std::collections::HashMap;

pub use baozi_import::Diagnostic;

/// How many copies of meshes, beyond the nodes of the file, are shown at most
const COPIES: usize = 100_000;

pub struct Reader<'a> {
    pub format: String,
    /// Whether images are inside the file. If not, only their names are read.
    pub packed: bool,
    /// Whether colors of the vertices are only for surfaces without a material
    pub plain_colors: bool,
    /// The name in `skipped` of what a message of baozi is about
    pub skipped: &'a dyn Fn(&Diagnostic) -> Option<&'static str>,
}

/// The files that hold parts of the model, but not the images: the viewer looks for those itself.
pub fn deps(reader: impl FormatImporter, name: &str, bytes: &[u8]) -> Vec<String> {
    let Ok((importer, path)) = open(reader, name) else {
        return vec![];
    };
    let all = importer.list_dependencies_bytes(path.as_str(), bytes);
    let parts = all.unwrap_or_default().into_iter();
    parts
        .filter(|d| d.kind == DependencyKind::ModelPart)
        .filter_map(|d| d.resolved)
        .map(|p| p.as_str().to_owned())
        .collect()
}

pub fn convert(
    reader: impl FormatImporter,
    main: &str,
    files: &Files,
    about: Reader,
) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let (importer, path) = open(reader, main)?;
    let policy = if about.packed {
        ImageLoadPolicy::default()
    } else {
        ImageLoadPolicy::ExternalRefOnly
    };
    let options = importer.options().clone().with_image_load_policy(policy);
    let mut io = MemoryAssetIo::new();
    for (name, bytes) in files.iter().filter(|(name, _)| *name != main) {
        if let Ok(path) = AssetPath::new(name) {
            io.insert(path, bytes.clone());
        }
    }
    io.insert(path.clone(), bytes.clone());
    let report = importer
        .read_asset_with(&io, &path, &options)
        .map_err(failure)?;
    let mut skipped: Vec<_> = report
        .diagnostics
        .iter()
        .filter_map(about.skipped)
        .collect();
    let cages: Vec<&str> = (report.diagnostics.iter())
        .filter(|d| d.code == "usd.subdivision")
        .map(|d| d.message.as_str())
        .collect();
    let scene = report.scene;
    if !scene.lights.is_empty() {
        skipped.push("lights");
    }
    let glb = write(&scene, &about, &cages, &mut skipped)?;
    skipped.sort_unstable();
    skipped.dedup();
    Ok(Converted {
        glb,
        format: about.format,
        unit: scene.space.unit_scale_to_meters.is_some(),
        skipped,
        unread_faces: 0,
    })
}

/// A reader for this format alone, whatever the file is called
fn open(reader: impl FormatImporter, name: &str) -> Result<(Importer, AssetPath), Failure> {
    let id = reader.info().id;
    let mut registry = FormatRegistry::new();
    registry.register(reader).map_err(failure)?;
    let options = ImportOptions::new().with_format_id(id);
    #[cfg(not(target_arch = "wasm32"))]
    let options = options.with_limits(limits());
    let importer = Importer::new(registry).with_options(options);
    let name = if name.is_empty() { "model" } else { name };
    let path = AssetPath::new(name).map_err(|e| Failure::read(e.to_string()))?;
    Ok((importer, path))
}

/// What baozi allows, and less when the caller does. With 1 GB of memory it is about what baozi
/// has for files from others.
#[cfg(not(target_arch = "wasm32"))]
fn limits() -> baozi_import::ImportLimits {
    use lens3_glb_writer::{most, reading, unpacked};
    let all = baozi_import::ImportLimits::new();
    // As text, a file takes a few times of its size.
    let bytes = |each| unpacked(most(usize::MAX, each)) as u64;
    all.with_max_file_bytes(all.max_file_bytes.min(bytes(4)))
        .with_max_total_bytes(all.max_total_bytes.min(bytes(2)))
        .with_max_image_bytes(all.max_image_bytes.min(reading() / 4))
        .with_max_vertices(most(all.max_vertices, 500))
        .with_max_indices(most(all.max_indices, 170))
        .with_max_meshes(most(all.max_meshes, 20_000))
        .with_max_nodes(most(all.max_nodes, 10_000))
}

fn failure(e: ImportError) -> Failure {
    let code = match e.kind() {
        ImportErrorKind::LimitExceeded { .. } | ImportErrorKind::Allocation { .. } => {
            Code::TooLarge
        }
        ImportErrorKind::UnknownFormat(_) => Code::Format,
        // Something other than an image is not there.
        ImportErrorKind::Asset { path, .. } => return Failure::missing(path.as_str()),
        ImportErrorKind::Reference { reference, .. } => {
            return Failure::missing(reference.to_string());
        }
        _ => Code::Broken,
    };
    Failure::new(code, e.to_string())
}

fn write(
    scene: &Scene,
    about: &Reader,
    cages: &[&str],
    skipped: &mut Vec<&'static str>,
) -> Result<Vec<u8>, Failure> {
    if mesh::too_large(scene) {
        return Err(Failure::too_large("there are too many morph targets"));
    }
    let mut glb = Glb::default();
    let mut writer = mesh::Writer::new(scene, about.plain_colors, cages);
    // Nodes keep their numbers. Others come after them.
    let mut nodes: Vec<Node> = scene.nodes.iter().map(node).collect();
    let visible = scene.compute_effective_visibility();
    // The nodes that show an instance of a mesh, for its morph targets
    let mut shown: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut copies = 0;
    for (i, instance) in scene.mesh_instances.iter().enumerate() {
        check()?;
        let at = instance.node.index();
        if !visible.get(at).is_some_and(|v| *v) || !is_seen(instance) {
            skipped.push("hidden");
            continue;
        }
        let Some(mesh) = writer.write(&mut glb, instance, skipped) else {
            continue;
        };
        let places: Vec<Option<Node>> = match &instance.instance_transforms {
            // One more than there may be, which is then left out
            Some(all) => (all.iter().take(COPIES + 1 - copies))
                .map(|t| Some(placed(*t)))
                .collect(),
            None if nodes[at].mesh.is_none() => vec![None],
            None => vec![Some(Node::default())],
        };
        for place in places {
            let to = match place {
                None => at,
                Some(_) if copies == COPIES => {
                    skipped.push("instances");
                    break;
                }
                Some(node) => {
                    copies += 1;
                    nodes.push(node);
                    let last = nodes.len() - 1;
                    nodes[at].children.push(last);
                    last
                }
            };
            nodes[to].mesh = Some(mesh);
            nodes[to].skin = writer.skin(&mut glb, instance, to);
            shown.entry(i).or_default().push(to);
        }
    }
    if shown.is_empty() {
        return Err(Failure::empty("there are no surfaces that are shown"));
    }
    let mut animated = vec![];
    for clip in &scene.animations {
        let channels = animation::read(scene, clip, &shown, skipped)?;
        if !channels.is_empty() {
            animated.push((clip, channels));
        }
    }
    // glTF cannot move a node with a matrix.
    for c in animated.iter().flat_map(|(_, channels)| channels) {
        if nodes[c.node].matrix.take().is_some()
            && let Some((t, r, s)) = scene.nodes[c.node].transform.decompose_trs_lossy()
        {
            nodes[c.node].translation = t.to_array();
            nodes[c.node].rotation = r.to_array();
            nodes[c.node].scale = s.to_array();
        }
    }
    if let Some(matrix) = to_gltf(scene) {
        nodes.push(Node {
            name: "Units and axes".into(),
            matrix: Some(matrix),
            children: scene.roots.iter().map(|r: &NodeId| r.index()).collect(),
            ..Node::default()
        });
    }
    for node in nodes {
        glb.node(node);
    }
    for (clip, channels) in &animated {
        glb.animation(clip.name.as_deref().unwrap_or("Animation"), channels);
    }
    Ok(glb.finish())
}

/// Shapes that are only there to be bumped into are not.
fn is_seen(instance: &MeshInstance) -> bool {
    let visual = baozi_core::GeometryRoleFlags::VISUAL;
    instance.collision_role.contains(visual)
}

fn node(n: &baozi_core::Node) -> Node {
    Node {
        name: n.name.clone().unwrap_or_default(),
        children: n.children.iter().map(|c| c.index()).collect(),
        ..placed(n.transform)
    }
}

fn placed(t: baozi_core::AuthoredTransform) -> Node {
    match t.try_to_trs() {
        Some((translation, rotation, scale)) => Node {
            translation: translation.to_array(),
            rotation: rotation.to_array(),
            scale: scale.to_array(),
            ..Node::default()
        },
        None => Node {
            matrix: Some(t.to_matrix().into()),
            ..Node::default()
        },
    }
}

/// Meters with Y up. Nothing if the scene has that already.
fn to_gltf(scene: &Scene) -> Option<[f32; 16]> {
    let s = scene.space.unit_scale_to_meters.unwrap_or(1.0) as f32;
    let up = scene.space.up_axis.unwrap_or(Axis::PosY);
    if s == 1.0 && up == Axis::PosY {
        return None;
    }
    let columns = match up {
        Axis::PosZ => [[s, 0.0, 0.0], [0.0, 0.0, -s], [0.0, s, 0.0]],
        Axis::PosX => [[0.0, s, 0.0], [-s, 0.0, 0.0], [0.0, 0.0, s]],
        _ => [[s, 0.0, 0.0], [0.0, s, 0.0], [0.0, 0.0, s]],
    };
    let [x, y, z] = columns.map(|[a, b, c]| [a, b, c, 0.0]);
    Some(Mat4::from_cols_array_2d([x, y, z, [0.0, 0.0, 0.0, 1.0]]).into())
}
