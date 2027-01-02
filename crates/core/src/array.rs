//! The numbers of a shape. A large model is mostly these, and a file has them in the same form as the
//! GPU takes them, so they are not copied on the way.

use std::ops::{Deref, Range};
use std::rc::Rc;

/// How much a loop over a large model does in one call. Browsers run WASM in a slow form at first, and
/// only go over to the fast one when a function is called again: in one long call it would stay slow.
pub const STEP: usize = 4096;

/// What the GPU takes: every 4 bytes are one.
pub trait Word: Copy {}
impl Word for f32 {}
impl Word for u32 {}

/// The bytes of numbers
pub fn bytes<T: Word>(v: &[T]) -> &[u8] {
    const { assert!(size_of::<T>() == 4 && cfg!(target_endian = "little")) };
    // SAFETY: a `Word` is 4 bytes without padding, so it can be read as bytes.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}

/// Like a `Vec`, but it can also be a part of a file that was read, or of what others use too. Then all
/// of that stays in memory for as long as this.
pub struct Array<T>(Kind<T>);

enum Kind<T> {
    Own(Vec<T>),
    /// The bytes of the numbers start at a multiple of 4 in memory, and there are 4 for each.
    Part(Rc<Vec<u8>>, Range<usize>),
    Shared(Rc<Vec<T>>, Range<usize>),
}

impl<T: Word> Array<T> {
    /// The numbers in `bytes` of `file`. They are copied when they are not where numbers can be.
    pub fn part(file: &Rc<Vec<u8>>, bytes: &[u8]) -> Array<T> {
        const { assert!(size_of::<T>() == 4 && cfg!(target_endian = "little")) };
        let len = bytes.len() / 4 * 4;
        let start = (bytes.as_ptr() as usize).checked_sub(file.as_ptr() as usize);
        let inside = start.filter(|s| s.checked_add(len).is_some_and(|end| end <= file.len()));
        if let (Some(start), true) = (inside, (bytes.as_ptr() as usize).is_multiple_of(4)) {
            return Array(Kind::Part(file.clone(), start..start + len));
        }
        let mut out = Vec::with_capacity(len / 4);
        // SAFETY: a `Word` may have any bits. There is room for so many bytes, and they are written
        // before the length says so.
        unsafe {
            let to = out.as_mut_ptr() as *mut u8;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to, len);
            out.set_len(len / 4);
        }
        out.into()
    }

    /// The numbers of `all` in this range, or nothing when they are not there
    pub fn shared(all: &Rc<Vec<T>>, range: Range<usize>) -> Option<Array<T>> {
        all.get(range.clone())?;
        Some(Array(Kind::Shared(all.clone(), range)))
    }

    /// The numbers to change, on their own from now on
    pub fn to_mut(&mut self) -> &mut Vec<T> {
        if !matches!(self.0, Kind::Own(_)) {
            self.0 = Kind::Own(self.to_vec());
        }
        match &mut self.0 {
            Kind::Own(v) => v,
            _ => unreachable!("it was just made its own"),
        }
    }

    /// The numbers on their own
    pub fn into_vec(mut self) -> Vec<T> {
        std::mem::take(self.to_mut())
    }

    /// Keeps only the first ones.
    pub fn truncate(&mut self, len: usize) {
        match &mut self.0 {
            Kind::Own(v) => v.truncate(len),
            Kind::Part(_, r) => r.end = r.end.min(r.start + len * 4),
            Kind::Shared(_, r) => r.end = r.end.min(r.start + len),
        }
    }
}

impl<T: Word> Deref for Array<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        match &self.0 {
            Kind::Own(v) => v,
            Kind::Shared(all, r) => &all[r.clone()],
            Kind::Part(file, r) => {
                let bytes = &file[r.clone()];
                // SAFETY: they start at a multiple of 4, as `part` has checked, and nothing moves or
                // changes the file, which is only ever shared. A `Word` may have any bits.
                unsafe { std::slice::from_raw_parts(bytes.as_ptr().cast(), bytes.len() / 4) }
            }
        }
    }
}

impl<T> Default for Array<T> {
    fn default() -> Array<T> {
        Array(Kind::Own(vec![]))
    }
}

impl<T> From<Vec<T>> for Array<T> {
    fn from(v: Vec<T>) -> Array<T> {
        Array(Kind::Own(v))
    }
}

impl<T: Word + std::fmt::Debug> std::fmt::Debug for Array<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

impl<T: Word + PartialEq, const N: usize> PartialEq<[T; N]> for Array<T> {
    fn eq(&self, other: &[T; N]) -> bool {
        **self == *other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_file_is_used_where_it_is() {
        let numbers = [1.5f32, -2.0, 3.0];
        let mut file = vec![0; 8];
        file.extend(bytes(&numbers));
        let file = Rc::new(file);
        let mut a = Array::<f32>::part(&file, &file[8..]);
        assert_eq!(a, numbers);
        // A `Vec` of bytes may start anywhere, but never does so here in practice.
        if (file.as_ptr() as usize).is_multiple_of(4) {
            assert_eq!(a.as_ptr() as usize, file.as_ptr() as usize + 8);
        }
        a.to_mut()[0] = 9.0;
        assert_eq!(a, [9.0, -2.0, 3.0]);
        assert_eq!(file[8..12], 1.5f32.to_le_bytes(), "the file stays");
    }

    #[test]
    fn a_part_between_two_numbers_is_copied() {
        let file = Rc::new([&[0][..], bytes(&[7u32, 8]), &[1, 2]].concat());
        let mut a = Array::<u32>::part(&file, &file[1..]);
        assert_eq!(a, [7, 8]);
        a.truncate(1);
        assert_eq!(a, [7]);
        assert_eq!(a.into_vec(), [7]);
    }

    #[test]
    fn a_shared_part_is_changed_alone() {
        let all = Rc::new(vec![1.0f32, 2.0, 3.0]);
        let mut a = Array::shared(&all, 1..3).unwrap();
        assert!(Array::shared(&all, 1..4).is_none());
        a.truncate(1);
        a.to_mut()[0] = 5.0;
        assert_eq!((a.into_vec(), all[1]), (vec![5.0], 2.0));
    }
}
