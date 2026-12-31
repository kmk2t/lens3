//! Answers the requests of the page. Everything goes through one URL scheme:
//!
//! - `/…`                 the page itself, from the app bundle
//! - `/open/latest`       `{"id": …, "name": …}` of the file that was opened last, or 204
//! - `/open/<id>/`        that file
//! - `/open/<id>/<name>`  a file it refers to, from its folder and the folders below. The header
//!   `X-Elsewhere` has its name when only that is what the model says, and not the place.
//!
//! The rest is in src/web.rs:
//!
//! - `/blender/<name>`    a GLB of the opened file, made by Blender. `X-Elsewhere` has the names of
//!   what is in it from other folders. 501 when there is no Blender, and 403 when the user does not
//!   want the one that there is
//! - `/choose`            asks the user for files to open
//! - `/shown/<id>`        the page shows this file now
//! - `/back/<id>`         the page is back at this file, after another one could not be opened
//! - `/edited/<0 or 1>`   whether there are changes that are not saved
//! - `/save/<id>/<name>`  asks the user where to save something made of this file: 200, or 204 when
//!   they do not want to, or 409 when they chose the file itself
//! - `/write`             the next part of what is saved, as the body
//! - `/written/<size>`    that was all of it
//! - `/discard`           there will be no more of it, and nothing is saved
//! - `/quit`              ends the app
//!
//! There is no way to ask for any other path.

use objc2_foundation::NSString;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// How many files and folders are looked at to find a file by its name.
const SEARCH_LIMIT: usize = 20_000;

const MISSED_LIMIT: usize = 1_000;

pub struct Reply {
    pub status: u16,
    pub mime: &'static str,
    pub body: Vec<u8>,
    /// The names of files that were found in another place than the model says
    pub elsewhere: Vec<String>,
}

impl Reply {
    pub fn empty(status: u16) -> Reply {
        Reply::text(status, String::new())
    }
    pub fn text(status: u16, text: String) -> Reply {
        Reply {
            status,
            mime: "text/plain",
            body: text.into(),
            elsewhere: vec![],
        }
    }
    fn file(path: Option<PathBuf>) -> Reply {
        let Some(path) = path else {
            return Reply::empty(404);
        };
        match fs::read(&path) {
            Ok(body) => Reply {
                status: 200,
                mime: mime(&path),
                body,
                elsewhere: vec![],
            },
            Err(_) => Reply::empty(404),
        }
    }
}

/// What tells that a file was written again
type Stamp = Option<(SystemTime, u64, Same)>;
/// Equal for all the names of one file
type Same = (u64, u64);

fn stamp(path: &Path) -> Stamp {
    let data = fs::metadata(path).ok()?;
    Some((data.modified().ok()?, data.len(), (data.dev(), data.ino())))
}

type Names = BTreeMap<String, PathBuf>;

struct Opened {
    main: PathBuf,
    /// Files outside of this folder are never read, except the ones in `more`.
    root: PathBuf,
    /// Files and folders that were added because the model misses some
    more: Vec<PathBuf>,
    /// The names that were asked for and not found
    missed: Vec<String>,
    names: RefCell<Option<Names>>,
    /// The files that were read, as they were then
    read: BTreeMap<PathBuf, Stamp>,
    /// How the files were at the last look, when that was different
    changing: Option<Vec<Stamp>>,
}

pub struct Server {
    page: PathBuf,
    /// All that were opened, because the page may stay with an older one. The first has the id 1.
    all: Vec<Opened>,
    /// The id of the one that the page read last, or 0
    current: usize,
}

/// What came of the paths that were given to [`Server::open`]
#[derive(Debug, PartialEq)]
pub enum Took {
    /// A model
    Model,
    /// Files that the opened model misses
    More,
    Nothing,
}

impl Server {
    /// `page` is the folder with the built page.
    pub fn new(page: PathBuf) -> Server {
        Server {
            page,
            all: vec![],
            current: 0,
        }
    }

