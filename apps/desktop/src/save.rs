//! Writes a file so that nothing is lost when it goes wrong: next to its place under another name,
//! which is changed when everything is there. What was in the place before stays whole until then.

use std::fs::{self, File};
use std::io::{Error, ErrorKind, Result, Write};
use std::path::{Path, PathBuf};

/// A file that is being written. Dropped before the end, it leaves nothing behind.
pub struct Saving {
    file: File,
    beside: Beside,
    to: PathBuf,
    size: u64,
}

struct Beside(PathBuf);

impl Drop for Beside {
    fn drop(&mut self) {
        // After the end it has its new name, and there is nothing here.
        let _ = fs::remove_file(&self.0);
    }
}

impl Saving {
    pub fn start(to: &Path) -> Result<Saving> {
        // A link stays a link: the file that it leads to is replaced.
        let to = to.canonicalize().unwrap_or_else(|_| to.to_owned());
        let before = fs::metadata(&to).ok().map(|m| m.permissions());
        if before.as_ref().is_some_and(|p| p.readonly()) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let folder = to.parent().ok_or(ErrorKind::InvalidInput)?;
        // Not made from the name, which may already be as long as a name can be.
        let path = (0..1000)
            .map(|n| folder.join(format!(".miru3d-{}-{n}", std::process::id())))
            .find(|p| !p.exists())
            .ok_or(ErrorKind::AlreadyExists)?;
        let file = File::create_new(&path)?;
        let beside = Beside(path);
        if let Some(before) = before {
            file.set_permissions(before)?;
        }
        Ok(Saving {
            file,
            beside,
            to,
            size: 0,
        })
    }

    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.size += data.len() as u64;
        self.file.write_all(data)
    }

    /// `size` is that of the whole file, to be sure that no part of it was lost on the way.
    pub fn finish(self, size: u64) -> Result<()> {
        if self.size != size {
            let text = format!("{} of {size} bytes arrived", self.size);
            return Err(Error::new(ErrorKind::UnexpectedEof, text));
        }
        // On the disk before it has the name: the power can go at any time.
        self.file.sync_all()?;
        fs::rename(&self.beside.0, &self.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn folder(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("miru3d-{test}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
    fn names(dir: &Path) -> Vec<String> {
        let mut all: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        all.sort();
        all
    }

    #[test]
    fn writes_the_parts_in_order() {
        let dir = folder("parts");
        let to = dir.join("new.glb");
        let mut saving = Saving::start(&to).unwrap();
        saving.write(b"one ").unwrap();
        assert!(!to.exists(), "not before it is whole");
        saving.write(b"two").unwrap();
        saving.finish(7).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"one two");
        assert_eq!(names(&dir), ["new.glb"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn keeps_the_file_before_when_it_goes_wrong() {
        let dir = folder("wrong");
        let to = dir.join("a.glb");
        fs::write(&to, "before").unwrap();
        let start = || {
            let mut saving = Saving::start(&to).unwrap();
            saving.write(b"half").unwrap();
            saving
        };
        let same = |what: &str| {
            assert_eq!(fs::read(&to).unwrap(), b"before", "{what}");
            assert_eq!(names(&dir), ["a.glb"], "{what}");
        };
        drop(start());
        same("stopped in the middle");
        assert!(start().finish(8).is_err());
        same("a part was lost");
        let mut closed = start();
        closed.file = File::open(&to).unwrap();
        assert!(closed.write(b"more").is_err());
        drop(closed);
        same("the disk takes no more");
        let gone = start();
        fs::remove_file(&gone.beside.0).unwrap();
        assert!(gone.finish(4).is_err());
        same("it cannot get its name");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn replaces_only_what_may_be_written() {
        let dir = folder("may");
        let to = dir.join("a.glb");
        fs::write(&to, "before").unwrap();
        fs::set_permissions(&to, fs::Permissions::from_mode(0o444)).unwrap();
        assert!(Saving::start(&to).is_err(), "it is for reading only");
        fs::set_permissions(&to, fs::Permissions::from_mode(0o600)).unwrap();
        symlink("a.glb", dir.join("link.glb")).unwrap();
        let mut saving = Saving::start(&dir.join("link.glb")).unwrap();
        saving.write(b"after").unwrap();
        saving.finish(5).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"after");
        assert_eq!(
            fs::metadata(&to).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(dir.join("link.glb").is_symlink());
        assert!(Saving::start(&dir.join("nowhere/a.glb")).is_err());
        assert_eq!(names(&dir), ["a.glb", "link.glb"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
