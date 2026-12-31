//! How much a model may take, and what the importers ask while they work.
//!
//! The limits are kept for the thread while a model is converted, so that neither `convert` nor the
//! parts that it is made of have to pass them on. In WASM there are none: the page has its own, and
//! what is here turns into constants there.

/// How much a model may take before it fails as `too-large`. The default is for files that you
/// trust: whatever each format allows. `Limits::untrusted()` is for files from others.
///
/// ```
/// # use lens3_glb_writer::Limits;
/// let mut limits = Limits::untrusted();
/// limits.files = 20;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Limits {
    /// How many names are looked for: the model, what it refers to, and what that refers to, also
    /// when there is no such file. The same file under two names counts twice.
    pub files: usize,
    /// How large all these files may be together, in bytes
    pub bytes: u64,
    /// How large what is packed in the files may become, in bytes
    pub unpacked: u64,
    /// About how much memory the conversion may take on top of the files, in bytes. It is worked
    /// out from what the file says and not measured, so give the process a limit of its own too.
    pub memory: u64,
    /// Whether the model itself may be a link to a file outside of the folder it is in. What it
    /// refers to never may.
    pub links: bool,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            files: usize::MAX,
            bytes: u64::MAX,
            unpacked: u64::MAX,
            memory: u64::MAX,
            links: true,
        }
    }
}

impl Limits {
    /// For files from others: 256 files of 128 MiB together, which unpack to 256 MiB and take about
    /// 1 GiB of memory. The model may not be a link out of its folder.
    pub fn untrusted() -> Limits {
        Limits {
            files: 256,
            bytes: 128 << 20,
            unpacked: 256 << 20,
            memory: 1 << 30,
            links: false,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::*;
#[cfg(target_arch = "wasm32")]
pub use wasm::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Limits;
    use crate::Failure;
    use std::cell::RefCell;

    struct Now {
        limits: Limits,
        /// What stays in memory of the files that were read
        kept: u64,
        /// How large the GLB is
        written: u64,
        over: Option<String>,
        ends: Vec<fn()>,
    }

    impl Now {
        fn new(limits: Limits) -> Now {
            Now {
                limits,
                kept: 0,
                written: 0,
                over: None,
                ends: vec![],
            }
        }
    }

    thread_local! {
        static NOW: RefCell<Option<Now>> = const { RefCell::new(None) };
    }

    fn ask<T>(what: impl FnOnce(&mut Now) -> T, without: T) -> T {
        NOW.with_borrow_mut(|now| now.as_mut().map(what))
            .unwrap_or(without)
    }

    /// The limits hold until it is dropped. Then those from before are back.
    pub(crate) struct Scope(Option<Now>);

    impl Scope {
        pub(crate) fn new(limits: Limits) -> Scope {
            Scope(NOW.replace(Some(Now::new(limits))))
        }
    }

    impl Drop for Scope {
        fn drop(&mut self) {
            for end in ask(|now| std::mem::take(&mut now.ends), vec![]) {
                end();
            }
            NOW.set(self.0.take());
        }
    }

    pub fn limits() -> Limits {
        ask(|now| now.limits, Limits::default())
    }

    /// How much memory what is read may take. Half is for that. The other half is for the GLB,
    /// which is there twice at the end.
    pub fn reading() -> u64 {
        ask(
            |now| (now.limits.memory / 2).saturating_sub(now.kept),
            u64::MAX,
        )
    }

    /// How many things there may be that take `each` bytes, and `most` at the most
    pub fn most(most: usize, each: usize) -> usize {
        let room = usize::try_from(reading()).unwrap_or(usize::MAX);
        most.min(room / each)
    }

    /// Fails when `count` things that take `each` bytes are too many.
    pub fn room(count: usize, each: usize) -> Result<(), Failure> {
        if count > most(usize::MAX, each) {
            return Err(Failure::too_large("the model needs too much memory"));
        }
        check()
    }

    /// `most`, or less when less may be unpacked
    pub fn unpacked(most: usize) -> usize {
        most.min(usize::try_from(limits().unpacked).unwrap_or(usize::MAX))
    }

    /// Counts what stays in memory until the end, while other files are read.
    pub fn keep(bytes: u64) {
        ask(|now| now.kept = now.kept.saturating_add(bytes), ());
    }

    /// Counts what stays in memory, or what is made again and again of one part of the file, and
    /// fails when there is no room for it.
    pub fn charge(bytes: usize) -> Result<(), Failure> {
        keep(bytes as u64);
        if ask(|now| now.kept > now.limits.memory / 2, false) {
            return Err(Failure::too_large("the model needs too much memory"));
        }
        check()
    }

    /// The name if there is room for it in the GLB, and nothing if not. One name of the file may be
    /// that of many parts, and some letters are longer in JSON.
    pub(crate) fn fits(name: &str) -> &str {
        let long = name.bytes().filter(|b| *b < b' ').count();
        let all = name.len().saturating_add(long.saturating_mul(5));
        if write(all.saturating_mul(2)) {
            name
        } else {
            ""
        }
    }

    /// Counts what goes into the GLB, and tells whether there is room for it. If not, the
    /// conversion fails in the end.
    pub(crate) fn write(bytes: usize) -> bool {
        let room = ask(
            |now| {
                now.written = now.written.saturating_add(bytes as u64);
                now.written <= now.limits.memory / 4
            },
            true,
        );
        if !room {
            over("the model becomes too large");
        }
        room
    }

    /// Makes the conversion fail, for where a part that is too large would only be left out.
    pub fn over(why: &str) {
        ask(
            |now| {
                now.over.get_or_insert_with(|| why.into());
            },
            (),
        );
    }

    /// Fails when something was too large before.
    pub fn check() -> Result<(), Failure> {
        let over = ask(|now| now.over.clone(), None);
        over.map_or(Ok(()), |why| Err(Failure::too_large(why)))
    }

    /// Calls `end` after the conversion, also when it fails.
    pub fn at_end(end: fn()) {
        ask(
            |now| {
                if !now.ends.iter().any(|e| std::ptr::fn_addr_eq(*e, end)) {
                    now.ends.push(end);
                }
            },
            (),
        );
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use crate::Failure;

    #[inline(always)]
    pub fn most(most: usize, _each: usize) -> usize {
        most
    }
    #[inline(always)]
    pub fn room(_count: usize, _each: usize) -> Result<(), Failure> {
        Ok(())
    }
    #[inline(always)]
    pub fn unpacked(most: usize) -> usize {
        most
    }
    #[inline(always)]
    pub fn charge(_bytes: usize) -> Result<(), Failure> {
        Ok(())
    }
    #[inline(always)]
    pub(crate) fn fits(name: &str) -> &str {
        name
    }
    #[inline(always)]
    pub(crate) fn write(_bytes: usize) -> bool {
        true
    }
    #[inline(always)]
    pub fn over(_why: &str) {}
    #[inline(always)]
    pub fn check() -> Result<(), Failure> {
        Ok(())
    }
}
