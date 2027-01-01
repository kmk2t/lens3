//! Turns 3MF into GLB: the objects, put together and placed as they are printed, with their colors
//! and images.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.3mf");
//! // `path` is a 3MF file.
//! let done = miru3d_import_3mf::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

use baozi_format_3mf::ThreeMfImporter;
use miru3d_glb_writer::importer;
use miru3d_scene_writer::{Diagnostic, Reader};

importer!(deps, convert);

/// Everything is in the package.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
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
