//! Formats of text, which may be packed as a zip or with gzip, and XML.

use miniz_oxide::inflate::{TINFLStatus, decompress_to_vec_with_limit};
use miru3d_glb_writer::{Bytes, Failure, charge, extension, most, room, unpacked};
use roxmltree::{Document, Error, ParsingOptions};
use std::borrow::Cow;

/// How large a file may become, in bytes. What a small file unpacks to can take all memory.
const MOST: usize = 1 << 30;
/// How many elements and texts an XML may have. In memory they are larger than in the file.
const NODES: usize = 30_000_000;
/// How many bytes one of them takes, or an attribute. Room for all is made before they are read.
const NODE: usize = 80;

/// The text of the file. In a zip, it is that of the first file with one of the `extensions`.
pub fn text<'a>(bytes: &'a [u8], extensions: &[&str]) -> Result<Cow<'a, str>, Failure> {
    let bytes = if bytes.starts_with(b"PK\x03\x04") {
        Cow::from(unzip(bytes, extensions)?)
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        Cow::from(gunzip(bytes)?)
    } else {
        Cow::from(bytes)
    };
    let wide = |of: fn([u8; 2]) -> u16| {
        room(bytes.len(), 4)?;
        let units: Vec<u16> = bytes[2..].as_chunks().0.iter().map(|c| of(*c)).collect();
        Ok(String::from_utf16_lossy(&units).into())
    };
    if bytes.starts_with(&[0xff, 0xfe]) {
        return wide(u16::from_le_bytes);
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        return wide(u16::from_be_bytes);
    }
    // Names may be in some other encoding. Everything that counts is ASCII.
    let text = match bytes {
        Cow::Borrowed(b) => String::from_utf8_lossy(b),
        Cow::Owned(b) => match String::from_utf8(b) {
            Ok(text) => text.into(),
            Err(e) => {
                // A letter that is none becomes three bytes.
                room(e.as_bytes().len(), 4)?;
                String::from_utf8_lossy(e.as_bytes()).into_owned().into()
            }
        },
    };
    if let Cow::Owned(t) = &text {
        charge(t.len())?;
    }
    Ok(match text {
        Cow::Borrowed(t) => t.strip_prefix('\u{feff}').unwrap_or(t).into(),
        Cow::Owned(t) if t.starts_with('\u{feff}') => t[3..].to_owned().into(),
        owned => owned,
    })
}

pub fn xml(text: &str) -> Result<Document<'_>, Failure> {
    let marks = text.bytes().filter(|b| matches!(b, b'<' | b'='));
    let marks = marks.count();
    room(marks, NODE)?;
    // Half of the marks are ends, and take nothing.
    charge(marks.saturating_mul(NODE / 2))?;
    let options = ParsingOptions {
        // Many files name one. It is not loaded.
        allow_dtd: true,
        nodes_limit: most(NODES, NODE) as u32,
        ..ParsingOptions::default()
    };
    Document::parse_with_options(text, options).map_err(|e| match e {
        Error::NodesLimitReached => Failure::too_large("the XML has too many elements"),
        Error::UnexpectedEndOfStream | Error::UnclosedRootNode | Error::NoRootNode => {
            Failure::truncated(e.to_string())
        }
        e => Failure::broken(e.to_string()),
    })
}

fn inflate(packed: &[u8]) -> Result<Vec<u8>, Failure> {
    decompress_to_vec_with_limit(packed, unpacked(most(MOST, 1))).map_err(|e| match e.status {
        TINFLStatus::HasMoreOutput => Failure::too_large("the file unpacks to too much"),
        TINFLStatus::FailedCannotMakeProgress | TINFLStatus::NeedsMoreInput => {
            Failure::truncated("what is packed in the file ends too early")
        }
        _ => Failure::broken("the file cannot be unpacked"),
    })
}

/// What is packed with gzip
pub fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    let mut b = Bytes::new(bytes);
    let head = b.take(10)?;
    let flags = head[3];
    if flags & 4 != 0 {
        let extra = b.u16()?;
        b.take(extra.into())?;
    }
    // The name of the file, and a comment
    for flag in [8, 16] {
        while flags & flag != 0 && b.u8()? != 0 {}
    }
    if flags & 2 != 0 {
        b.u16()?;
    }
    inflate(b.take(b.left())?)
}

