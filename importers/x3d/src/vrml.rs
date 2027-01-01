//! Reads VRML 2.0, and X3D when it is written in the same way.

use crate::tree::{DEPTH, Id, Item, Tree};
use miru3d_glb_writer::Failure;
use std::collections::HashSet;

/// Nodes with programs in them, which declare fields of their own
const PROGRAMS: [&str; 7] = [
    "Script",
    "ComposedShader",
    "PackagedShader",
    "ProgramShader",
    "ShaderProgram",
    "ShaderPart",
    "ComposedVolumeStyle",
];

pub fn read(text: &str) -> Result<Tree<'_>, Failure> {
    let first = text.lines().next().unwrap_or("");
    let mut words = first.trim_start_matches('#').split_ascii_whitespace();
    let (language, version) = (words.next(), words.next().unwrap_or("V2.0"));
    let version = version.trim_start_matches(['V', 'v']);
    if language == Some("VRML") && version.starts_with('1') {
        return Err(Failure::version(
            "this is a VRML 1.0, which is another format than 2.0",
        ));
    }
    let mut reader = Reader {
        text,
        at: 0,
        tree: Tree {
            format: match language {
                Some("X3D") => format!("X3D {version}"),
                _ => "VRML 2.0".into(),
            },
            unit: 1.0,
            ..Tree::default()
        },
        protos: HashSet::new(),
    };
    reader.all()?;
    Ok(reader.tree)
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    tree: Tree<'a>,
    /// The names of nodes that the file makes up
    protos: HashSet<&'a str>,
}

impl<'a> Reader<'a> {
    fn all(&mut self) -> Result<(), Failure> {
        while let Some(word) = self.peek() {
            self.next()?;
            match word {
                "PROFILE" | "COMPONENT" => {
                    self.next()?;
                }
                "META" => {
                    self.next()?;
                    self.next()?;
                }
                "UNIT" => {
                    let kind = self.next()?;
                    self.next()?;
                    let size = self.next()?.parse().ok().filter(|v: &f32| v.is_normal());
                    if let ("length", Some(size)) = (kind, size) {
                        self.tree.unit = size;
                    }
                }
                "IMPORT" | "EXPORT" => {
                    self.next()?;
                    if self.peek() == Some("AS") {
                        self.next()?;
                        self.next()?;
                    }
                }
                word if self.other(word)? => {}
                word => {
                    let node = self.statement(word, 0)?;
                    self.tree.tops.extend(node);
                }
            }
        }
        Ok(())
    }

    /// What can stand between nodes and between fields
    fn other(&mut self, word: &str) -> Result<bool, Failure> {
        match word {
            "ROUTE" => {
                let from = self.next()?;
                let to = self.next()?;
                let into = self.next()?;
                let ends = (from.split_once('.'), into.split_once('.'));
                let ("TO", (Some((a, b)), Some((c, d)))) = (to, ends) else {
                    return Err(self.wrong(from));
                };
                self.tree.grow(1)?;
                self.tree.routes.push([a, b, c, d]);
            }
            "PROTO" | "EXTERNPROTO" => {
                let name = self.next()?;
                self.tree.grow(1)?;
                self.protos.insert(name);
                self.block()?;
                if word == "PROTO" || self.peek() == Some("[") {
                    self.block()?;
                } else {
                    self.next()?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn statement(&mut self, word: &'a str, depth: usize) -> Result<Option<Id>, Failure> {
        match word {
            "NULL" => Ok(None),
            "USE" => {
                let name = self.next()?;
                Ok(self.tree.named.get(name).copied())
            }
            "DEF" => {
                let name = self.next()?;
                let kind = self.next()?;
                self.node(kind, name, depth).map(Some)
            }
            kind => self.node(kind, "", depth).map(Some),
        }
    }

    fn node(&mut self, kind: &'a str, name: &'a str, depth: usize) -> Result<Id, Failure> {
        if depth > DEPTH {
            return Err(Failure::too_large("the nodes lie too deep in each other"));
        }
        if !kind.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            return Err(self.wrong(kind));
        }
        self.tree.grow(5)?;
        let mut item = Item {
            kind,
            name,
            ..Item::default()
        };
        if self.protos.contains(kind) || PROGRAMS.contains(&kind) {
            self.block()?;
            if self.protos.contains(kind) {
                item.kind = "PROTO";
            }
            return Ok(self.tree.add(item));
        }
        let open = self.next()?;
        if open != "{" {
            return Err(self.wrong(open));
        }
        loop {
            match self.next()? {
                "}" => break,
                word if self.other(word)? => {}
                field => self.field(field, &mut item, depth)?,
            }
        }
        // It is known only now, so it cannot be in itself.
        Ok(self.tree.add(item))
    }

    fn field(&mut self, field: &'a str, item: &mut Item<'a>, depth: usize) -> Result<(), Failure> {
        self.tree.grow(1)?;
        let first = self.next()?;
        let start = self.at - first.len();
        let is_number = |w: &str| w.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c));
        let is_node = |w: &str| w.starts_with(|c: char| c.is_alphabetic() || c == '_');
        match first {
            "[" => {
                if self.peek().is_some_and(|w| is_node(w) && !is_flag(w)) {
                    loop {
                        let word = self.next()?;
                        if word == "]" {
                            return Ok(());
                        }
                        self.tree.grow(1)?;
                        let node = self.statement(word, depth + 1)?;
                        let node = node.or_else(|| self.tree.gap(item.kind));
                        item.nodes.extend(node.map(|n| (field, n)));
                    }
                }
                while self.next()? != "]" {}
            }
            "IS" => {
                self.next()?;
                return Ok(());
            }
            w if is_number(w) => {
                while self.peek().is_some_and(is_number) {
                    self.next()?;
                }
            }
            w if is_flag(w) || w.starts_with('"') => {}
            w if is_node(w) => {
                let node = self.statement(w, depth + 1)?;
                item.nodes.extend(node.map(|n| (field, n)));
                return Ok(());
            }
            w => return Err(self.wrong(w)),
        }
        item.fields.push((field, &self.text[start..self.at]));
        Ok(())
    }

    /// Goes over everything in the brackets that come next.
    fn block(&mut self) -> Result<(), Failure> {
        let mut open = 0usize;
        loop {
            match self.next()? {
                "{" | "[" => open += 1,
                "}" | "]" if open > 0 => open -= 1,
                word if open == 0 => return Err(self.wrong(word)),
                _ => {}
            }
            if open == 0 {
                return Ok(());
            }
        }
    }

    fn peek(&mut self) -> Option<&'a str> {
        let bytes = self.text.as_bytes();
        loop {
            match bytes.get(self.at)? {
                b'#' => {
                    let line = bytes[self.at..]
                        .iter()
                        .position(|b| matches!(b, b'\n' | b'\r'));
                    self.at = line.map_or(bytes.len(), |n| self.at + n);
                }
                b if b.is_ascii_whitespace() || *b == b',' => self.at += 1,
                _ => break,
            }
        }
        let rest = &bytes[self.at..];
        let length = match rest[0] {
            b'{' | b'}' | b'[' | b']' => 1,
            b'"' => {
                let mut escaped = false;
                let end = rest[1..].iter().position(|b| {
                    let end = *b == b'"' && !escaped;
                    escaped = *b == b'\\' && !escaped;
                    end
                });
                end? + 2
            }
            _ => {
                let end = |b: &u8| b.is_ascii_whitespace() || b"{}[]\",#".contains(b);
                rest.iter().position(end).unwrap_or(rest.len())
            }
        };
        Some(&self.text[self.at..self.at + length])
    }

