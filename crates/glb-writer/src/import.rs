//! What every importer has in common: two functions, `deps` and `convert`, and the door to JS.
#![warn(missing_docs)]

use crate::Limits;
use std::collections::BTreeMap;
use std::fmt;

/// Files by the name they were referred to with
pub type Files = BTreeMap<String, Vec<u8>>;

/// The kinds of failure. JS gets them by `as_str`, as the codes of `ViewerError` in packages/viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Code {
    /// The file ends before its data does.
    Truncated,
    /// This is not a file of the format.
    Format,
    /// A version of the format that is not read.
    Version,
    /// The contents do not hold together.
    Broken,
    /// There is nothing to draw in it.
    Empty,
    /// It would take more memory than a page can have.
    TooLarge,
    /// The shape itself is in a file that was not given. `detail` is the name of that file.
    Missing,
    /// The model itself could not be read.
    Read,
}

impl Code {
    /// The word for the kind, such as `too-large`. It starts the text of a [`Failure`].
    ///
    /// ```
    /// # use miru3d_glb_writer::Code;
    /// assert_eq!(Code::TooLarge.as_str(), "too-large");
    /// ```
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Truncated => "truncated",
            Code::Format => "format",
            Code::Version => "version",
            Code::Broken => "broken",
            Code::Empty => "empty",
            Code::TooLarge => "too-large",
            Code::Missing => "missing",
            Code::Read => "read",
        }
    }
}

/// Why a file cannot be converted. It is shown as `code: detail`. `detail` is for the reader who
/// wants to know more, and is in English.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Failure {
    /// The kind of failure, to act on
    pub code: Code,
    /// What exactly went wrong, in English
    pub detail: String,
}

impl Failure {
    /// A failure of the kind `code`
    pub fn new(code: Code, detail: impl Into<String>) -> Failure {
        let detail = detail.into();
        Failure { code, detail }
    }
    /// A failure as [`Code::Truncated`]
    pub fn truncated(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Truncated, detail)
    }
    /// A failure as [`Code::Format`]
    pub fn format(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Format, detail)
    }
    /// A failure as [`Code::Version`]
    pub fn version(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Version, detail)
    }
    /// A failure as [`Code::Broken`]
    pub fn broken(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Broken, detail)
    }
    /// A failure as [`Code::Empty`]
    pub fn empty(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Empty, detail)
    }
    /// A failure as [`Code::TooLarge`]
    pub fn too_large(detail: impl Into<String>) -> Failure {
        Failure::new(Code::TooLarge, detail)
    }
    /// A failure as [`Code::Missing`]. `file` is the name of the file that was not given.
    pub fn missing(file: impl Into<String>) -> Failure {
        Failure::new(Code::Missing, file)
    }
    /// A failure as [`Code::Read`]
    pub fn read(detail: impl Into<String>) -> Failure {
        Failure::new(Code::Read, detail)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.detail)
    }
}

impl std::error::Error for Failure {}

/// What an importer made of a model
#[derive(Default, Debug)]
pub struct Converted {
    /// Images that are not packed in the model are named in it, by the path from the model. They
    /// have to lie next to the GLB in the same way.
    pub glb: Vec<u8>,
    /// For the page, such as "FBX 7.4"
    pub format: String,
    /// Whether the numbers in the file are of a known length. Then the GLB is in meters.
    pub unit: bool,
    /// What is in the file but is not shown. The names are those of `Skipped` in packages/viewer.
    pub skipped: Vec<&'static str>,
}

/// `file`, which `from` refers to, as seen from the main file. Paths of another computer (`C:\…`,
/// `/art/…`) say nothing here, so only the name of the file is left of them.
pub fn beside(from: &str, file: &str) -> String {
    let file = file.trim().replace('\\', "/");
    let drive = file.as_bytes().get(1) == Some(&b':');
    if drive || file.starts_with('/') {
        return file.rsplit('/').next().unwrap_or_default().into();
    }
    match from.rsplit_once(['/', '\\']) {
        Some((dir, _)) => format!("{dir}/{file}"),
        None => file,
    }
}

/// What follows the last `.` of `name`, in lower case. Empty when there is none.
pub fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_ascii_lowercase())
}

