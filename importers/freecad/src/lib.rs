//! Turns the files of FreeCAD and the shapes of Open CASCADE (BREP) into GLB.

use std::borrow::Cow;

use cadmpeg_codec_freecad::FcstdCodec;

lens3_cad::glb::importer!(deps, convert);

pub fn deps(name: &str, bytes: &[u8]) -> Vec<String> {
    lens3_cad::deps(&FcstdCodec, name, &document(bytes))
}

pub fn convert(main: &str, files: &Files) -> Result<Converted, Failure> {
    let bytes = files
        .get(main)
        .ok_or_else(|| Failure::read("the model is missing"))?;
    match document(bytes) {
        Cow::Borrowed(_) => lens3_cad::convert(&FcstdCodec, "FreeCAD", main, files),
        Cow::Owned(bytes) => {
            let files = Files::from([(main.to_string(), bytes)]);
            lens3_cad::convert(&FcstdCodec, "BREP", main, &files)
        }
    }
}

const DOCUMENT: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Document SchemaVersion="4" FileVersion="1">
<Objects Count="1"><Object type="Part::Feature" name="Shape" id="1"/></Objects>
<ObjectData Count="1"><Object name="Shape"><Properties Count="1">
<Property name="Shape" type="Part::PropertyPartShape"><Part file="NAME"/></Property>
</Properties></Object></ObjectData>
</Document>"#;

/// cadmpeg reads a BREP only as a part of a FreeCAD document, which is a ZIP. So a bare one is
/// put into a document that has nothing else.
fn document(bytes: &[u8]) -> Cow<'_, [u8]> {
    if bytes.starts_with(b"PK") {
        return Cow::Borrowed(bytes);
    }
    let start = &bytes[..bytes.len().min(64)];
    let binary = start.windows(12).any(|w| w == b"Open CASCADE");
    let name = if binary { "Shape.bin" } else { "Shape.brp" };
    let text = DOCUMENT.replace("NAME", name);
    Cow::Owned(zip(&[("Document.xml", text.as_bytes()), (name, bytes)]))
}

/// A ZIP without compression
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut directory) = (vec![], vec![]);
    for (name, data) in entries {
        let at = out.len() as u32;
        let mut about = vec![20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        about.extend(crc32(data).to_le_bytes());
        about.extend((data.len() as u32).to_le_bytes());
        about.extend((data.len() as u32).to_le_bytes());
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0, 0]);
        out.extend(b"PK\x03\x04");
        out.extend(&about);
        out.extend(name.as_bytes());
        out.extend(*data);
        directory.extend(b"PK\x01\x02\x14\0");
        directory.extend(&about);
        directory.extend([0; 10]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, count) = (out.len() as u32, entries.len() as u16);
    out.extend(&directory);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend((directory.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| {
            (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
        })
    })
}