    fn next(&mut self) -> Result<&'a str, Failure> {
        let word = self.peek();
        let word =
            word.ok_or_else(|| Failure::truncated("the file ends in the middle of a node"))?;
        self.at += word.len();
        Ok(word)
    }

    fn wrong(&self, word: &str) -> Failure {
        let word: String = word.chars().take(30).collect();
        let line = 1 + self.text[..self.at].matches('\n').count();
        Failure::broken(format!("line {line} has \"{word}\""))
    }
}

fn is_flag(word: &str) -> bool {
    ["TRUE", "FALSE", "true", "false"].contains(&word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_glb_writer::Code;

    #[test]
    fn reads_nodes_and_leaves_programs_out() {
        let text = r#"#VRML V2.0 utf8
            PROTO Mine [ field SFInt32 a 1 exposedField MFNode b [] ] { Group { children IS b } }
            Script { url "javascript: function f() { '}' }" field SFBool x TRUE }
            DEF A Transform { # } not the end
                translation 1, -2 .5e1
                children [ DEF B Shape { geometry NULL } USE B, Mine { a 2 } ]
                ROUTE A.b TO A.c
            }
            Text { string [ "a \" } b", "c\\" ] solid FALSE }
            USE Nothing"#;
        let t = read(text).unwrap();
        assert_eq!(
            (&t.format[..], t.routes[0]),
            ("VRML 2.0", ["A", "b", "A", "c"])
        );
        let kinds: Vec<_> = t.tops.iter().map(|i| t.items[*i].kind).collect();
        assert_eq!(kinds, ["Script", "Transform", "Text"]);
        let a = &t.items[t.named["A"]];
        assert_eq!(a.some("translation", [0.0; 3]), Ok([1.0, -2.0, 5.0]));
        let b = t.named["B"];
        assert_eq!(a.nodes[..2], [("children", b), ("children", b)]);
        assert_eq!(t.items[a.nodes[2].1].kind, "PROTO");
        let text = &t.items[t.tops[2]];
        assert_eq!(text.strings("string"), ["a \" } b", "c\\"]);
        assert!(!text.flag("solid", true));
    }

    #[test]
    fn says_where_it_stops() {
        let code = |t: &str| read(t).err().unwrap().code;
        assert_eq!(code("#VRML V1.0 ascii\nSeparator {}"), Code::Version);
        assert_eq!(code("Group { children ["), Code::Truncated);
        assert_eq!(code("Text { string \"a"), Code::Truncated);
        assert_eq!(code("Group { children }"), Code::Broken);
        assert_eq!(code("Group ]"), Code::Broken);
        assert_eq!(code("1 2 3"), Code::Broken);
        assert_eq!(code(&"Group { children ".repeat(100_000)), Code::TooLarge);
    }
}
