//! The nodes of a file, however it is written. Values stay text until something asks for them.

use miru3d_glb_writer::{Failure, room};
use std::collections::HashMap;
use std::str::FromStr;

pub type Id = usize;

/// How deep nodes may lie in each other
pub const DEPTH: usize = 200;

#[derive(Default)]
pub struct Item<'a> {
    pub kind: &'a str,
    /// What it is called with DEF
    pub name: &'a str,
    pub fields: Vec<(&'a str, &'a str)>,
    /// The nodes in it, with the name of the field. XML often leaves that out.
    pub nodes: Vec<(&'a str, Id)>,
}

/// Where a value goes when it changes: the names of a node and a field, twice
pub type Route<'a> = [&'a str; 4];

#[derive(Default)]
pub struct Tree<'a> {
    pub format: String,
    /// How many meters 1 is
    pub unit: f32,
    pub items: Vec<Item<'a>>,
    pub tops: Vec<Id>,
    pub named: HashMap<&'a str, Id>,
    pub routes: Vec<Route<'a>>,
    /// How many nodes, fields and routes there are
    pub parts: usize,
}

impl<'a> Tree<'a> {
    /// Call it before `count` of them are added. A short text can hold very many.
    pub fn grow(&mut self, count: usize) -> Result<(), Failure> {
        self.parts += count;
        room(self.parts, 64)
    }

    pub fn add(&mut self, item: Item<'a>) -> Id {
        let id = self.items.len();
        if !item.name.is_empty() {
            self.named.insert(item.name, id);
        }
        self.items.push(item);
        id
    }

    /// What stands for a child that is not there. These choose one by its number.
    pub fn gap(&mut self, parent: &str) -> Option<Id> {
        ["Switch", "LOD"]
            .contains(&parent)
            .then(|| self.add(Item::default()))
    }

    /// The first node of one of the `kinds` in it
    pub fn child(&self, id: Id, kinds: &[&str]) -> Option<Id> {
        let nodes = self.items[id].nodes.iter().map(|n| n.1);
        nodes
            .into_iter()
            .find(|n| kinds.contains(&self.items[*n].kind))
    }
}

impl<'a> Item<'a> {
    pub fn get(&self, field: &str) -> Option<&'a str> {
        self.fields.iter().find(|f| f.0 == field).map(|f| f.1)
    }

    /// How long it takes to read, about as the number of its numbers
    pub fn weight(&self) -> usize {
        self.fields.iter().map(|f| 1 + f.1.len() / 4).sum()
    }

    pub fn list<T: FromStr>(&self, field: &str) -> Result<Vec<T>, Failure> {
        self.start(field, usize::MAX)
    }

    /// Not more than `most` of a list
    fn start<T: FromStr>(&self, field: &str, most: usize) -> Result<Vec<T>, Failure> {
        let mut out = vec![];
        if most == usize::MAX {
            // With a space, a number takes two letters or more.
            room(self.get(field).unwrap_or("").len(), 4)?;
        }
        for line in self.get(field).unwrap_or("").lines() {
            let line = line.split('#').next().unwrap_or("");
            let words =
                line.split(|c: char| c.is_ascii_whitespace() || matches!(c, ',' | '[' | ']'));
            for word in words.filter(|w| !w.is_empty()) {
                if out.len() == most {
                    return Ok(out);
                }
                out.push(word.parse().map_err(|_| {
                    let word: String = word.chars().take(20).collect();
                    let kind = self.kind;
                    Failure::broken(format!("{field} of a {kind} has \"{word}\""))
                })?);
            }
        }
        Ok(out)
    }

    pub fn numbers(&self, field: &str) -> Result<Vec<f32>, Failure> {
        self.finite(field, usize::MAX)
    }

    fn finite(&self, field: &str, most: usize) -> Result<Vec<f32>, Failure> {
        let out = self.start::<f32>(field, most)?;
        if out.iter().all(|v| v.is_finite()) {
            return Ok(out);
        }
        let kind = self.kind;
        Err(Failure::broken(format!(
            "{field} of a {kind} has a number without an end"
        )))
    }

    /// Groups of `N` numbers. What is left at the end is not used.
    pub fn groups<const N: usize>(&self, field: &str) -> Result<Vec<[f32; N]>, Failure> {
        Ok(self.numbers(field)?.as_chunks().0.to_vec())
    }

    pub fn some<const N: usize>(&self, field: &str, other: [f32; N]) -> Result<[f32; N], Failure> {
        let own = self.finite(field, N)?;
        Ok(own.first_chunk().copied().unwrap_or(other))
    }

    pub fn number(&self, field: &str, other: f32) -> Result<f32, Failure> {
        Ok(self.some(field, [other])?[0])
    }

    pub fn flag(&self, field: &str, other: bool) -> bool {
        match self.get(field) {
            Some(v) => v.trim().eq_ignore_ascii_case("true"),
            None => other,
        }
    }

    pub fn strings(&self, field: &str) -> Vec<String> {
        let raw = self.get(field).unwrap_or("").trim();
        if !raw.contains('"') {
            // XML has a single one without quotes.
            return if raw.is_empty() {
                vec![]
            } else {
                vec![raw.into()]
            };
        }
        let mut out = vec![];
        let mut now: Option<String> = None;
        let mut letters = raw.chars();
        while let Some(c) = letters.next() {
            match (&mut now, c) {
                (Some(_), '"') => out.extend(now.take()),
                (Some(s), '\\') => s.extend(letters.next()),
                (Some(s), c) => s.push(c),
                (None, '"') => now = Some(String::new()),
                (None, _) => {}
            }
        }
        out
    }
}
