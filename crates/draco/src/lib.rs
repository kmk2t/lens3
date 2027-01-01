//! Decodes KHR_draco_mesh_compression. A module of its own, which is only loaded for models that need it.

use draco_core::{DecodeLimits, MeshDecoder};
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[global_allocator]
static MEMORY: miru3d_memory::Memory = miru3d_memory::Memory::new();

#[wasm_bindgen]
pub struct Decoded {
    points: usize,
    indices: Vec<u32>,
    values: Vec<f32>,
}

#[wasm_bindgen]
impl Decoded {
    #[wasm_bindgen(getter)]
    pub fn points(&self) -> usize {
        self.points
    }
    pub fn take_indices(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.indices)
    }
    /// The attributes one after another. Integers are not normalized.
    pub fn take_values(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.values)
    }
}

/// `attributes` is [id, numbers per vertex] of every attribute that is wanted.
#[wasm_bindgen]
pub fn decode(data: &[u8], attributes: &[u32]) -> Result<Decoded, String> {
    let mut limits = DecodeLimits::default();
    limits.max_decoded_bytes = 1 << 30;
    let mesh = MeshDecoder::new()
        .decode_bytes(data, limits)
        .map_err(|e| e.to_string())?;
    let points = mesh.num_points();
    let mut values = vec![];
    for &[id, parts] in attributes.as_chunks::<2>().0 {
        let a = mesh
            .attribute_by_unique_id(id)
            .ok_or("an attribute is missing")?;
        let read = a.read_f32s(points, parts as usize);
        if read.len() != points * parts as usize {
            return Err("an attribute cannot be read".into());
        }
        values.extend(read);
    }
    Ok(Decoded {
        points,
        indices: mesh.faces().iter().flatten().map(|p| p.0).collect(),
        values,
    })
}
