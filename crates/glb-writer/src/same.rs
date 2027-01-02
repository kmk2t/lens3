//! Finds the corners of faces that share a vertex, so that it is stored once.

use std::collections::HashMap;

const NONE: u32 = u32::MAX;

/// A vertex of a file comes with few different normals, colors and places on the image. Where there
/// are more, those after the first ones go into a table. This also keeps a file that was made for it
/// from taking the square of its size.
const FEW: usize = 16;

/// The vertices so far. Each has a number in the file, and `N` values that can differ at every corner.
pub struct Vertices<const N: usize> {
    /// By the number in the file, the latest vertex
    last: Vec<u32>,
    all: Vec<Vertex<N>>,
    more: HashMap<(u32, [u32; N]), u32>,
}

struct Vertex<const N: usize> {
    values: [u32; N],
    place: u32,
    /// The one before with the same number in the file
    before: u32,
}

impl<const N: usize> Vertices<N> {
    /// For numbers in the file below `count`
    pub fn new(count: usize) -> Self {
        Vertices {
            last: vec![NONE; count],
            all: vec![],
            more: HashMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// The vertex with these values, and whether it is a new one. `place` is its number in the file.
    #[inline]
    pub fn add(&mut self, place: usize, values: [u32; N]) -> (u32, bool) {
        let first = self.last[place];
        let mut at = first;
        for _ in 0..FEW {
            let Some(v) = self.all.get(at as usize) else {
                self.last[place] = self.all.len() as u32;
                return (self.push(place, values, first), true);
            };
            if v.values == values {
                return (at, false);
            }
            at = v.before;
        }
        let key = (place as u32, values);
        if let Some(at) = self.more.get(&key) {
            return (*at, false);
        }
        let new = self.push(place, values, NONE);
        self.more.insert(key, new);
        (new, true)
    }

    fn push(&mut self, place: usize, values: [u32; N], before: u32) -> u32 {
        self.all.push(Vertex {
            values,
            place: place as u32,
            before,
        });
        self.all.len() as u32 - 1
    }

    /// Forgets all of them. This takes as long as they are many, and not as `count`.
    pub fn clear(&mut self) {
        for v in self.all.drain(..) {
            self.last[v.place as usize] = NONE;
        }
        self.more.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_there_before() {
        let mut all = Vertices::new(3);
        for round in 0..2 {
            assert_eq!(all.add(2, [7, 8]), (0, true));
            assert_eq!(all.add(0, [7, 8]), (1, true));
            assert_eq!(all.add(2, [7, 9]), (2, true));
            assert_eq!(all.add(2, [7, 8]), (0, false), "round {round}");
            assert_eq!(all.add(0, [7, 8]), (1, false));
            assert_eq!(all.len(), 3);
            all.clear();
            assert!(all.is_empty());
        }
    }

    #[test]
    fn many_at_one_place_do_not_take_their_square() {
        let count = 200_000;
        let mut all = Vertices::new(1);
        for known in [false, true] {
            for i in 0..count {
                assert_eq!(all.add(0, [i]), (i, !known));
            }
        }
    }
}