/// Colors of vertices are in sRGB in most formats, and glTF has them linear.
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// `deps` of an importer
pub type Deps = fn(&str, &[u8]) -> Vec<String>;
/// `convert` of an importer
pub type Convert = fn(&str, &Files) -> Result<Converted, Failure>;

/// A name without its `.` and `..`: a file that names itself as `./a` is not read again and again.
fn plain(name: &str) -> String {
    let mut out: Vec<&str> = vec![];
    for step in name.split('/') {
        match step {
            "" | "." => {}
            ".." if out.last().is_some_and(|last| *last != "..") => drop(out.pop()),
            step => out.push(step),
        }
    }
    out.join("/")
}

/// Reads the model and, as long as `deps` names more, the files that it refers to, and converts
/// them. `read` gets the names as the model has them, seen from where `main` is seen from
/// (`tex/a.png`, `mat/../a.png`; for the model `in/a.obj` they are `in/tex/a.png`), and gives `None`
/// for a file that is not there.
pub fn convert_with(
    deps: Deps,
    convert: Convert,
    main: &str,
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> Result<Converted, Failure> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::limits::Scope::new(Limits::default());
    gather(deps, convert, main, |name, _| Ok(read(name)))
}

/// The same with `limits`. `open` gives something to read from, such as a `File` or a response, and
/// no more is taken from it than there is room for.
#[cfg(not(target_arch = "wasm32"))]
pub fn convert_within<R: std::io::Read>(
    deps: Deps,
    convert: Convert,
    main: &str,
    limits: &Limits,
    mut open: impl FnMut(&str) -> Option<R>,
) -> Result<Converted, Failure> {
    let _scope = crate::limits::Scope::new(*limits);
    gather(deps, convert, main, |name, left| {
        open(name).map_or(Ok(None), |from| take(from, 0, left))
    })
}

/// `read` gets how many bytes may still come.
fn gather(
    deps: Deps,
    convert: Convert,
    main: &str,
    mut read: impl FnMut(&str, u64) -> Result<Option<Vec<u8>>, Failure>,
) -> Result<Converted, Failure> {
    #[cfg(not(target_arch = "wasm32"))]
    let limits = crate::limits::limits();
    #[cfg(target_arch = "wasm32")]
    let limits = Limits::default();
    #[cfg_attr(target_arch = "wasm32", expect(unused_mut))]
    let mut left = limits.bytes;
    let mut files = Files::new();
    let mut waiting = vec![main.to_string()];
    let mut seen = std::collections::BTreeSet::from([plain(main)]);
    let too_many = || {
        let most = limits.files;
        Failure::too_large(format!("the model needs more than {most} files"))
    };
    if limits.files == 0 {
        return Err(too_many());
    }
    while let Some(name) = waiting.pop() {
        let Some(bytes) = read(&name, left)? else {
            if name == main {
                return Err(Failure::read("the file cannot be read"));
            }
            continue;
        };
        // The page has no limit for them, and the text about it would only make it larger.
        #[cfg(not(target_arch = "wasm32"))]
        {
            left = (left.checked_sub(bytes.len() as u64)).ok_or_else(|| too_many_bytes(&limits))?;
        }
        for file in caught(|| deps(&name, &bytes))? {
            if seen.insert(plain(&file)) {
                if seen.len() > limits.files {
                    return Err(too_many());
                }
                waiting.push(file);
            }
        }
        crate::check()?;
        files.insert(name, bytes);
    }
    let done = caught(|| convert(main, &files));
    // It says more than what came of it.
    crate::check()?;
    done?
}

#[cfg(not(target_arch = "wasm32"))]
fn too_many_bytes(limits: &Limits) -> Failure {
    let most = limits.bytes;
    Failure::too_large(format!("the files have more than {most} bytes"))
}

/// Everything in `from`, which has about `size` bytes, unless it has more than `left`
#[cfg(not(target_arch = "wasm32"))]
fn take(from: impl std::io::Read, size: u64, left: u64) -> Result<Option<Vec<u8>>, Failure> {
    use std::io::Read;
    let large = || too_many_bytes(&crate::limits::limits());
    if size > left {
        return Err(large());
    }
    let mut out = vec![];
    // One more, so that nothing has to grow to find the end
    let room = usize::try_from(size.saturating_add(1)).unwrap_or(usize::MAX);
    if size > 0 && out.try_reserve_exact(room).is_err() {
        return Err(Failure::too_large("there is no memory for the files"));
    }
    match from.take(left.saturating_add(1)).read_to_end(&mut out) {
        Ok(_) if out.len() as u64 > left => Err(large()),
        Ok(_) => Ok(Some(out)),
        Err(e) if e.kind() == std::io::ErrorKind::OutOfMemory => {
            Err(Failure::too_large("there is no memory for the files"))
        }
        Err(_) => Ok(None),
    }
}