    /// Keeps the model among `paths` until the page asks for it. In a folder, it is the first model
    /// that is not deeper than another one.
    pub fn open(&mut self, paths: &[PathBuf]) -> Took {
        let found = [is_scene as fn(&Path) -> bool, is_model, is_known]
            .iter()
            .find_map(|kind| {
                let file = paths.iter().find(|p| p.is_file() && kind(p));
                let folders = || paths.iter().filter(|p| p.is_dir());
                file.map(|p| (p.clone(), p.parent().unwrap_or(p).to_owned()))
                    .or_else(|| folders().find_map(|f| Some((search(f, kind)?, f.clone()))))
            });
        if let (None, Some(opened)) = (&found, at(&mut self.all, self.current)) {
            let mut left = SEARCH_LIMIT;
            let full = opened.missed.len() >= MISSED_LIMIT;
            let wanted = |p: &&PathBuf| {
                if full || opened.missed.is_empty() {
                    return full;
                }
                let mut names = Names::new();
                index(p, &mut names, &mut left);
                let found = |n: &String| names.contains_key(&plain(base(n)));
                opened.missed.iter().any(found)
            };
            let more: Vec<PathBuf> = paths.iter().filter(wanted).cloned().collect();
            if !more.is_empty() {
                opened.more.extend(more);
                opened.missed.clear();
                opened.names.take();
                return Took::More;
            }
        }
        // Any other file too: the page says why it cannot be opened.
        let other = || {
            let file = paths.first()?;
            Some((file.clone(), file.parent()?.to_owned()))
        };
        let Some((main, root)) = found.or_else(other) else {
            return Took::Nothing;
        };
        self.all.push(Opened {
            main,
            root,
            more: vec![],
            missed: vec![],
            names: RefCell::new(None),
            read: BTreeMap::new(),
            changing: None,
        });
        Took::Model
    }

