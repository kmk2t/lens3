//! Unpacks LZF, the compression in a PCD.

use miru3d_glb_writer::Failure;

/// `size` is how much has to come out.
pub fn unpack(packed: &[u8], size: usize) -> Result<Vec<u8>, Failure> {
    // Three bytes become 264 at most.
    if size / 88 > packed.len() {
        return Err(Failure::broken(
            "the PCD says that more was packed than can be",
        ));
    }
    let short = || Failure::truncated("the packed points end too early");
    let mut out = Vec::with_capacity(size);
    let mut rest = packed.iter();
    while let Some(&first) = rest.next() {
        let first = usize::from(first);
        if first < 32 {
            // As they are
            let some = rest.as_slice().get(..first + 1).ok_or_else(short)?;
            out.extend_from_slice(some);
            rest = rest.as_slice()[first + 1..].iter();
        } else {
            // Again what came before
            let mut next = || rest.next().map(|b| usize::from(*b)).ok_or_else(short);
            let mut length = first >> 5;
            if length == 7 {
                length += next()?;
            }
            let back = ((first & 31) << 8) + next()? + 1;
            let from = out
                .len()
                .checked_sub(back)
                .ok_or_else(|| Failure::broken("the packed points begin before the first one"))?;
            // It may go on into what it writes.
            for i in from..from + length + 2 {
                out.push(out[i]);
            }
        }
        if out.len() > size {
            return Err(Failure::broken("more points were packed than the PCD says"));
        }
    }
    if out.len() < size {
        return Err(short());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_what_came_before() {
        // "ab", then 9 bytes from 2 back, then "c"
        let packed = [1, b'a', b'b', 0xe0, 0, 1, 0, b'c'];
        assert_eq!(unpack(&packed, 12).unwrap(), b"abababababac");
        for end in 0..packed.len() {
            assert!(unpack(&packed[..end], 12).is_err());
        }
        assert!(unpack(&packed, 11).is_err());
        assert!(unpack(&[0x20, 0], 3).is_err());
        assert!(unpack(&packed, usize::MAX).is_err());
    }
}
