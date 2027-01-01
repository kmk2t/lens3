//! Turns USD into GLB, with its bones, weights, morph targets, animations and materials: the text
//! (USDA), the binary (USDC) and the package with the images (USDZ).

use baozi_format_usd::UsdImporter;
use miru3d_glb_writer::importer;
use miru3d_scene_writer::{Diagnostic, Reader};

importer!(deps, convert);

/// The layers that this one is made of
pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
    miru3d_scene_writer::deps(UsdImporter, name, bytes)
}

pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files.get(main).map_or(&[][..], |b| b);
    let packed = bytes.starts_with(b"PK");
    let kind = if packed {
        "USDZ"
    } else if bytes.starts_with(b"PXR-USDC") {
        "USDC"
    } else {
        "USDA"
    };
    let about = Reader {
        format: kind.into(),
        packed,
        // `displayColor` is for programs that do not know the material.
        plain_colors: true,
        skipped: &skipped,
    };
    miru3d_scene_writer::convert(UsdImporter, main, files, about)
}

fn skipped(d: &Diagnostic) -> Option<&'static str> {
    let says = |words: &[&str]| words.iter().any(|w| d.message.contains(w));
    Some(match d.code {
        "usd.prim_type" if says(&["Curves", "Nurbs", "HermiteCurves"]) => "curves",
        "usd.prim_type" if says(&["Light"]) => "lights",
        "usd.prim_type" => "parts",
        "usd.point_instancer" | "usd.point_instancer_cycle" => "instances",
        "usd.subdivision" => "subdivision",
        "usd.mesh_time_samples" if says(&["time-sampled points"]) => "caches",
        "usd.skel_blend_shape_inbetweens" => "morph-steps",
        "usd.visibility_animation"
        | "usd.xform_animation"
        | "usd.animation_property"
        | "usd.skel_animation" => "animations",
        "usd.reference" | "usd.composition" => "parts",
        c if ["usd.material", "usd.texture"]
            .iter()
            .any(|p| c.starts_with(p)) =>
        {
            "materials"
        }
        _ => return None,
    })
}
