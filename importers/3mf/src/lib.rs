//! Turns 3MF into GLB: the objects, put together and placed as they are printed, with their colors
//! and images.

use baozi_format_3mf::ThreeMfImporter;
use miru3d_glb_writer::importer;
use miru3d_scene_writer::{Diagnostic, Reader};

importer!(deps, convert);

/// Everything is in the package.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let about = Reader {
        format: "3MF".into(),
        packed: true,
        plain_colors: false,
        skipped: &skipped,
    };
    miru3d_scene_writer::convert(ThreeMfImporter, main, files, about)
}

fn skipped(d: &Diagnostic) -> Option<&'static str> {
    (d.code == "3mf.unsupported_property").then_some("materials")
}
