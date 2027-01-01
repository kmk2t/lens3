//! Turns PCD and XYZ, which hold nothing but points, into GLB.

mod lzf;
mod pcd;
mod xyz;

use miru3d_glb_writer::{
    Glb, Material, Node, Primitive, Shape, extension, importer, most, to_linear,
};

importer!(deps, convert);

/// Everything is in the file.
pub fn deps(_name: &str, _bytes: &[u8]) -> Vec<String> {
    vec![]
}

/// In memory a point takes far more than in most files.
const MOST: usize = 30_000_000;

/// Places further away than this lose detail as numbers of 32 bits, such as those of a survey, which
/// counts meters from the equator.
const FAR: f64 = 10_000.0;

#[derive(Clone, Copy, Default)]
pub struct Point {
    pub place: [f64; 3],
    pub normal: [f32; 3],
    /// sRGB, from 0 to 1
    pub color: [f32; 3],
}

#[derive(Default)]
pub struct Cloud {
    /// What was taken from all places, when the first one was far away
    origin: Option<[f64; 3]>,
    positions: Vec<f32>,
    normals: Vec<f32>,
    colors: Vec<f32>,
    pub has_normals: bool,
    pub has_colors: bool,
    /// How strong the light came back, which is not shown
    pub has_intensity: bool,
}

impl Cloud {
    /// Places that are not numbers stand for a point that was not measured.
    fn add(&mut self, p: &Point) -> Result<(), Failure> {
        if !p.place.iter().all(|v| v.is_finite()) {
            return Ok(());
        }
        let most = most(MOST, 100);
        if self.positions.len() / 3 == most {
            return Err(Failure::too_large(format!(
                "there are more than {most} points"
            )));
        }
        let origin = *self.origin.get_or_insert_with(|| {
            let far = p.place.iter().any(|v| v.abs() > FAR);
            if far {
                p.place.map(f64::round)
            } else {
                [0.0; 3]
            }
        });
        let place = p.place.iter().zip(origin).map(|(v, o)| (v - o) as f32);
        self.positions.extend(place);
        if self.has_normals {
            self.normals.extend(p.normal);
        }
        if self.has_colors {
            self.colors.extend(p.color.map(to_linear));
            self.colors.push(1.0);
        }
        Ok(())
    }
}

pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let (format, cloud) = if pcd::is(bytes) || extension(main) == "pcd" {
        ("PCD", pcd::read(bytes)?)
    } else {
        ("XYZ", xyz::read(bytes)?)
    };
    if cloud.positions.is_empty() {
        return Err(Failure::empty(format!("the {format} has no points")));
    }
    let mut glb = Glb::default();
    let material = if cloud.has_colors {
        glb.material(&Material {
            color: [1.0; 4],
            ..Material::default()
        })
    } else {
        glb.plain()
    };
    let points = Primitive {
        shape: Shape::Points,
        positions: &cloud.positions,
        normals: &cloud.normals,
        colors: &cloud.colors,
        material: Some(material),
        ..Primitive::default()
    };
    let mesh = glb.mesh(main, &[points], &[]);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    glb.node(Node {
        name: main.into(),
        // Neither format says it, but what scans a place has Z up.
        rotation: [-half, 0.0, 0.0, half],
        mesh: Some(mesh),
        ..Node::default()
    });
    Ok(Converted {
        glb: glb.finish(),
        format: format.into(),
        skipped: cloud
            .has_intensity
            .then_some("intensity")
            .into_iter()
            .collect(),
        ..Converted::default()
    })
}
