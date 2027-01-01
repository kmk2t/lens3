//! Takes the Rust examples out of the README files, so that `cargo test --doc` compiles them. They
//! are compiled and not run, since they name files of the reader. Nothing has to be added to them
//! for this: one without a `main` is put into one.

use std::{env, fs, path::Path};

const FILES: [&str; 2] = ["README.md", "README.ja.md"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = String::new();
    for name in FILES {
        let file = root.join(name);
        println!("cargo::rerun-if-changed={}", file.display());
        let text = fs::read_to_string(&file).expect("a README cannot be read");
        let blocks = rust_blocks(&text);
        assert!(!blocks.is_empty(), "{name} has no ```rust block");
        for (line, code) in blocks {
            out += &format!("From line {line} of {name}:\n\n```rust,no_run\n");
            if code.contains("fn main") {
                out += &code;
            } else {
                out += "# fn main() -> Result<(), Box<dyn std::error::Error>> {\n";
                out += &code;
                out += "# Ok(())\n# }\n";
            }
            out += "```\n\n";
        }
    }
    let to = Path::new(&env::var("OUT_DIR").expect("cargo sets it")).join("readme.md");
    fs::write(to, out).expect("cannot write to OUT_DIR");
}

/// The number of the first line of each block, and its code
fn rust_blocks(text: &str) -> Vec<(usize, String)> {
    let mut blocks = vec![];
    let mut open: Option<(usize, String)> = None;
    for (number, line) in text.lines().enumerate() {
        match &mut open {
            None if line.trim_end() == "```rust" => open = Some((number + 2, String::new())),
            None => {}
            Some(_) if line.trim_end() == "```" => blocks.extend(open.take()),
            Some((_, code)) => {
                code.push_str(line);
                code.push('\n');
            }
        }
    }
    assert!(open.is_none(), "a ```rust block has no end");
    blocks
}
