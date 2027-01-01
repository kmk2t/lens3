//! Turns captures of real places as Gaussian splats into GLB: PLY, SPLAT and SPZ.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/splats.spz");
//! // `path` is a splat PLY, SPLAT or SPZ file.
//! let done = miru3d_import_splat::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod ply;
mod splat;
mod spz;

use miru3d_glb_writer::{Glb, Node, extension, importer, most};
use miru3d_splats::Splats;

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// The splats of so many take 1 GB of memory, which is what the viewer takes at most.
const MOST: usize = 10_000_000;

fn limit(count: usize) -> Result<(), Failure> {
    let most = most(MOST, 200);
    if count > most {
        return Err(Failure::too_large(format!(
            "there are more than {most} splats"
        )));
    }
    Ok(())
}

/// Takes the memory for `count` splats, so call it only when they are really in the file.
fn room(degree: usize, count: usize) -> Result<Splats, Failure> {
    limit(count)?;
    Ok(Splats::new(degree, count))
}

/// The colors of the spherical harmonics after the first one, for `degree` of them or fewer. Gives
/// the degree that is shown.
fn degree_of(coefficients: usize) -> usize {
    let all = miru3d_splats::COEFFICIENTS;
    all.iter().rposition(|n| *n <= coefficients).unwrap_or(0)
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let mut upside_down = true;
    let (format, splats) = if ply::is(bytes) {
        ("PLY".into(), ply::read(bytes)?)
    } else if spz::is(bytes) || extension(main) == "spz" {
        // The only one that says which way is up
        upside_down = false;
        let (version, splats) = spz::read(bytes)?;
        (format!("SPZ {version}"), splats)
    } else {
        ("SPLAT".into(), splat::read(bytes)?)
    };
    if splats.is_empty() {
        return Err(Failure::empty(format!("the {format} has no splats")));
    }
    let mut glb = Glb::default();
    let mesh = glb.splats(main, splats);
    glb.node(Node {
        name: main.into(),
        // Those who made these formats have Y down and look along Z, as cameras do.
        rotation: if upside_down {
            [1.0, 0.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 0.0, 1.0]
        },
        mesh: Some(mesh),
        ..Node::default()
    });
    Ok(Converted {
        glb: glb.finish(),
        format,
        ..Converted::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_core::gltf;
    use miru3d_core::scene::Scene;

    fn fixture(name: &str) -> Vec<u8> {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/");
        std::fs::read([folder, name].concat()).unwrap()
    }

    fn open(name: &str, bytes: Vec<u8>) -> Result<Converted, Failure> {
        convert(name, &Files::from([(name.to_string(), bytes)]))
    }

    fn scene(glb: Vec<u8>) -> Scene {
        gltf::Loader::new(glb).unwrap().finish().unwrap()
    }

    const FILES: [(&str, &str, usize); 6] = [
        ("splats.ply", "PLY", 3),
        ("splats-packed.ply", "PLY", 3),
        ("splats.splat", "SPLAT", 0),
        ("splats.spz", "SPZ 3", 3),
        ("splats-2.spz", "SPZ 2", 3),
        ("splats-4.spz", "SPZ 4", 3),
    ];

    #[test]
    fn all_formats_give_the_same_as_the_glb() {
        let want = scene(fixture("splats.glb"));
        let (low, high) = want.bounds(&want.pose(None));
        for (name, format, degree) in FILES {
            let made = open(name, fixture(name)).unwrap();
            assert_eq!((&*made.format, made.unit), (format, false), "{name}");
            let own = scene(made.glb);
            assert_eq!((own.splats.len(), own.splats.degree), (7, degree), "{name}");
            let (min, max) = own.bounds(&own.pose(None));
            assert!(min.abs_diff_eq(low, 2e-3), "{name} {min}");
            assert!(max.abs_diff_eq(high, 2e-3), "{name} {max}");
        }
    }

    #[test]
    fn reads_text_and_the_other_order_of_bytes() {
        let names = "x y z f_dc_0 f_dc_1 f_dc_2 opacity scale_0 scale_1 rot_0 rot_1 rot_2 rot_3";
        let names: Vec<String> = names
            .split(' ')
            .map(|n| format!("property float {n}\n"))
            .collect();
        let head = |format: &str| {
            let names = names.concat();
            format!("ply\nformat {format} 1.0\nelement vertex 2\n{names}end_header\n")
        };
        let row = [
            1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 9.0, -3.0, -3.0, 1.0, 0.0, 0.0, 0.0f32,
        ];
        let text = row.map(|v| v.to_string()).join(" ");
        let text = [&*head("ascii"), &text, "\n", &text, "\n"].concat();
        let mut big = head("binary_big_endian").into_bytes();
        for v in [row, row].as_flattened() {
            big.extend(v.to_be_bytes());
        }
        for bytes in [text.into_bytes(), big] {
            let splats = ply::read(&bytes).unwrap();
            assert_eq!(splats.places().collect::<Vec<_>>(), [[1.0, 2.0, 3.0]; 2]);
        }
    }

    #[test]
    fn broken_files_give_a_reason() {
        for (name, ..) in FILES {
            let whole = fixture(name);
            for length in 0..whole.len() {
                let e = open(name, whole[..length].to_vec()).err();
                // A SPLAT that ends between two of them cannot be told from a whole one.
                let fits = name.ends_with(".splat") && length > 0 && length % 32 == 0
                    // Only the checksum of the gzip is gone.
                    || whole.starts_with(&[0x1f, 0x8b]) && length + 8 >= whole.len();
                assert!(e.is_some() || fits, "{name} {length}");
            }
            for i in 0..whole.len() {
                for bits in [0x01, 0x80, 0xff] {
                    let mut bytes = whole.clone();
                    bytes[i] ^= bits;
                    if let Ok(made) = open(name, bytes) {
                        gltf::Loader::new(made.glb).unwrap().finish().ok();
                    }
                }
            }
        }
    }

    #[test]
    fn a_small_file_cannot_ask_for_much_memory() {
        let mut bytes = fixture("splats-4.spz");
        bytes[8..12].copy_from_slice(&9_999_999u32.to_le_bytes());
        let e = open("a.spz", bytes.clone()).err().unwrap();
        assert_eq!(e.code, Code::Broken, "{e}");
        bytes[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let e = open("a.spz", bytes).err().unwrap();
        assert_eq!(e.code, Code::TooLarge, "{e}");
        let e = open("a.splat", vec![]).err().unwrap();
        assert_eq!(e.code, Code::Empty, "{e}");
    }
}
