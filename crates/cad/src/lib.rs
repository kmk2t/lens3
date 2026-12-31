//! What the CAD importers have in common: a model as cadmpeg reads it becomes a GLB. Surfaces are
//! cut into triangles, parts that are used many times share their mesh, and assemblies find their
//! parts in the files next to them.

mod scene;
mod shape;
#[cfg(not(target_arch = "wasm32"))]
mod weight;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;

use cadmpeg_core::CodecError;
use cadmpeg_core::decode::{DecodeDemand, DecodeDepth, NativeDemand};
use cadmpeg_core::parallelism::serially;
use cadmpeg_ir::CadIr;
use cadmpeg_ir::codec::{Codec, DecodeFailure, DecodeOptions};
use cadmpeg_ir::products::Storage;
use lens3_glb_writer::{Code, Converted, Failure, Files, beside};

#[doc(hidden)]
pub use lens3_glb_writer as glb;

/// Makes an importer of one format, with its name for the page.
#[macro_export]
macro_rules! cad_importer {
    ($label:expr, $codec:expr) => {
        $crate::glb::importer!(deps, convert);

        pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
            $crate::deps(&$codec, name, bytes)
        }

        pub fn convert(
            main: &str,
            files: &$crate::glb::Files,
        ) -> Result<$crate::glb::Converted, $crate::glb::Failure> {
            $crate::convert(&$codec, $label, main, files)
        }
    };
}

type Read = BTreeMap<(String, u64), Result<CadIr, Failure>>;

thread_local! {
    /// What `deps` has read already, by name and contents. Reading is most of the work, and
    /// `convert` asks for the same files right after it.
    static READ: RefCell<Read> = const { RefCell::new(BTreeMap::new()) };
}

fn key(name: &str, bytes: &[u8]) -> (String, u64) {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    // What failed within these limits may do well within others.
    #[cfg(not(target_arch = "wasm32"))]
    lens3_glb_writer::limits().hash(&mut hasher);
    (name.into(), hasher.finish())
}

/// The files of the parts that this file places but does not hold
pub fn deps(codec: &dyn Codec, name: &str, bytes: &[u8]) -> Vec<String> {
    let model = read(codec, bytes);
    let found = model.as_ref().map_or(vec![], |ir| outside(name, ir));
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Without this, what was read stays when something fails before `convert` takes it.
        lens3_glb_writer::at_end(|| drop(READ.take()));
        // Only an assembly has more than one of them in memory.
        let more = !found.is_empty() || READ.with_borrow(|all| !all.is_empty());
        if more && let Ok(ir) = &model {
            weight::keep(ir);
        }
    }
    READ.with_borrow_mut(|all| all.insert(key(name, bytes), model));
    found
}

/// `label` is the name of the format for the page.
pub fn convert(
    codec: &dyn Codec,
    label: &str,
    main: &str,
    files: &Files,
) -> Result<Converted, Failure> {
    let mut known = READ.take();
    let mut open = |name: &str, bytes: &[u8]| {
        (known.remove(&key(name, bytes))).unwrap_or_else(|| read(codec, bytes))
    };
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    let model = open(main, bytes)?;
    let mut waiting = outside(main, &model);
    let mut models = BTreeMap::from([(main.to_string(), model)]);
    while let Some(name) = waiting.pop() {
        if models.contains_key(&name) {
            continue;
        }
        if let Some(Ok(ir)) = files.get(&name).map(|bytes| open(&name, bytes)) {
            waiting.extend(outside(&name, &ir));
            models.insert(name, ir);
        }
    }
    let mut done = serially(|| scene::build(main, &models))?;
    done.format = label.into();
    Ok(done)
}

fn outside(name: &str, ir: &CadIr) -> Vec<String> {
    let mut all: Vec<String> = (ir.model.product_definitions.iter())
        .filter_map(|d| match &d.storage {
            Storage::External(document) => document.path.as_ref(),
            _ => None,
        })
        .map(|path| beside(name, path.as_str()))
        .collect();
    all.sort();
    all.dedup();
    all
}

fn read(codec: &dyn Codec, bytes: &[u8]) -> Result<CadIr, Failure> {
    let options = DecodeOptions {
        demand: DecodeDemand::at(DecodeDepth::Geometry).with_native(NativeDemand::None),
        #[cfg(not(target_arch = "wasm32"))]
        policy: weight::policy(),
        ..DecodeOptions::default()
    };
    // There are no threads in the WASM.
    match serially(|| codec.decode(&mut Cursor::new(bytes), &options)) {
        Ok(result) => Ok(result.into_parts().0),
        Err(e) => {
            let code = match &e {
                DecodeFailure::Codec(CodecError::Truncated { .. }) => Code::Truncated,
                DecodeFailure::Codec(CodecError::ResourceLimit(_)) => Code::TooLarge,
                _ => Code::Broken,
            };
            // A part that cannot be read is left out, but not one that the caller has no room for.
            #[cfg(not(target_arch = "wasm32"))]
            if code == Code::TooLarge && weight::limited() {
                lens3_glb_writer::over(&e.to_string());
            }
            Err(Failure::new(code, e.to_string()))
        }
    }
}