    /// `path` is the path of the URL, already decoded.
    pub fn answer(&mut self, path: &str) -> Reply {
        let path = path.strip_prefix('/').unwrap_or(path);
        let Some(rest) = path.strip_prefix("open/") else {
            let path = if path.is_empty() { "index.html" } else { path };
            let found = inside(&self.page, &self.page, path);
            let packed = || inside(&self.page, &self.page, &format!("{path}.gz"));
            let packed = found.is_none().then(packed).flatten();
            let body = packed.and_then(|p| fs::read(p).ok());
            if let Some(body) = body.and_then(|b| lens3_packed_text::gunzip(&b).ok()) {
                return Reply {
                    status: 200,
                    mime: mime(Path::new(path)),
                    body,
                    elsewhere: vec![],
                };
            }
            return Reply::file(found);
        };
        if rest == "latest" {
            let Some(opened) = self.all.last() else {
                return Reply::empty(204);
            };
            let name = json_text(&file_name(&opened.main));
            let body = format!(r#"{{"id":{},"name":{name}}}"#, self.all.len());
            return Reply {
                status: 200,
                mime: "application/json",
                body: body.into(),
                elsewhere: vec![],
            };
        }
        let Some((id, name)) = rest.split_once('/') else {
            return Reply::empty(404);
        };
        let id = id.parse().unwrap_or(0);
        if name.is_empty() && at(&mut self.all, id).is_some() {
            self.current = id;
            for opened in &mut self.all {
                opened.names.take();
            }
        }
        let Some(opened) = at(&mut self.all, id) else {
            return Reply::empty(410);
        };
        if name.is_empty() {
            opened.missed.clear();
            return opened.answer(Some(opened.main.clone()));
        }
        let file = opened.find(name);
        let room = opened.missed.len() < MISSED_LIMIT;
        if file.is_none() && room && !opened.missed.iter().any(|n| n == name) {
            opened.missed.push(name.into());
        }
        let elsewhere = file.iter().filter(|(_, there)| !there);
        let elsewhere = elsewhere.map(|(p, _)| file_name(p)).collect();
        Reply {
            elsewhere,
            ..opened.answer(file.map(|(p, _)| p))
        }
    }

    /// The page is back at this file, after another one could not be opened: more files and
    /// changes are for it again.
    pub fn back_to(&mut self, id: usize) {
        if at(&mut self.all, id).is_some() {
            self.current = id;
        }
    }

    /// The name of the file with this id
    pub fn name(&self, id: usize) -> Option<String> {
        Some(file_name(&self.all.get(id.checked_sub(1)?)?.main))
    }

    /// Whether writing to `path` would replace the file with this id, or one that it refers to.
    /// Also under another name: a link to it, or with other capital letters.
    pub fn is_original(&self, id: usize, path: &Path) -> bool {
        let Some(opened) = id.checked_sub(1).and_then(|i| self.all.get(i)) else {
            return false;
        };
        let same = |p: &Path| stamp(p).map(|(_, _, same)| same);
        // Also while the file is away because another app is writing it
        let place = |p: &Path| Some((p.parent()?.canonicalize().ok()?, plain(&file_name(p))));
        let (file, at) = (same(path), place(path));
        let main = [(&opened.main, &None)];
        main.into_iter().chain(&opened.read).any(|(p, then)| {
            let then = then.map(|(_, _, same)| same);
            (at.is_some() && at == place(p)) || (file.is_some() && [same(p), then].contains(&file))
        })
    }

    /// The opened file, if it is called `name` and is one for Blender
    pub fn blend(&self, name: &str) -> Option<PathBuf> {
        let main = &self.all.get(self.current.checked_sub(1)?)?.main;
        // Blender counts its older copies behind the name, as in `scene.blend1`.
        let end = extension(main);
        let blend = end.trim_end_matches(|c: char| c.is_ascii_digit()) == "blend";
        (blend && file_name(main) == name).then(|| main.clone())
    }

    /// Whether the files of the model were written again. To be called again and again: it is true
    /// once, when they stay the same between two calls.
    pub fn changed(&mut self) -> bool {
        at(&mut self.all, self.current).is_some_and(Opened::changed)
    }
}

fn at(all: &mut [Opened], id: usize) -> Option<&mut Opened> {
    all.get_mut(id.checked_sub(1)?)
}

impl Opened {
    fn answer(&mut self, path: Option<PathBuf>) -> Reply {
        if let Some(path) = &path {
            self.read.insert(path.clone(), stamp(path));
        }
        // A file of the user is never a page or a script of the app, whatever its name says.
        Reply {
            mime: "application/octet-stream",
            ..Reply::file(path)
        }
    }

    /// The file that the model calls `name`: at that place, or else any file with the same file name
    /// in the folder (paths in models are often those of another computer). With it comes whether it
    /// is at that place.
    fn find(&self, name: &str) -> Option<(PathBuf, bool)> {
        let name = name.replace('\\', "/");
        if let Some(found) = inside(&self.root, self.main.parent()?, &name) {
            return Some((found, true));
        }
        let mut names = self.names.borrow_mut();
        let names = names.get_or_insert_with(|| {
            let (mut names, mut left) = (Names::new(), SEARCH_LIMIT);
            index(&self.root, &mut names, &mut left);
            self.more
                .iter()
                .for_each(|p| index(p, &mut names, &mut left));
            names
        });
        let found = names.get(&plain(base(&name)))?;
        let real = found.canonicalize().ok()?;
        let allowed = |p: &PathBuf| p.canonicalize().is_ok_and(|p| real.starts_with(p));
        let file = fs::symlink_metadata(found).is_ok_and(|m| m.is_file());
        (file && (allowed(&self.root) || self.more.iter().any(allowed))).then_some((real, false))
    }

