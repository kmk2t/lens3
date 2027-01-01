use miru3d_glb_writer::{Glb, Material, Texture, beside};
use std::collections::HashMap;
use ufbx::{MaterialMap, Mesh, TextureType, WrapMode};

/// What was written so far, so that nothing is written twice
#[derive(Default)]
pub struct Materials {
    /// By the number of the material and the sets of UVs that its images use
    written: HashMap<(u32, Vec<usize>), usize>,
    /// By the number of the file
    images: HashMap<u32, Option<usize>>,
}

impl Materials {
    pub fn write(
        &mut self,
        glb: &mut Glb,
        m: &ufbx::Material,
        mesh: &Mesh,
        skipped: &mut Vec<&'static str>,
    ) -> usize {
        let p = &m.pbr;
        // Without the light of a scene, how much of the color comes back is not worth a map.
        let maps = [&p.base_color, &p.normal_map, &p.emission_color];
        let files = maps.map(|m| file(m, skipped));
        let sets = files.map(|t| t.map_or(0, |t| set(mesh, t)));
        let key = (m.element.typed_id, sets.to_vec());
        if let Some(i) = self.written.get(&key) {
            return *i;
        }
        for (map, name) in [
            (&p.roughness, "roughness-maps"),
            (&p.metalness, "roughness-maps"),
            (&p.ambient_occlusion, "occlusion-maps"),
        ] {
            if file(map, skipped).is_some() {
                skipped.push(name);
            }
        }
        if files[1].is_none() && m.fbx.bump.texture.is_some() {
            skipped.push("bump-maps");
        }
        // The alpha of the color image is shown, one in another image is not.
        let old = [&m.fbx.transparency_color, &m.fbx.transparency_factor];
        let opacity = [&p.opacity, old[0], old[1]]
            .into_iter()
            .find_map(|map| file(map, skipped));
        let same = opacity.zip(files[0]);
        let cutout = same.is_some_and(|(a, b)| a.file_index == b.file_index);
        if opacity.is_some() && !cutout {
            skipped.push("opacity-maps");
        }
        let [map, normal_map, emissive_map] = [0, 1, 2].map(|i| {
            let image = self.image(glb, files[i]?)?;
            Some(placed(image, files[i]?, sets[i]))
        });
        let base = &p.base_color.value_vec4;
        let bright = factor(&p.base_factor, 1.0);
        let color = if map.is_some() {
            [1.0; 3]
        } else if p.base_color.has_value {
            [base.x, base.y, base.z].map(|c| c as f32 * bright)
        } else {
            [0.8; 3]
        };
        let alpha = if opacity.is_some() {
            1.0
        } else if p.opacity.has_value {
            factor(&p.opacity, 1.0)
        } else {
            solid(old)
        };
        let glow = &p.emission_color.value_vec4;
        let light = factor(&p.emission_factor, 1.0);
        let emissive = if emissive_map.is_some() {
            [light; 3]
        } else {
            [glow.x, glow.y, glow.z].map(|c| c as f32 * light)
        };
        let i = glb.material(&Material {
            name: m.element.name.to_string(),
            color: [color[0], color[1], color[2], alpha.clamp(0.0, 1.0)],
            metalness: factor(&p.metalness, 0.0).clamp(0.0, 1.0),
            roughness: factor(&p.roughness, 0.8).clamp(0.0, 1.0),
            emissive: emissive.map(|c| c.clamp(0.0, 1.0)),
            map,
            normal_map,
            emissive_map,
            cutout: cutout.then_some(0.5),
            ..Material::default()
        });
        self.written.insert(key, i);
        i
    }

    fn image(&mut self, glb: &mut Glb, t: &ufbx::Texture) -> Option<usize> {
        *self.images.entry(t.file_index).or_insert_with(|| {
            let near = beside("", &t.relative_filename);
            let name = if near.is_empty() {
                // As the computer that wrote the FBX knew it: only the last part is of use.
                let far = beside("", &t.absolute_filename);
                far.rsplit('/').next().unwrap_or_default().to_owned()
            } else {
                near
            };
            if !t.content.is_empty() {
                let short = name.rsplit('/').next().unwrap_or_default();
                Some(glb.image(short, &t.content))
            } else if !name.is_empty() {
                Some(glb.image_file(&name))
            } else {
                None
            }
        })
    }
}

/// Whether the material has an image for its color
pub fn textured(m: &ufbx::Material) -> bool {
    file(&m.pbr.base_color, &mut vec![]).is_some()
}

/// The alpha of the older materials (Lambert and Phong), which say how much light goes through.
/// Programs do not agree about the two values. What would be invisible is a misunderstanding.
fn solid([color, much]: [&MaterialMap; 2]) -> f32 {
    if !color.has_value && !much.has_value {
        return 1.0;
    }
    let c = &color.value_vec4;
    let color = if color.has_value {
        (c.x + c.y + c.z) as f32 / 3.0
    } else {
        1.0
    };
    let through = color * factor(much, 1.0);
    if through < 0.999 { 1.0 - through } else { 1.0 }
}

fn factor(m: &MaterialMap, or: f32) -> f32 {
    if m.has_value {
        m.value_vec4.x as f32
    } else {
        or
    }
}

/// The image of a map. Of several layers, the lowest one.
fn file<'a>(m: &'a MaterialMap, skipped: &mut Vec<&'static str>) -> Option<&'a ufbx::Texture> {
    let t = m.texture.as_ref().filter(|_| m.texture_enabled)?;
    if t.type_ == TextureType::File {
        return t.has_file.then_some(t);
    }
    if t.file_textures.len() != 1 {
        skipped.push("texture-layers");
    }
    t.file_textures.iter().find(|t| t.has_file).map(|t| &**t)
}

/// The set of UVs that the image is laid on with. Only the first two are written.
fn set(mesh: &Mesh, t: &ufbx::Texture) -> usize {
    let named = mesh.uv_sets.iter().take(2);
    named
        .into_iter()
        .position(|s| *s.name == *t.uv_set)
        .unwrap_or(0)
}

fn placed(image: usize, t: &ufbx::Texture, set: usize) -> Texture {
    let clamp = [t.wrap_u, t.wrap_v].map(|w| w == WrapMode::Clamp);
    let plain = Texture {
        set,
        clamp,
        ..Texture::new(image)
    };
    if !t.has_uv_transform {
        return plain;
    }
    let m = &t.uv_to_texture;
    plain.placed([[m.m00, m.m01, m.m03], [m.m10, m.m11, m.m13]])
}
