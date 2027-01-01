use baozi_core::{
    AlphaMode, ImageData, ImageId, MaterialId, Scene, TextureAddressMode, TextureBinding,
    TextureChannel, TextureChannelSwizzle, TextureRole, TextureTransform,
};
use miru3d_glb_writer::{Glb, Material, Texture, beside};
use std::collections::HashMap;

/// What was written so far, so that nothing is written twice
#[derive(Default)]
pub struct Materials {
    /// Also by the colors of the vertices: none, solid, or partly clear
    written: HashMap<(Option<usize>, Option<bool>), usize>,
    images: HashMap<usize, Option<usize>>,
}

impl Materials {
    /// `colored` says that the vertices have colors, and whether some of them are clear.
    pub fn write(
        &mut self,
        glb: &mut Glb,
        scene: &Scene,
        id: Option<MaterialId>,
        colored: Option<bool>,
        skipped: &mut Vec<&'static str>,
    ) -> usize {
        let key = (id.map(|m| m.index()), colored);
        if let Some(i) = self.written.get(&key) {
            return *i;
        }
        let mut out = match id.and_then(|m| scene.material(m)) {
            Some(m) => self.read(glb, scene, m, skipped),
            None => Material {
                color: [1.0; 4],
                ..Material::default()
            },
        };
        out.blend |= colored == Some(true);
        let i = glb.material(&out);
        self.written.insert(key, i);
        i
    }

    /// Whether the material has an image for its color
    pub fn textured(&self, scene: &Scene, m: MaterialId) -> bool {
        scene.material(m).is_some_and(|m| color(m).is_some())
    }

    fn read(
        &mut self,
        glb: &mut Glb,
        scene: &Scene,
        m: &baozi_core::Material,
        skipped: &mut Vec<&'static str>,
    ) -> Material {
        let map = color(m).and_then(|b| self.texture(glb, scene, b, skipped));
        let normal = m.binding(TextureRole::Normal);
        let normal_map = normal.and_then(|b| self.texture(glb, scene, b, skipped));
        let emissive = m.binding(TextureRole::Emissive);
        let emissive_map = emissive.and_then(|b| self.texture(glb, scene, b, skipped));

        let packed = packed(scene, m, skipped);
        let metal_rough_map = packed.and_then(|b| self.texture(glb, scene, b, skipped));
        // glTF has it in red.
        let occlusion = m.binding(TextureRole::Occlusion);
        let red = occlusion.filter(|b| channel(b) == Some(TextureChannel::Red));
        if occlusion.is_some() && red.is_none() {
            skipped.push("occlusion-maps");
        }
        let occlusion_map = red.and_then(|b| self.texture(glb, scene, b, skipped));

        let base = m.pbr_metallic_roughness;
        let old = m.legacy;
        let gloss = m.pbr_specular_glossiness;
        let [r, g, b, a] = (base.map(|p| p.base_color))
            .or(gloss.map(|p| p.diffuse))
            .or(old.map(|l| [l.diffuse[0], l.diffuse[1], l.diffuse[2], l.opacity]))
            .unwrap_or([0.8, 0.8, 0.8, 1.0]);
        // Next to an image, black only means that there is no other color.
        let rgb = if map.is_some() && [r, g, b] == [0.0; 3] {
            [1.0; 3]
        } else {
            [r, g, b]
        };
        // The alpha of the color image is shown, one in another image is not.
        let opacity = m.binding(TextureRole::Opacity);
        let own = opacity.is_none_or(|o| {
            let same = color(m).is_some_and(|c| image(scene, c) == image(scene, o));
            same && channel(o) == Some(TextureChannel::Alpha)
        });
        if !own {
            skipped.push("opacity-maps");
        }
        let (alpha, cutout, blend) = match m.alpha_mode {
            _ if !own => (1.0, None, false),
            AlphaMode::Opaque => (1.0, None, false),
            AlphaMode::Mask { cutoff } if map.is_some() || a >= cutoff => {
                (1.0, Some(cutoff), false)
            }
            _ => (a, None, true),
        };
        let glow = if emissive_map.is_some() && m.emissive == [0.0; 3] {
            [1.0; 3]
        } else {
            m.emissive
        };
        // A map takes the place of the number, unless that one says more.
        let factor = |value: Option<f32>, role: TextureRole, or: f32| match value {
            Some(v) if v > 0.0 => v,
            _ if metal_rough_map.is_some() && binds(m, role) => 1.0,
            Some(v) => v,
            None => or,
        };
        Material {
            name: m.name.clone().unwrap_or_default(),
            color: [rgb[0], rgb[1], rgb[2], alpha].map(|c| c.clamp(0.0, 1.0)),
            metalness: factor(base.map(|p| p.metallic), TextureRole::Metallic, 0.0).clamp(0.0, 1.0),
            roughness: factor(base.map(|p| p.roughness), TextureRole::Roughness, 0.8)
                .clamp(0.0, 1.0),
            emissive: glow.map(|c| (c * m.emissive_strength).clamp(0.0, 1.0)),
            map,
            normal_map,
            emissive_map,
            metal_rough_map,
            occlusion_map,
            cutout,
            blend,
        }
    }

