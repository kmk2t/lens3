//! Compiles the Rust examples of the README files as doctests, so that they cannot fall behind the
//! code. `build.rs` takes them out.

#[cfg(doctest)]
#[doc = include_str!(concat!(env!("OUT_DIR"), "/readme.md"))]
pub struct Readme;