/// Runs a part of an importer. The parts that others wrote may panic at a file that they did not
/// expect, and to the caller that is a file that cannot be read.
#[cfg(all(not(target_arch = "wasm32"), panic = "unwind"))]
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, Failure> {
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook};
    use std::sync::Once;

    thread_local! {
        static QUIET: Cell<bool> = const { Cell::new(false) };
    }
    static HOOK: Once = Once::new();
    // What panics is told by the failure. The hook would print it as well, for every such file.
    // It stays as it is for everything else, and cannot be changed in the middle of a panic.
    if !std::thread::panicking() {
        HOOK.call_once(|| {
            let before = take_hook();
            set_hook(Box::new(move |info| {
                if !QUIET.try_with(Cell::get).unwrap_or(false) {
                    before(info);
                }
            }));
        });
    }
    let before = QUIET.replace(true);
    let done = catch_unwind(AssertUnwindSafe(run));
    QUIET.set(before);
    done.map_err(|why| {
        let text = why.downcast_ref::<&str>().copied();
        let text = text.or_else(|| why.downcast_ref::<String>().map(|s| &s[..]));
        let text: String = text.unwrap_or("no reason").chars().take(200).collect();
        Failure::broken(format!("the importer did not expect this: {text}"))
    })
}

/// Without unwinding, a panic ends the process, and there is nothing to catch.
#[cfg(not(all(not(target_arch = "wasm32"), panic = "unwind")))]
fn caught<T>(run: impl FnOnce() -> T) -> Result<T, Failure> {
    Ok(run())
}

/// Converts the file at `path`. What the model refers to is read only from the folder that `path`
/// is in and the folders in it. A link is followed when it ends in there, and `path` itself may be
/// a link to anywhere if `limits` say so. Only plain files are read: a pipe or a device could keep
/// this waiting without an end.
///
/// The folder is looked at once and read afterwards: this is not a guard against someone who
/// changes it in the meantime.
#[cfg(not(target_arch = "wasm32"))]
pub fn convert_file(
    deps: Deps,
    convert: Convert,
    path: &std::path::Path,
    limits: &Limits,
) -> Result<Converted, Failure> {
    use std::path::Path;
    let unread = |e: std::io::Error| Failure::read(e.to_string());
    let Some(main) = path.file_name().and_then(|n| n.to_str()) else {
        return Err(Failure::read("the name of the file cannot be read"));
    };
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let dir = dir
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(unread)?;
    if !limits.links && !path.canonicalize().map_err(unread)?.starts_with(&dir) {
        return Err(Failure::read(
            "the model is a link to a file outside of its folder",
        ));
    }
    let _scope = crate::limits::Scope::new(*limits);
    let mut model = Some(path);
    gather(deps, convert, main, |name, left| {
        if name == main {
            let Some(path) = model.take() else {
                return Ok(None);
            };
            let (file, size) = open_plain(path).map_err(unread)?;
            return take(file, size, left);
        }
        // Step by step, as the long paths of Windows take neither `/` nor `..`.
        let mut file = dir.clone();
        for step in name.split('/') {
            match step {
                "" | "." => {}
                ".." => drop(file.pop()),
                step => file.push(step),
            }
        }
        let Ok(file) = file.canonicalize() else {
            return Ok(None);
        };
        if !file.starts_with(&dir) || file.is_dir() {
            return Ok(None);
        }
        match open_plain(&file) {
            Ok((file, size)) => take(file, size, left),
            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => {
                Err(Failure::read(format!("{name}: {e}")))
            }
            Err(_) => Ok(None),
        }
    })
}

