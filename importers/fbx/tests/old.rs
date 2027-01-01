//! An FBX as the older programs write it: Phong materials, and a mesh with a transform of its own
//! that three nodes share.

use miru3d_core::scene::Scene;
use miru3d_import_fbx::convert;

const HEAD: &str = r#"; FBX 7.4.0 project file
FBXHeaderExtension:  {
	FBXHeaderVersion: 1003
	FBXVersion: 7400
}
Objects:  {
	Geometry: 10, "Geometry::Shape", "Mesh" {
		Vertices: *9 { a: 0,0,0,100,0,0,0,100,0 }
		PolygonVertexIndex: *3 { a: 0,1,-3 }
		LayerElementMaterial: 0 {
			MappingInformationType: "AllSame"
			ReferenceInformationType: "IndexToDirect"
			Materials: *1 { a: 0 }
		}
		Layer: 0 {
			LayerElement:  {
				Type: "LayerElementMaterial"
				TypedIndex: 0
			}
		}
	}
"#;

fn model(id: u32, visible: u8) -> String {
    format!(
        r#"	Model: {id}, "Model::Part{id}", "Mesh" {{
		Properties70:  {{
			P: "GeometricTranslation", "Vector3D", "Vector", "",0,0,50
			P: "Visibility", "Visibility", "", "A",{visible}
		}}
	}}
"#
    )
}

fn material(id: u32, color: &str, through: &str, factor: f32) -> String {
    format!(
        r#"	Material: {id}, "Material::Paint{id}", "" {{
		ShadingModel: "phong"
		Properties70:  {{
			P: "DiffuseColor", "Color", "", "A",{color}
			P: "TransparentColor", "Color", "", "A",{through}
			P: "TransparencyFactor", "Number", "", "A",{factor}
		}}
	}}
"#
    )
}

fn scene() -> (Scene, Vec<&'static str>) {
    let mut text = HEAD.to_owned();
    text += &(model(20, 1) + &model(21, 1) + &model(22, 0));
    text += &material(30, "1,0,0", "1,1,1", 0.25);
    text += &material(31, "0,1,0", "0,0,0", 1.0);
    text += "}\nConnections:  {\n";
    for (from, to) in [
        (20, 0),
        (21, 0),
        (22, 0),
        (10, 20),
        (10, 21),
        (10, 22),
        (30, 20),
        (31, 21),
        (30, 22),
    ] {
        text += &format!("\tC: \"OO\",{from},{to}\n");
    }
    text += "}\n";
    let files = [("a.fbx".to_owned(), text.into_bytes())].into();
    let done = convert("a.fbx", &files).unwrap();
    let loader = miru3d_core::gltf::Loader::new(done.glb).unwrap();
    (loader.finish().unwrap(), done.skipped)
}

#[test]
fn every_node_has_its_own_material_and_can_be_hidden() {
    let (scene, skipped) = scene();
    assert_eq!(skipped, ["hidden"]);
    let mut colors: Vec<_> = scene.materials.iter().map(|m| m.color).collect();
    colors.sort_by(|a, b| b[0].total_cmp(&a[0]));
    assert_eq!(
        colors,
        [[1.0, 0.0, 0.0, 0.75], [0.0, 1.0, 0.0, 1.0]],
        "the alpha of Phong"
    );
    let bounds = scene.bounds(&scene.pose(None));
    assert_eq!(bounds.0.z, 0.5, "the transform of the shape, in meters");
}
