//! Reads little-endian numbers from a file that may end too early.

use crate::Failure;

#[derive(Clone)]
pub struct Bytes<'a> {
    all: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    pub fn new(all: &'a [u8]) -> Bytes<'a> {
        Bytes { all, at: 0 }
    }

    pub fn left(&self) -> usize {
        self.all.len() - self.at
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], Failure> {
        let (at, all) = (self.at, self.all.len());
        let end = at.checked_add(count).filter(|end| *end <= all);
        let end = end.ok_or_else(|| {
            Failure::truncated(format!(
                "{count} bytes are needed at {at}, and the file has {all}"
            ))
        })?;
        self.at = end;
        Ok(&self.all[at..end])
    }

    /// How many things follow, each of at least `size` bytes. This keeps a wrong number from taking
    /// all memory.
    pub fn count(&self, count: u32, size: usize) -> Result<usize, Failure> {
        let count = count as usize;
        if count > self.left() / size.max(1) {
            return Err(Failure::truncated(format!(
                "{count} items at {} need more bytes than there are",
                self.at
            )));
        }
        Ok(count)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Failure> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, Failure> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Failure> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32, Failure> {
        self.array().map(u32::from_le_bytes)
    }

    pub fn u64(&mut self) -> Result<u64, Failure> {
        self.array().map(u64::from_le_bytes)
    }

    pub fn f32(&mut self) -> Result<f32, Failure> {
        self.array().map(f32::from_le_bytes)
    }

    pub fn f32s<const N: usize>(&mut self) -> Result<[f32; N], Failure> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Code;

    #[test]
    fn reads_up_to_the_end_and_not_further() {
        let mut b = Bytes::new(&[1, 2, 0, 0, 0, 128, 63, 9]);
        assert_eq!(b.u8(), Ok(1));
        assert_eq!(b.u16(), Ok(2));
        assert_eq!(b.f32s(), Ok([1.0]));
        assert_eq!(b.u16().unwrap_err().code, Code::Truncated);
        assert_eq!(b.count(1, 1), Ok(1));
        assert!(b.count(u32::MAX, 0).is_err());
        assert!(b.take(usize::MAX).is_err());
        assert_eq!(b.u8(), Ok(9));
    }
}
