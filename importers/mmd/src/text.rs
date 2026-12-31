//! Shift-JIS. Browsers can read it, so its large tables do not have to be in the WASM.

/// Up to the first 0
pub fn shift_jis(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    decode(&bytes[..end])
}

#[cfg(target_arch = "wasm32")]
fn decode(bytes: &[u8]) -> String {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        type TextDecoder;
        #[wasm_bindgen(constructor)]
        fn new(label: &str) -> TextDecoder;
        #[wasm_bindgen(method)]
        fn decode(this: &TextDecoder, bytes: &[u8]) -> String;
    }
    TextDecoder::new("shift_jis").decode(bytes)
}

#[cfg(not(target_arch = "wasm32"))]
fn decode(bytes: &[u8]) -> String {
    encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_japanese_names() {
        assert_eq!(super::shift_jis(b"\x93\xaa.bmp\0\xfd\xfd"), "頭.bmp");
    }
}