fn unzip(bytes: &[u8], extensions: &[&str]) -> Result<Vec<u8>, Failure> {
    // The list of the files is at the end, and before a comment. Only it has the sizes for sure.
    let end = bytes.windows(4).rposition(|w| w == b"PK\x05\x06");
    let end = end.ok_or_else(|| Failure::truncated("the zip has no end"))?;
    let mut b = Bytes::new(&bytes[end..]);
    b.take(10)?;
    let count = b.u16()?;
    b.u32()?;
    let start = b.u32()? as usize;
    let mut list = Bytes::new(bytes);
    list.take(start)?;
    for _ in 0..count {
        if list.u32()? != 0x0201_4b50 {
            return Err(Failure::broken(
                "the list of files in the zip cannot be read",
            ));
        }
        list.take(6)?;
        let method = list.u16()?;
        list.take(8)?;
        let size = list.u32()? as usize;
        list.u32()?;
        let [name, extra, comment] = [list.u16()?, list.u16()?, list.u16()?];
        list.take(8)?;
        let at = list.u32()? as usize;
        let name = String::from_utf8_lossy(list.take(name.into())?).into_owned();
        list.take(usize::from(extra) + usize::from(comment))?;
        if !extensions.contains(&&extension(&name)[..]) {
            continue;
        }
        let mut file = Bytes::new(bytes);
        file.take(at)?;
        file.take(26)?;
        let [name, extra] = [file.u16()?, file.u16()?];
        file.take(usize::from(name) + usize::from(extra))?;
        let packed = file.take(size)?;
        return match method {
            0 if packed.len() > unpacked(usize::MAX) => {
                Err(Failure::too_large("the file in the zip is too large"))
            }
            0 => Ok(packed.to_vec()),
            8 => inflate(packed),
            _ => Err(Failure::format(
                "the zip is packed in a way that is not known",
            )),
        };
    }
    Err(Failure::empty("there is no model in the zip"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use miniz_oxide::deflate::compress_to_vec;
    use miru3d_glb_writer::Code;

    fn zip(name: &str, method: u16, data: &[u8]) -> Vec<u8> {
        let size = (data.len() as u32).to_le_bytes();
        let length = (name.len() as u16).to_le_bytes();
        let mut out = b"PK\x03\x04\x14\0\x08\0".to_vec();
        out.extend(method.to_le_bytes());
        // The sizes come only after the data, as in files that are written in one go.
        out.extend([0; 16]);
        out.extend(length);
        out.extend([0; 2]);
        out.extend(name.as_bytes());
        out.extend(data);
        let list = out.len() as u32;
        out.extend(b"PK\x01\x02\x14\0\x14\0\x08\0");
        out.extend(method.to_le_bytes());
        out.extend([0; 8]);
        out.extend(size);
        out.extend(size);
        out.extend(length);
        out.extend([0; 16]);
        out.extend(name.as_bytes());
        out.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0\0\0\0\0");
        out.extend(list.to_le_bytes());
        out.extend([0; 2]);
        out
    }

    #[test]
    fn unpacks_all_kinds() {
        let model = "<amf>é</amf>".repeat(50);
        let packed = compress_to_vec(model.as_bytes(), 6);
        let mut gz = vec![0x1f, 0x8b, 8, 8 | 2, 0, 0, 0, 0, 0, 0];
        gz.extend(b"a.amf\0\0\0");
        gz.extend(&packed);
        gz.extend([0; 8]);
        let wide: Vec<u8> = std::iter::once(0xfeff)
            .chain(model.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        for file in [
            model.clone().into_bytes(),
            format!("\u{feff}{model}").into_bytes(),
            wide,
            zip("b/a.AMF", 8, &packed),
            zip("a.amf", 0, model.as_bytes()),
            gz,
        ] {
            assert_eq!(text(&file, &["amf"]).unwrap(), model);
            for end in 0..file.len() {
                let _ = text(&file[..end], &["amf"]);
            }
        }
        let other = text(&zip("a.txt", 0, b"x"), &["amf"]).unwrap_err();
        assert_eq!(other.code, Code::Empty, "{other}");
    }

    #[test]
    fn says_what_is_wrong_with_an_xml() {
        let code = |t: &str| xml(t).err().unwrap().code;
        assert_eq!(code("<a><b>"), Code::Truncated);
        assert_eq!(code(""), Code::Truncated);
        assert_eq!(code("<a></b>"), Code::Broken);
        assert!(xml("<!DOCTYPE a PUBLIC \"x\" \"http://localhost/x.dtd\"><a/>").is_ok());
        // Texts that stand for ten others, and so on
        let mut bomb = String::from("<!DOCTYPE a [<!ENTITY e0 \"<b/>\">");
        for i in 1..20 {
            let ten = format!("&e{};", i - 1).repeat(10);
            bomb += &format!("<!ENTITY e{i} \"{ten}\">");
        }
        assert!(xml(&(bomb + "]><a>&e19;</a>")).is_err());
        let deep = 100_000;
        let _ = xml(&("<a>".repeat(deep) + &"</a>".repeat(deep)));
    }
}