/// The file and how large it is. Opening a pipe can already wait, so it is looked at first.
#[cfg(not(target_arch = "wasm32"))]
fn open_plain(path: &std::path::Path) -> std::io::Result<(std::fs::File, u64)> {
    let plain = |about: std::fs::Metadata| {
        let wrong = std::io::ErrorKind::InvalidInput;
        let size = about.is_file().then_some(about.len());
        size.ok_or_else(|| std::io::Error::new(wrong, "this is not a plain file"))
    };
    plain(std::fs::metadata(path)?)?;
    let file = std::fs::File::open(path)?;
    let size = plain(file.metadata()?)?;
    Ok((file, size))
}

/// Exports `deps` and `convert` of an importer: to Rust as `convert_with` and `convert_file`, the
/// same two `within` limits, and the types they use, and to JS. All importers look the same from there
/// (packages/viewer/src/importers/run.ts).
#[macro_export]
macro_rules! importer {
    ($deps:path, $convert:path) => {
        #[doc(inline)]
        pub use $crate::{Code, Converted, Failure, Files, Limits};

        #[cfg(target_arch = "wasm32")]
        #[global_allocator]
        static MEMORY: $crate::memory::Memory = $crate::memory::Memory::new();

        /// Reads the model and, as long as `deps` names more, the files that it refers to, and
        /// converts them. `read` gets the names as the model has them, seen from where `main` is
        /// seen from (`tex/a.png`, `mat/../a.png`), and gives `None` for a file that is not there.
        ///
        /// Built for anything but `wasm32`, this crate does not depend on `wasm-bindgen`.
        ///
        /// ```
        #[doc = concat!("use ", env!("CARGO_CRATE_NAME"), "::{Code, convert_with};")]
        /// // Here there is no file at all, not even the model "a".
        /// let missing = convert_with("a", |_name| None);
        /// assert_eq!(missing.unwrap_err().code, Code::Read);
        /// ```
        pub fn convert_with(
            main: &str,
            read: impl FnMut(&str) -> Option<Vec<u8>>,
        ) -> Result<Converted, Failure> {
            $crate::convert_with($deps, $convert, main, read)
        }

        /// `convert_with` for files from others: it fails as `Code::TooLarge` before it takes
        /// more than `limits` allow. `open` gives something to read from, such as a `File`, and
        /// no more is taken from it than there is room for.
        ///
        /// ```
        #[doc = concat!("use ", env!("CARGO_CRATE_NAME"), "::{Code, Limits, convert_within};")]
        /// let mut limits = Limits::untrusted();
        /// limits.files = 0;
        /// let large = convert_within("a", &limits, |_name| Some(std::io::empty()));
        /// assert_eq!(large.unwrap_err().code, Code::TooLarge);
        /// ```
        #[cfg(not(target_arch = "wasm32"))]
        pub fn convert_within<R: std::io::Read>(
            main: &str,
            limits: &Limits,
            open: impl FnMut(&str) -> Option<R>,
        ) -> Result<Converted, Failure> {
            $crate::convert_within($deps, $convert, main, limits, open)
        }

        /// Converts the file at `path`. What the model refers to is read only from the folder
        /// that `path` is in and the folders in it. A link is followed when it ends in there, and
        /// `path` itself may be a link to anywhere. A pipe or a device is not read.
        ///
        /// For files from others, use `convert_file_within`.
        ///
        /// If the importer panics, that is a `Code::Broken` failure, unless it was built with
        /// `panic = "abort"`. The first call puts a panic hook in front of the one that is there,
        /// so that such a panic is not printed. All others are.
        ///
        /// ```
        #[doc = concat!("use ", env!("CARGO_CRATE_NAME"), "::{Code, convert_file};")]
        /// let missing = convert_file("no/such/model");
        /// assert_eq!(missing.unwrap_err().code, Code::Read);
        /// ```
        #[cfg(not(target_arch = "wasm32"))]
        pub fn convert_file(path: impl AsRef<std::path::Path>) -> Result<Converted, Failure> {
            $crate::convert_file($deps, $convert, path.as_ref(), &Limits::default())
        }

        /// `convert_file` for files from others: it fails as `Code::TooLarge` before it takes
        /// more than `limits` allow. With `Limits::untrusted()`, a `path` that is a link out of
        /// its folder fails too.
        ///
        /// ```
        #[doc = concat!("use ", env!("CARGO_CRATE_NAME"), "::{Code, Limits, convert_file_within};")]
        /// let missing = convert_file_within("no/such/model", &Limits::untrusted());
        /// assert_eq!(missing.unwrap_err().code, Code::Read);
        /// ```
        #[cfg(not(target_arch = "wasm32"))]
        pub fn convert_file_within(
            path: impl AsRef<std::path::Path>,
            limits: &Limits,
        ) -> Result<Converted, Failure> {
            $crate::convert_file($deps, $convert, path.as_ref(), limits)
        }

        /// The other files that this one refers to and that `convert` needs
        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen::prelude::wasm_bindgen(js_name = deps)]
        pub fn deps_js(name: &str, bytes: &[u8]) -> Vec<String> {
            $deps(name, bytes)
        }

        /// The files to convert, filled from JS one by one
        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen::prelude::wasm_bindgen]
        #[derive(Default)]
        pub struct Import {
            files: $crate::Files,
            done: $crate::Converted,
        }

        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen::prelude::wasm_bindgen]
        impl Import {
            /// Nothing to convert yet
            #[wasm_bindgen(constructor)]
            pub fn new() -> Import {
                Import::default()
            }
            /// Adds a file under the name that `deps` gave it.
            pub fn add(&mut self, name: String, bytes: Vec<u8>) {
                self.files.insert(name, bytes);
            }
            /// Returns the GLB.
            pub fn convert(
                &mut self,
                main: &str,
            ) -> Result<Vec<u8>, wasm_bindgen::prelude::JsError> {
                self.done = $convert(main, &self.files)
                    .map_err(|e| wasm_bindgen::prelude::JsError::new(&e.to_string()))?;
                Ok(std::mem::take(&mut self.done.glb))
            }
            /// As [`Converted::format`], after `convert`
            pub fn format(&self) -> String {
                self.done.format.clone()
            }
            /// As [`Converted::unit`], after `convert`
            pub fn unit(&self) -> bool {
                self.done.unit
            }
            /// As [`Converted::skipped`], after `convert`
            pub fn skipped(&self) -> Vec<String> {
                self.done.skipped.iter().map(|s| s.to_string()).collect()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_seen_from_the_main_file() {
        assert_eq!(beside("a.obj", "tex\\b.png"), "tex/b.png");
        assert_eq!(beside("mat/a.mtl", "../b.png"), "mat/../b.png");
        assert_eq!(beside("mat/a.mtl", "C:\\art\\b.png"), "b.png");
        assert_eq!(beside("a.fbx", "/art/b.png"), "b.png");
    }

    #[test]
    fn a_failure_reads_as_its_code_and_detail() {
        let e = Failure::too_large("1 GB");
        assert_eq!(e.code, Code::TooLarge);
        assert_eq!(e.to_string(), "too-large: 1 GB");
    }

    fn names(name: &str, bytes: &[u8]) -> Vec<String> {
        if name != "a" {
            return vec![];
        }
        let text = String::from_utf8_lossy(bytes);
        text.split(' ').map(String::from).collect()
    }
    fn list(_: &str, files: &Files) -> Result<Converted, Failure> {
        let format = files.keys().cloned().collect::<Vec<_>>().join(",");
        Ok(Converted {
            format,
            ..Converted::default()
        })
    }

    #[test]
    fn every_file_that_is_named_is_asked_for_once() {
        let mut asked = vec![];
        let done = convert_with(names, list, "a", |name| {
            asked.push(name.to_string());
            match name {
                "a" => Some(b"b c b a".to_vec()),
                "b" => Some(vec![]),
                _ => None,
            }
        });
        assert_eq!(done.unwrap().format, "a,b");
        asked.sort();
        assert_eq!(asked, ["a", "b", "c"]);
    }

    #[test]
    fn a_file_that_names_itself_by_a_way_around_is_read_once() {
        let around = |name: &str, _: &[u8]| vec![format!("./{name}"), format!("x/../{name}")];
        let mut asked = 0;
        let done = convert_with(around, list, "a", |_| {
            asked += 1;
            Some(vec![])
        });
        assert_eq!((done.unwrap().format.as_str(), asked), ("a", 1));
    }

    #[test]
    fn a_model_that_cannot_be_read_fails() {
        let e = convert_with(names, list, "a", |_| None).unwrap_err();
        assert_eq!(e.code, Code::Read);
    }
}
