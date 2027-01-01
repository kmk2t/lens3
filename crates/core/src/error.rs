use std::fmt;

/// Why a model cannot be shown. `code` is one of `miru3d_core::codes`, and the page has a sentence
/// for each; `detail` is for the reader who wants to know more, and is in English. It is shown as
/// `code: detail`.
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    /// One of [`codes`](crate::codes)
    pub code: &'static str,
    /// What exactly went wrong, in English
    pub detail: String,
}

/// The file ends before its data does.
pub const TRUNCATED: &str = "truncated";
/// This is not a glTF file.
pub const FORMAT: &str = "format";
/// glTF, but not 2.0.
pub const VERSION: &str = "version";
/// The contents do not hold together.
pub const BROKEN: &str = "broken";
/// There is nothing to draw in it.
pub const EMPTY: &str = "empty";
/// It would take more memory than a page can have.
pub const TOO_LARGE: &str = "too-large";
/// The shape itself is in a file that was not given.
pub const MISSING: &str = "missing";
/// WebGL refused something.
pub const GPU: &str = "gpu";

/// What the parts of this crate return
pub type Res<T> = Result<T, Error>;

pub fn fail<T>(code: &'static str, detail: &str) -> Res<T> {
    Err(Error {
        code,
        detail: detail.into(),
    })
}

/// `glow` reports with text.
impl From<String> for Error {
    fn from(detail: String) -> Error {
        Error { code: GPU, detail }
    }
}

/// For `ok_or("...")?` on data that must be there.
impl From<&str> for Error {
    fn from(detail: &str) -> Error {
        Error {
            code: BROKEN,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_code_and_the_detail() {
        let error: Box<dyn std::error::Error> = Box::new(fail::<()>(MISSING, "a.bin").unwrap_err());
        assert_eq!(error.to_string(), "missing: a.bin");
    }
}
