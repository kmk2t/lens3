pub use miru3d_meshopt::decode;

#[cfg(test)]
mod tests {
    use crate::{json::Json, uri};

    fn cases() -> Json {
        let text = include_str!("../../../fixtures/meshopt.json");
        Json::parse(text.as_bytes()).unwrap()
    }

    fn bytes(v: &Json) -> Vec<u8> {
        let uri = format!("data:;base64,{}", v.str());
        uri::data(&uri).unwrap().1
    }

    #[test]
    fn gives_the_bytes_of_the_official_decoder() {
        let all = cases();
        assert_eq!(all.items().len(), 30);
        for (i, c) in all.items().iter().enumerate() {
            let number = |key| c.get(key).index().unwrap();
            let (mode, filter) = (c.get("mode").str(), c.get("filter").str());
            let got = super::decode(
                &bytes(c.get("data")),
                number("count"),
                number("stride"),
                mode,
                filter,
            );
            assert!(
                got == Some(bytes(c.get("expected"))),
                "case {i}: {mode} {filter}"
            );
        }
    }

    #[test]
    fn data_that_is_cut_off_gives_nothing() {
        for c in cases().items() {
            let data = bytes(c.get("data"));
            let number = |key| c.get(key).index().unwrap();
            for end in [0, 1, data.len() / 2, data.len() - 1] {
                let mode = c.get("mode").str();
                let got = super::decode(
                    &data[..end],
                    number("count"),
                    number("stride"),
                    mode,
                    "NONE",
                );
                assert!(got.is_none(), "{mode} {end}");
            }
        }
    }
}
