//! The two kinds of URI in glTF: data inside the file, and the relative path of another file.

/// The bytes of a `data:` URI, with its media type. `None` when it is broken.
pub fn data(uri: &str) -> Option<(String, Vec<u8>)> {
    let (head, body) = uri.strip_prefix("data:")?.split_once(',')?;
    let mime = head.split(';').next().unwrap_or("").to_owned();
    if !head.ends_with(";base64") {
        return Some((mime, percent(body)));
    }
    Some((mime, base64(body.as_bytes())?))
}

/// What a letter stands for, or `NONE`
const fn six(letter: u8) -> u32 {
    let v = match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return NONE,
    };
    v as u32
}
const NONE: u32 = u32::MAX;

/// For each of 4 letters, where its bits are in the 3 bytes that they make, with the first byte in the
/// lowest bits. The highest byte is only set where a letter stands for nothing.
type Places = [[u32; 256]; 4];

fn places() -> Places {
    std::array::from_fn(|place| {
        std::array::from_fn(|letter| match six(letter as u8) {
            NONE => NONE,
            v => (v << (18 - 6 * place)).swap_bytes() >> 8,
        })
    })
}

fn base64(body: &[u8]) -> Option<Vec<u8>> {
    let places = places();
    let mut out = vec![0; body.len() / 4 * 3 + 3];
    let (mut at, mut end) = (0, 0);
    let (mut bits, mut have) = (0u32, 0);
    while at < body.len() {
        if have == 0 {
            let fours = fours(&places, &body[at..], &mut out[end..]);
            at += fours * 4;
            end += fours * 3;
        }
        // The end, or a line that ends
        let Some(c) = body.get(at) else { break };
        at += 1;
        let v = six(*c);
        if v == NONE {
            if matches!(c, b'=' | b'\n' | b'\r' | b' ') {
                continue;
            }
            return None;
        }
        bits = bits << 6 | v;
        have += 6;
        if have >= 8 {
            have -= 8;
            out[end] = (bits >> have) as u8;
            end += 1;
        }
    }
    out.truncate(end);
    Some(out)
}

/// Turns 4 letters into 3 bytes for as long as nothing else is between them, and gives how often. It
/// ends after some thousand: browsers start with slow machine code for WebAssembly, and change to the
/// fast one only between two calls.
#[inline(never)]
fn fours([first, second, third, fourth]: &Places, from: &[u8], to: &mut [u8]) -> usize {
    let all = from.as_chunks::<4>().0.iter().zip(to.as_chunks_mut().0);
    let mut done = 0;
    for (from, to) in all.take(4096) {
        let [a, b, c, d] = from.map(usize::from);
        let v = first[a] | second[b] | third[c] | fourth[d];
        if v >> 24 != 0 {
            break;
        }
        let [bytes @ .., _] = v.to_le_bytes();
        *to = bytes;
        done += 1;
    }
    done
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
        assert!(data("data:;base64,AAAAa*bb").is_none());
        // Lines can end anywhere.
        let whole = data("data:;base64,AAECAwQFBgcICQ==").unwrap().1;
        assert_eq!(whole, (0..10).collect::<Vec<u8>>());
        for uri in [
            "AAECAwQF\r\nBgcICQ==",
            "AAE CAwQFBg\ncICQ",
            "AAECAwQFBgcICQ",
        ] {
            assert_eq!(data(&format!("data:;base64,{uri}")).unwrap().1, whole);
        }
        assert!(data("wood.png").is_none());
    }

    #[test]
    fn reads_names() {
        assert_eq!(file("wood%20dark.png"), "wood dark.png");
        assert_eq!(file("%E6%9C%A8.png"), "木.png");
        assert_eq!(file("100%.png"), "100%.png");
    }
}
