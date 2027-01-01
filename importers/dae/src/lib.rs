//! Turns COLLADA into GLB, with its bones, weights, morph targets, animations and materials.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.dae");
//! // `path` is a DAE file.
//! let done = miru3d_import_dae::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

use baozi_format_collada::ColladaImporter;
use miru3d_glb_writer::importer;
use miru3d_scene_writer::{Diagnostic, Reader};

importer!(deps, convert);

/// The other files that this one refers to and that [`convert`] needs
pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
    miru3d_scene_writer::deps(ColladaImporter, name, bytes)
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let about = Reader {
        format: format!("COLLADA {}", version(files.get(main)))
            .trim()
            .into(),
        packed: false,
        plain_colors: false,
        skipped: &skipped,
    };
    if let Some(named) = files.get(main).and_then(|b| name_columns(b)) {
        let mut files = files.clone();
        files.insert(main.into(), named);
        return miru3d_scene_writer::convert(ColladaImporter, main, &files, about);
    }
    miru3d_scene_writer::convert(ColladaImporter, main, files, about)
}

/// A column without a name is to be skipped. But 3ds Max and Maya write the weights of morph targets
/// as the only column of a source, without a name. Those get one.
fn name_columns(bytes: &[u8]) -> Option<Vec<u8>> {
    const NAMELESS: &str = r#"<param type="float"/>"#;
    let text = str::from_utf8(bytes).ok()?;
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in text.match_indices(NAMELESS) {
        let before = text[..at].trim_end();
        let after = text[at + NAMELESS.len()..].trim_start();
        let tag = before.rfind('<').map_or("", |i| &before[i..]);
        if tag.starts_with("<accessor ") && after.starts_with("</accessor>") {
            out.push_str(&text[done..at]);
            out.push_str(r#"<param name="WEIGHT" type="float"/>"#);
            done = at + NAMELESS.len();
        }
    }
    (done > 0).then(|| (out + &text[done..]).into_bytes())
}

/// Such as "1.4". There are only this one and 1.5, each with a last number of no interest.
fn version(bytes: Option<&Vec<u8>>) -> String {
    let start = bytes.map_or(&[][..], |b| &b[..b.len().min(4096)]);
    let start = String::from_utf8_lossy(start);
    let root = start.split_once("<COLLADA").map_or("", |(_, r)| r);
    let after = root.split_once("version=").map_or("", |(_, r)| r);
    after.get(1..4).unwrap_or_default().into()
}

fn skipped(d: &Diagnostic) -> Option<&'static str> {
    Some(match d.code {
        c if c.starts_with("collada.animation") => "animations",
        "collada.mesh_element" | "collada.geometry_body" | "collada.polygon_holes" => "parts",
        c if [
            "collada.transparent",
            "collada.texture",
            "collada.image",
            "collada.material",
        ]
        .iter()
        .any(|p| c.starts_with(p)) =>
        {
            "materials"
        }
        _ => return None,
    })
}
