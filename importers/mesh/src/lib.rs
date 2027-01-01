//! Turns the simple formats, which have surfaces and points but no bones, into GLB: OBJ with its
//! MTL, STL and PLY.
//!
//! [`convert_file`] converts a file and what it refers to. [`convert_with`] takes the files from
//! anywhere else, and for files from others there are [`convert_file_within`] and
//! [`convert_within`], with [`Limits`].
//!
//! ```
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/tube.obj");
//! // `path` is an OBJ, STL or PLY file.
//! let done = miru3d_import_mesh::convert_file(path)?;
//! assert!(done.glb.starts_with(b"glTF"));
//! println!("{}: {} bytes of GLB", done.format, done.glb.len());
//! # Ok(())
//! # }
//! ```
#![warn(missing_docs)]

mod obj;
mod ply;
mod stl;

use miru3d_glb_writer::{extension, importer};

importer!(deps, convert);

/// Images are not among them. The viewer looks for those by itself.
pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
    match extension(name).as_str() {
        "obj" => obj::deps(bytes),
        _ => vec![],
    }
}

/// Turns the model `main` into a GLB. `files` has it and what [`deps`] named, by their names.
pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let name = main.rsplit('/').next().unwrap_or(main);
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    let mut out = if ply::is(bytes) {
        ply::convert(name, bytes)
    } else if extension(main) == "obj" {
        obj::convert(name, bytes, files)
    } else {
        stl::convert(name, bytes)
    }?;
    out.skipped.sort_unstable();
    out.skipped.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_core::scene::Scene;

    const OBJ: &str = "mtllib mat/box 1.mtl\no quad\nv 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\n\
        vt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\nusemtl paint\nf 1/1 2/2 3/3 4/4\n";
    const MTL: &str = "newmtl paint\nKd 1 0 0\nmap_Kd -s 2 2 2 paint 1.png\n";
    const PLY: &str = "ply\nformat ascii 1.0\ncomment caf\u{e9}\nelement vertex 4\n\
        property float x\nproperty float y\nproperty float z\n\
        property uchar red\nproperty uchar green\nproperty uchar blue\n\
        element face 1\nproperty list uchar int vertex_indices\nend_header\n\
        0 0 0 255 0 0\n2 0 0 0 255 0\n2 1 0 0 0 255\n0 1 0 255 255 255\n4 0 1 2 3\n";

    fn one(name: &str, bytes: &[u8]) -> Result<Converted, Failure> {
        convert(name, &Files::from([(name.into(), bytes.to_vec())]))
    }

    fn obj(text: &str, mtl: &str) -> Result<Converted, Failure> {
        let files = [("a.obj", text), ("mat/box 1.mtl", mtl)];
        let files = files.map(|(n, t)| (n.to_owned(), t.as_bytes().to_vec()));
        convert("a.obj", &Files::from(files))
    }

    fn read(done: Converted) -> Scene {
        let loader = miru3d_core::gltf::Loader::new(done.glb).unwrap();
        loader.finish().unwrap()
    }

    fn code(done: Result<Converted, Failure>) -> Code {
        done.unwrap_err().code
    }

    fn stl(corners: &[[f32; 3]]) -> Vec<u8> {
        let mut out = b"solid, although it is not text".to_vec();
        out.resize(80, b' ');
        out.extend((corners.len() as u32 / 3).to_le_bytes());
        for t in corners.chunks(3) {
            out.extend([0; 12]);
            out.extend(t.iter().flatten().flat_map(|v| v.to_le_bytes()));
            out.extend([0; 2]);
        }
        out
    }

    #[test]
    fn an_obj_names_its_mtl_and_the_glb_names_the_image() {
        assert_eq!(deps("a.obj", OBJ.as_bytes()), ["mat/box 1.mtl"]);
        assert!(deps("mat/box 1.mtl", MTL.as_bytes()).is_empty());
        let done = obj(OBJ, MTL).unwrap();
        assert!(done.skipped.is_empty());
        let text = String::from_utf8_lossy(&done.glb).into_owned();
        assert!(text.contains(r#""uri":"mat/paint%201.png""#), "{text}");
    }

    #[test]
    fn a_quad_of_an_obj_is_two_triangles() {
        let scene = read(obj(OBJ, "newmtl paint\nKd 1 0\nPr 0.5\n").unwrap());
        let geometry = &scene.primitives[0].geometry;
        assert_eq!(geometry.indices.len(), 6);
        assert_eq!(geometry.uvs[1], 1.0, "V is turned over");
        assert_eq!(scene.materials.len(), 1);
        assert_eq!(scene.materials[0].color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn an_obj_from_other_programs() {
        // Colors on some vertices, a line that goes on, no UTF-8, and an MTL that is not there
        let text = b"# caf\xe9\nmtllib no.mtl\nv 0 0 0 1 0 0\nv 1 0 0\nv 1 1 0\nusemtl x\nf 1 \\\n2 3\nl 1 2\n";
        let done = one("a.obj", text).unwrap();
        assert_eq!(done.skipped, ["lines"]);
        assert_eq!(read(done).primitives[0].geometry.indices.len(), 3);
    }

    #[test]
    fn an_obj_with_and_without_uvs() {
        let mixed = OBJ.replace("f 1/1 2/2 3/3 4/4", "f 1/1 2/2 3/3\nf 1 3 4");
        let scene = read(obj(&mixed, MTL).unwrap());
        let uvs = scene.primitives.iter().map(|p| p.geometry.uvs.len());
        assert_eq!(uvs.collect::<Vec<_>>(), [6, 0]);
        assert_eq!(scene.materials.len(), 1, "the material goes on");
    }

    #[test]
    fn an_obj_with_rare_lines() {
        let text = "# C:\\art\\\nv 0 0 0 1 0 0 1\nv 1 0 0 1 0 0 1\nv 1 1 0 1 0 0 1\nvt 0.5\n\
            usemtl\nf 1/1 2/1 3/1\n";
        let scene = read(one("a.obj", text.as_bytes()).unwrap());
        assert_eq!(scene.primitives[0].geometry.indices.len(), 3);
        assert_eq!(scene.materials[0].color, [1.0; 4], "not a tint on gray");
        // In 32 bits, three times this number is a small one.
        let far = "v 0 0 0\nv 1 0 0\nv 1 1 0\nvn 0 0 1\nf 1//1431655766 2//1 3//1\n";
        assert_eq!(code(one("a.obj", far.as_bytes())), Code::Broken);
    }

    #[test]
    fn stl_as_text_and_as_numbers() {
        let corners = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 3.0]];
        let text = "SOLID\n facet normal nan nan nan\n outer loop\n vertex 0 0 0\n vertex 1 0 0\n \
            vertex 0 0 3\n endloop\n endfacet\nendsolid\n";
        for bytes in [stl(&corners), text.as_bytes().to_vec()] {
            let done = one("a.stl", &bytes).unwrap();
            assert!(!done.unit);
            let scene = read(done);
            let bounds = scene.bounds(&scene.pose(None));
            assert_eq!(bounds.1.to_array(), [1.0, 3.0, 0.0], "Z is up in STL");
        }
        let half = &text[..text.len() / 2];
        assert_eq!(code(one("a.stl", half.as_bytes())), Code::Truncated);
        assert_eq!(code(one("a.stl", &stl(&corners)[..100])), Code::Truncated);
        assert_eq!(code(one("a.stl", &stl(&[]))), Code::Empty);
    }

    #[test]
    fn ply_with_faces_and_with_points() {
        let scene = read(one("a.ply", PLY.as_bytes()).unwrap());
        assert_eq!(scene.primitives[0].geometry.indices.len(), 6);
        let cloud = PLY
            .replace(
                "element face 1\nproperty list uchar int vertex_indices\n",
                "",
            )
            .replace("4 0 1 2 3\n", "")
            .replace("\n2 0 0", "\nnan nan nan");
        let scene = read(one("a.ply", cloud.as_bytes()).unwrap());
        let bounds = scene.bounds(&scene.pose(None));
        assert_eq!(bounds.1.to_array(), [2.0, 1.0, 0.0]);
        assert_eq!(scene.primitives[0].geometry.positions.len(), 9, "no nan");
        let lost = PLY.replace("4 0 1 2 3", "4 0 1 2 9");
        assert_eq!(code(one("a.ply", lost.as_bytes())), Code::Broken);
        let many = PLY.replace("vertex 4", "vertex 4000000000");
        assert_eq!(code(one("a.ply", many.as_bytes())), Code::Truncated);
    }

    #[test]
    fn strips_of_a_ply_are_turned_over_in_turn() {
        let strips = PLY
            .replace("element face", "element tristrips")
            .replace("4 0 1 2 3", "8 0 1 3 2 -1 0 1 2");
        let scene = read(one("a.ply", strips.as_bytes()).unwrap());
        let indices = &scene.primitives[0].geometry.indices;
        assert_eq!(indices[..], [0, 1, 3, 3, 1, 2, 0, 1, 2]);
    }
}