    fn changed(&mut self) -> bool {
        // A file that was missing is there now. Only looked for in its place, which is quick.
        let folder = self.main.parent().unwrap_or(&self.root);
        let appeared = |n: &String| inside(&self.root, folder, &n.replace('\\', "/"));
        if let Some(at) = self.missed.iter().position(|n| appeared(n).is_some()) {
            self.missed.remove(at);
            return true;
        }
        let now: Vec<Stamp> = self.read.keys().map(|p| stamp(p)).collect();
        // Apps that replace a file take it away first.
        if now.iter().any(Option::is_none) || now.iter().eq(self.read.values()) {
            self.changing = None;
            return false;
        }
        if self.changing.as_ref() != Some(&now) {
            self.changing = Some(now);
            return false;
        }
        self.changing = None;
        for (old, new) in self.read.values_mut().zip(now) {
            *old = new;
        }
        true
    }
}

/// Points and caches often lie next to the model that they belong to.
fn is_scene(path: &Path) -> bool {
    is_model(path) && !matches!(extension(path).as_str(), "abc" | "pcd" | "xyz")
}

fn is_model(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "glb"
            | "gltf"
            | "vrm"
            | "obj"
            | "stl"
            | "ply"
            | "fbx"
            | "usd"
            | "usda"
            | "usdc"
            | "usdz"
            | "dae"
            | "3mf"
            | "bvh"
            | "vox"
            | "3ds"
            | "pmx"
            | "pmd"
            | "pcd"
            | "xyz"
            | "splat"
            | "spz"
            | "off"
            | "amf"
            | "wrl"
            | "wrz"
            | "vrml"
            | "x3d"
            | "x3dv"
            | "x3dz"
            | "x3dvz"
            | "abc"
            | "step"
            | "stp"
            | "iges"
            | "igs"
            | "3dm"
            | "fcstd"
            | "brep"
            | "brp"
            | "sldprt"
            | "sldasm"
            | "f3d"
            | "f3z"
            | "ipt"
            | "iam"
            | "catpart"
            | "catproduct"
            | "prt"
            | "asm"
            | "par"
            | "psm"
    )
}

/// Models that the page cannot open, but knows
fn is_known(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "max" | "ma" | "mb" | "c4d" | "ifc" | "blend" | "skp"
    )
}

/// `name` as seen from `folder`, if it is a file below `root`. Links that lead out are refused.
fn inside(root: &Path, folder: &Path, name: &str) -> Option<PathBuf> {
    let up = |c: Component| matches!(c, Component::RootDir | Component::Prefix(_));
    if Path::new(name).components().any(up) {
        return None;
    }
    let found = folder.join(name).canonicalize().ok()?;
    (found.starts_with(root.canonicalize().ok()?) && found.is_file()).then_some(found)
}

fn base(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn index(path: &Path, names: &mut Names, left: &mut usize) {
    let mut add = |file: PathBuf| {
        names.entry(plain(&file_name(&file))).or_insert(file);
    };
    if path.is_file() {
        return add(path.to_owned());
    }
    let mut folders = VecDeque::from([path.to_owned()]);
    while let Some(folder) = folders.pop_front() {
        let (mut files, mut below) = (vec![], vec![]);
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if *left == 0 {
                folders.clear();
                break;
            }
            *left -= 1;
            // Does not follow links
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => below.push(entry.path()),
                Ok(kind) if kind.is_file() => files.push(entry.path()),
                _ => {}
            }
        }
        files.sort();
        files.into_iter().for_each(&mut add);
        if *left > 0 {
            below.sort();
            folders.extend(below);
        }
    }
}

/// The first file below `root` that `wanted` takes. Nearest folders first, then by name.
fn search(root: &Path, wanted: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    let mut folders = VecDeque::from([root.to_owned()]);
    let mut left = SEARCH_LIMIT;
    while let Some(folder) = folders.pop_front() {
        let mut found: Option<PathBuf> = None;
        let mut below = vec![];
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            left = left.checked_sub(1)?;
            // Does not follow links
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                below.push(path);
            } else if kind.is_file()
                && wanted(&path)
                && found.as_ref().is_none_or(|first| path < *first)
            {
                found = Some(path);
            }
        }
        if found.is_some() {
            return found;
        }
        below.sort();
        folders.extend(below);
    }
    None
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// For comparing names: an accent may be a part of its letter or a sign of its own.
fn plain(name: &str) -> String {
    NSString::from_str(name)
        .precomposedStringWithCanonicalMapping()
        .to_string()
        .to_lowercase()
}