    fn texture(
        &mut self,
        glb: &mut Glb,
        scene: &Scene,
        b: &TextureBinding,
        skipped: &mut Vec<&'static str>,
    ) -> Option<Texture> {
        let t = scene.texture(b.texture)?;
        let id = t.image;
        let image = *self
            .images
            .entry(id.index())
            .or_insert_with(|| write_image(glb, scene, id));
        let Some(image) = image else {
            skipped.push("images");
            return None;
        };
        let ends = |mode| {
            use TextureAddressMode::*;
            matches!(mode, ClampToEdge | ClampToBorder | Decal)
        };
        let sampler = t.sampler.and_then(|s| scene.sampler(s));
        let out = Texture {
            // A third set of UVs is not written.
            set: if b.uv_set < 2 { b.uv_set as usize } else { 0 },
            clamp: sampler.map_or([false; 2], |s| [ends(s.address_u), ends(s.address_v)]),
            ..Texture::new(image)
        };
        if b.transform == TextureTransform::IDENTITY {
            return Some(out);
        }
        let ([[a, b_], [c, d]], [x, y]) = b.transform.to_affine2d();
        Some(out.placed([[a, b_, x], [c, d, y]]))
    }
}

fn write_image(glb: &mut Glb, scene: &Scene, id: ImageId) -> Option<usize> {
    let image = scene.image(id)?;
    match &image.data {
        ImageData::Encoded { bytes, uri, .. } => {
            let name = image.name.as_deref().or(uri.as_deref()).unwrap_or_default();
            // Inside a package it goes as "model.usdz[textures/wood.png]".
            let short = name.rsplit('/').next().unwrap_or_default();
            Some(glb.image(short.trim_end_matches(']'), bytes))
        }
        ImageData::External { uri, .. } => {
            let name = beside("", uri);
            (!name.is_empty()).then(|| glb.image_file(&name))
        }
        _ => None,
    }
}

fn color(m: &baozi_core::Material) -> Option<&TextureBinding> {
    m.binding(TextureRole::BaseColor)
        .or_else(|| m.binding(TextureRole::Diffuse))
}

/// The image with the roughness in green and the metalness in blue, as glTF has them. One that has
/// only one of the two will do if the number of the other is 0.
fn packed<'a>(
    scene: &Scene,
    m: &'a baozi_core::Material,
    skipped: &mut Vec<&'static str>,
) -> Option<&'a TextureBinding> {
    if let Some(b) = m.binding(TextureRole::MetallicRoughness) {
        if b.swizzle == TextureChannelSwizzle::BLUE_GREEN {
            return Some(b);
        }
        skipped.push("roughness-maps");
        return None;
    }
    let rough = m.binding(TextureRole::Roughness);
    let metal = m.binding(TextureRole::Metallic);
    let green = rough.is_none_or(|b| channel(b) == Some(TextureChannel::Green));
    let blue = metal.is_none_or(|b| channel(b) == Some(TextureChannel::Blue));
    let base = m.pbr_metallic_roughness;
    let fits = match (rough, metal) {
        (None, None) => return None,
        (Some(r), Some(m)) => image(scene, r) == image(scene, m),
        (Some(_), None) => base.is_none_or(|p| p.metallic == 0.0),
        (None, Some(_)) => false,
    };
    if fits && green && blue {
        return rough;
    }
    skipped.push("roughness-maps");
    None
}

fn binds(m: &baozi_core::Material, role: TextureRole) -> bool {
    m.binding(role).is_some() || m.binding(TextureRole::MetallicRoughness).is_some()
}

fn image(scene: &Scene, b: &TextureBinding) -> Option<ImageId> {
    scene.texture(b.texture).map(|t| t.image)
}

fn channel(b: &TextureBinding) -> Option<TextureChannel> {
    match b.swizzle {
        TextureChannelSwizzle::One([c]) => Some(c),
        _ => None,
    }
}
