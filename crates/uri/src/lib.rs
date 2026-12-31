//! The two kinds of URI in glTF: data inside the file, and the relative path of another file.

/// The bytes of a `data:` URI, with its media type. `None` when it is broken.
pub fn data(uri: &str) -> Option<(String, Vec<u8>)> {
    let (head, body) = uri.strip_prefix("data:")?.split_once(',')?;
    let mime = head.split(';').next().unwrap_or("").to_owned();
    if !head.ends_with(";base64") {
        return Some((mime, percent(body)));
    }
    let mut out = Vec::with_capacity(body.len() / 4 * 3);
    let (mut bits, mut have) = (0u32, 0);
    for c in body.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        bits = bits << 6 | v as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
        }
    }
    Some((mime, out))
}

/// The name of a file as it is on the disk: `wood%20dark.png` is "wood dark.png".
pub fn file(uri: &str) -> String {
    String::from_utf8(percent(uri)).unwrap_or_else(|_| uri.into())
}

fn percent(s: &str) -> Vec<u8> {
    let s = s.as_bytes();
    let digit = |i: usize| s.get(i).and_then(|c| (*c as char).to_digit(16));
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        match (s[i], digit(i + 1), digit(i + 2)) {
            (b'%', Some(a), Some(b)) => {
                out.push((a * 16 + b) as u8);
                i += 3;
            }
            (c, ..) => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_data() {
        let (mime, bytes) = data("data:image/png;base64,AAEC/w==").unwrap();
        assert_eq!(
            (mime.as_str(), &bytes[..]),
            ("image/png", &[0, 1, 2, 255][..])
        );
        assert_eq!(data("data:,a%20b").unwrap().1, b"a b");
        assert!(data("data:;base64,a*b").is_none());
        assert!(data("wood.png").is_none());
    }

    #[test]
    fn reads_names() {
        assert_eq!(file("wood%20dark.png"), "wood dark.png");
        assert_eq!(file("%E6%9C%A8.png"), "木.png");
        assert_eq!(file("100%.png"), "100%.png");
    }
}