fn extension(path: &Path) -> String {
    // Creo counts its versions behind the name, as in `plate.prt.3`.
    let number = |e: &std::ffi::OsStr| e.as_encoded_bytes().iter().all(u8::is_ascii_digit);
    let path = match path.extension() {
        Some(e) if number(e) => Path::new(path.file_stem().unwrap_or_default()),
        _ => path,
    };
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

fn mime(path: &Path) -> &'static str {
    match extension(path).as_str() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

fn json_text(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// secret.png, page/index.html, models/{a.obj, tex/Wood.PNG, out.png -> ../secret.png}
    fn sample(test: &str) -> (PathBuf, Server) {
        let dir = std::env::temp_dir().join(format!("lens3-{test}-{}", std::process::id()));
        fs::create_dir_all(dir.join("page")).unwrap();
        fs::create_dir_all(dir.join("models/tex")).unwrap();
        for (name, body) in [
            ("secret.png", "secret"),
            ("page/index.html", "page"),
            ("models/a.obj", "obj"),
            ("models/tex/Wood.PNG", "wood"),
        ] {
            fs::write(dir.join(name), body).unwrap();
        }
        let _ = symlink("../secret.png", dir.join("models/out.png"));
        let mut server = Server::new(dir.join("page"));
        let took = server.open(&[dir.join("secret.png"), dir.join("models/a.obj")]);
        assert_eq!(took, Took::Model);
        assert_eq!(server.name(1).as_deref(), Some("a.obj"));
        (dir, server)
    }

    fn get(server: &mut Server, path: &str) -> (u16, String) {
        let r = server.answer(path);
        (r.status, String::from_utf8(r.body).unwrap())
    }

    #[test]
    fn serves_the_page_and_the_opened_file() {
        let (dir, mut server) = sample("page");
        assert_eq!(get(&mut server, "/"), (200, "page".into()));
        assert_eq!(
            get(&mut server, "/open/latest"),
            (200, r#"{"id":1,"name":"a.obj"}"#.into())
        );
        assert_eq!(get(&mut server, "/open/1/"), (200, "obj".into()));
        fs::write(dir.join("models/tex/page.html"), "<script>").unwrap();
        let file = server.answer("/open/1/tex/page.html");
        assert_eq!((file.status, file.mime), (200, "application/octet-stream"));
        assert_eq!(server.answer("/").mime, "text/html; charset=utf-8");
        let stored = [1, 4, 0, 0xfb, 0xff, b'w', b'a', b's', b'm'];
        let gz = [&[0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3][..], &stored, &[0; 8]].concat();
        fs::write(dir.join("page/part.wasm.gz"), gz).unwrap();
        let part = server.answer("/part.wasm");
        assert_eq!((part.status, part.mime), (200, "application/wasm"));
        assert_eq!(part.body, b"wasm");
        assert_eq!(
            get(&mut server, "/open/2/").0,
            410,
            "nothing was opened after it"
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_files_next_to_the_model() {
        let (dir, mut server) = sample("beside");
        for name in [
            "tex/Wood.PNG",
            "tex\\wood.png",
            "C:/art/wood.png",
            "../x/wood.png",
        ] {
            assert_eq!(
                get(&mut server, &format!("/open/1/{name}")),
                (200, "wood".into()),
                "{name}"
            );
        }
        let mut elsewhere = |name: &str| server.answer(&format!("/open/1/{name}")).elsewhere;
        assert!(elsewhere("tex\\Wood.PNG").is_empty());
        assert_eq!(elsewhere("C:/art/wood.png"), ["Wood.PNG"]);
        assert!(elsewhere("none.png").is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn never_leaves_the_folder() {
        let (dir, mut server) = sample("leave");
        let absolute = format!("/open/1/{}", dir.join("secret.png").display());
        for path in [
            "/open/1/../secret.png",
            "/open/1/out.png",
            "/../secret.png",
            &absolute,
        ] {
            assert_eq!(get(&mut server, path).0, 404, "{path}");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn opens_the_topmost_model_of_a_folder() {
        let (dir, mut server) = sample("folder");
        fs::create_dir_all(dir.join("set/a/deep")).unwrap();
        fs::create_dir_all(dir.join("set/tex")).unwrap();
        for name in ["set/a/deep/0.glb", "set/a/2.gltf", "set/a/1.vrm"] {
            fs::write(dir.join(name), name).unwrap();
        }
        // Next to a model, points are not what is meant.
        fs::write(dir.join("set/a/0.xyz"), "0 0 0").unwrap();
        // "が" as two characters on the disk and as one in the model
        fs::write(dir.join("set/tex/か\u{3099}.png"), "ga").unwrap();
        assert_eq!(server.open(&[dir.join("set")]), Took::Model);
        assert_eq!(server.name(2).as_deref(), Some("1.vrm"));
        assert_eq!(get(&mut server, "/open/2/../tex/が.png").1, "ga");
        assert_eq!(get(&mut server, "/open/2/C:/が.PNG").1, "ga");
        assert_eq!(get(&mut server, "/open/2/../../secret.png").0, 404);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn takes_files_that_the_model_misses() {
        let (dir, mut server) = sample("more");
        fs::create_dir_all(dir.join("else")).unwrap();
        fs::write(dir.join("else/skin.png"), "skin").unwrap();
        let skin = [dir.join("else/skin.png")];
        get(&mut server, "/open/1/");
        assert_eq!(get(&mut server, "/open/1/tex/Skin.png").0, 404);
        assert_eq!(server.open(&skin), Took::More);
        assert_eq!(get(&mut server, "/open/1/tex/Skin.png").1, "skin");
        // Nothing is missing now, so it is opened, for the page to say what is wrong with it.
        assert_eq!(server.open(&skin), Took::Model);
        assert_eq!(server.name(2).as_deref(), Some("skin.png"));
        assert_eq!(server.open(&[]), Took::Nothing);

        fs::write(dir.join("else/coat.png"), "coat").unwrap();
        get(&mut server, "/open/2/");
        assert_eq!(get(&mut server, "/open/1/tex/Coat.png").0, 404);
        server.back_to(1);
        server.back_to(9);
        assert_eq!(server.open(&[dir.join("else/coat.png")]), Took::More);
        assert_eq!(get(&mut server, "/open/1/tex/Coat.png").1, "coat");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn looks_through_the_folders_once_for_many_names() {
        let (dir, mut server) = sample("vain");
        get(&mut server, "/open/1/");
        let elsewhere = "/open/1/C:/art/wood.png";
        assert_eq!(get(&mut server, elsewhere).0, 200);
        for n in 0..3 * MISSED_LIMIT {
            assert_eq!(get(&mut server, &format!("/open/1/no{n}.png")).0, 404);
        }
        assert_eq!(server.all[0].missed.len(), MISSED_LIMIT);
        assert_eq!(get(&mut server, elsewhere).0, 200);
        fs::write(dir.join("models/tex/late.png"), "late").unwrap();
        assert_eq!(get(&mut server, "/open/1/C:/art/late.png").0, 404);
        get(&mut server, "/open/1/");
        assert_eq!(get(&mut server, "/open/1/C:/art/late.png").0, 200);
        fs::remove_file(dir.join("models/tex/late.png")).unwrap();
        symlink(dir.join("secret.png"), dir.join("models/tex/late.png")).unwrap();
        assert_eq!(get(&mut server, "/open/1/C:/art/late.png").0, 404, "a link");
        assert_eq!(get(&mut server, "/open/1/art/no0.png").0, 404);
        fs::create_dir_all(dir.join("else")).unwrap();
        fs::write(dir.join("else/no0.png"), "found").unwrap();
        assert_eq!(server.open(&[dir.join("else")]), Took::More);
        assert_eq!(get(&mut server, "/open/1/art/no0.png").1, "found");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tells_once_when_a_file_was_written_again() {
        let (dir, mut server) = sample("again");
        let look = |server: &mut Server| [0; 4].map(|_| server.changed());
        assert_eq!(look(&mut server), [false; 4], "nothing was read");
        get(&mut server, "/open/1/");
        get(&mut server, "/open/1/tex/Wood.PNG");
        get(&mut server, "/open/1/new.png");
        assert_eq!(look(&mut server), [false; 4], "nothing was written");
        fs::write(dir.join("models/tex/Wood.PNG"), "other wood").unwrap();
        assert_eq!(look(&mut server), [false, true, false, false]);
        // Still being written at the second look
        fs::write(dir.join("models/a.obj"), "half").unwrap();
        assert!(!server.changed());
        fs::write(dir.join("models/a.obj"), "the whole").unwrap();
        assert_eq!(look(&mut server), [false, true, false, false]);
        fs::remove_file(dir.join("models/a.obj")).unwrap();
        assert_eq!(look(&mut server), [false; 4], "taken away");
        fs::write(dir.join("models/a.obj"), "back").unwrap();
        assert_eq!(look(&mut server), [false, true, false, false]);
        fs::write(dir.join("models/new.png"), "new").unwrap();
        assert_eq!(look(&mut server), [true, false, false, false]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn gives_blender_only_the_opened_file() {
        let (dir, mut server) = sample("blend");
        assert_eq!(server.blend("a.obj"), None);
        fs::write(dir.join("models/a.blend"), "BLENDER").unwrap();
        let file = dir.join("models/a.blend");
        server.open(std::slice::from_ref(&file));
        assert_eq!(server.blend("a.blend"), None, "the page did not take it");
        get(&mut server, "/open/2/");
        assert_eq!(server.blend("a.blend"), Some(file));
        assert_eq!(server.blend("../a.blend"), None);
        assert_eq!(server.blend("b.blend"), None);
        let copy = dir.join("models/a.blend1");
        fs::write(&copy, "BLENDER").unwrap();
        server.open(std::slice::from_ref(&copy));
        get(&mut server, "/open/3/");
        assert_eq!(server.blend("a.blend1"), Some(copy));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stays_with_the_older_file_until_the_page_takes_the_next() {
        let (dir, mut server) = sample("stay");
        get(&mut server, "/open/1/");
        fs::write(dir.join("models/b.obj"), "other").unwrap();
        server.open(&[dir.join("models/b.obj")]);
        assert_eq!(get(&mut server, "/open/1/tex/Wood.PNG").1, "wood");
        fs::write(dir.join("models/a.obj"), "again").unwrap();
        assert_eq!([0; 3].map(|_| server.changed()), [false, true, false]);
        assert_eq!(get(&mut server, "/open/2/").1, "other");
        fs::write(dir.join("models/a.obj"), "and again").unwrap();
        assert_eq!([0; 3].map(|_| server.changed()), [false; 3]);
        assert_eq!([server.name(0), server.name(3)], [None, None]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn knows_the_original_by_every_name() {
        let (dir, mut server) = sample("original");
        let models = dir.join("models");
        get(&mut server, "/open/1/");
        get(&mut server, "/open/1/tex/Wood.PNG");
        symlink("a.obj", models.join("link.glb")).unwrap();
        symlink(&models, dir.join("folder")).unwrap();
        fs::hard_link(models.join("a.obj"), dir.join("hard.glb")).unwrap();
        fs::write(models.join("copy.obj"), "obj").unwrap();
        let is = |path: &str| server.is_original(1, &dir.join(path));
        for path in [
            "models/a.obj",
            "models/tex/../a.obj",
            "models/A.OBJ",
            "models/link.glb",
            "folder/a.obj",
            "hard.glb",
            "models/tex/Wood.PNG",
        ] {
            assert!(is(path), "{path}");
        }
        for path in ["models/copy.obj", "models/a-edited.glb", "no/a.obj"] {
            assert!(!is(path), "{path}");
        }
        fs::rename(models.join("a.obj"), dir.join("moved.obj")).unwrap();
        assert!(is("moved.obj"), "it got another name");
        assert!(is("models/a.obj"), "it is away for a moment");
        assert!(!server.is_original(2, &dir.join("moved.obj")));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn has_nothing_before_a_file_is_opened() {
        assert_eq!(
            Server::new("/nowhere".into()).answer("/open/latest").status,
            204
        );
    }
}
