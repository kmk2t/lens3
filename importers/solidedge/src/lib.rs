//! Turns the files of Solid Edge into GLB.

use cadmpeg_codec_solidedge::SolidEdgeCodec;

lens3_cad::glb::importer!(deps, convert);

pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
    lens3_cad::deps(&SolidEdgeCodec, name, bytes)
}

pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let mut done = lens3_cad::convert(&SolidEdgeCodec, "Solid Edge", main, files)?;
    // cadmpeg does not read any color from these files.
    done.skipped.push("face-colors");
    Ok(done)
}
