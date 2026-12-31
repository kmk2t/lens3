//! How much memory the models of an assembly take, for callers that set limits.

use cadmpeg_core::decode::{DecodePolicy, ResourceLimits};
use cadmpeg_ir::CadIr;
use lens3_glb_writer::{keep as spend, limits, reading, unpacked};
use std::fmt::{self, Write};

pub fn limited() -> bool {
    let limits = limits();
    limits.memory != u64::MAX || limits.unpacked != u64::MAX
}

/// What cadmpeg allows, and less when the caller does
pub fn policy() -> DecodePolicy {
    let all = ResourceLimits::desktop();
    let unpacked = unpacked(usize::MAX) as u64;
    let memory = reading();
    DecodePolicy {
        limits: ResourceLimits {
            max_decompressed_bytes_total: all.max_decompressed_bytes_total.min(unpacked),
            max_decompressed_bytes_per_expand: all.max_decompressed_bytes_per_expand.min(unpacked),
            max_retained_bytes: all.max_retained_bytes.min(memory),
            // One takes about this much, also a line of a STEP that nothing uses.
            max_entities: all.max_entities.min(memory / 512),
            ..all
        },
    }
}

/// Takes what a model needs from the room that is left. cadmpeg does not tell how much it took, so
/// this is the length of the model as text, which is about as much.
pub fn keep(ir: &CadIr) {
    if limits().memory == u64::MAX {
        return;
    }
    let mut length = Length(0, reading());
    // It stops as soon as nothing is left.
    let _ = write!(length, "{ir:?}");
    spend(length.0);
}

struct Length(u64, u64);

impl Write for Length {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 += text.len() as u64;
        if self.0 > self.1 {
            Err(fmt::Error)
        } else {
            Ok(())
        }
    }
}
