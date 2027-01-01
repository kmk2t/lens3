//! Has the Blender of this Mac turn a .blend file into a GLB. Nothing else reads all of that format.

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::ns_string;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SCRIPT: &str = include_str!("blender.py");

/// How often a running Blender is looked at
const LOOK: Duration = Duration::from_millis(50);

/// The program inside the Blender that macOS would open
pub fn find() -> Option<PathBuf> {
    #[cfg(feature = "probe")]
    if let Some(path) = std::env::var_os("MIRU3D_PROBE_BLENDER") {
        return Some(PathBuf::from(path)).filter(|p| p.is_file());
    }
    let id = ns_string!("org.blenderfoundation.blender");
    let app = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(id)?;
    let program = Path::new(&app.path()?.to_string()).join("Contents/MacOS/Blender");
    program.is_file().then_some(program)
}

/// What the signature of a Blender has to be: its name, and the certificate that Apple gave to the
/// Blender Foundation for apps outside of the App Store
const MAKER: &str = "=identifier \"org.blenderfoundation.blender\" and anchor apple generic \
    and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
    and certificate leaf[field.1.2.840.113635.100.6.1.13] exists \
    and certificate leaf[subject.OU] = \"68UA947AUU\"";

/// Whether the app that `program` is in is as the Blender Foundation signed it. Any app can say that
/// it is Blender, and macOS may choose that one. `None` when it was stopped.
fn is_signed(program: &Path, stop: &AtomicBool) -> io::Result<Option<bool>> {
    let app = program
        .ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"));
    let check = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict", "-R", MAKER])
        .arg(app.unwrap_or(program))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    wait(check, stop)
}

/// The start of the names of the folders that Blender writes to
const FOLDER: &str = "miru3d-blender-";

/// Takes away what is left of an app that could not do so itself.
pub fn tidy() {
    for entry in fs::read_dir(std::env::temp_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name();
        let pid = name.to_str().and_then(|n| n.strip_prefix(FOLDER));
        let pid = pid.and_then(|n| n.split('-').next()?.parse::<i32>().ok());
        let Some(pid) = pid.filter(|p| *p as u32 != std::process::id()) else {
            continue;
        };
        if NSRunningApplication::runningApplicationWithProcessIdentifier(pid).is_none() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// A Blender at work. Dropping this stops it, and waits until it is gone, and its files with it.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub struct Made {
    pub glb: Vec<u8>,
    /// The names of the files in it that are from outside of the folder of the scene
    pub elsewhere: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// It is not as the Blender Foundation signed it, and was not started.
    Unsigned,
    /// What Blender said
    Said(String),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Failure {
        Failure::Said(e.to_string())
    }
}

/// `trusted` is whether the user wants this Blender, whoever signed it. `done` is called on another
/// thread, and not at all when it was stopped before.
pub fn start(
    blender: &Path,
    trusted: bool,
    file: &Path,
    done: impl FnOnce(Result<Made, Failure>) + Send + 'static,
) -> Running {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let (blender, file) = (blender.to_owned(), file.to_owned());
    let thread = thread::spawn(move || {
        let signed = if trusted {
            Ok(Some(true))
        } else {
            is_signed(&blender, &stopped)
        };
        let result = match signed {
            Ok(Some(true)) => convert(&blender, &file, &stopped),
            Ok(Some(false)) => Err(Failure::Unsigned),
            Ok(None) => Ok(None),
            Err(e) => Err(e.into()),
        };
        if let Some(result) = result.transpose() {
            done(result);
        }
    });
    Running {
        stop,
        thread: Some(thread),
    }
}

/// `None` when it was stopped
fn convert(blender: &Path, file: &Path, stop: &AtomicBool) -> Result<Option<Made>, Failure> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{FOLDER}{}-{count}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let result = fs::create_dir(&folder).and_then(|()| run(blender, file, &folder, stop));
    let output = match result {
        Ok(Some(true)) => made(&folder)
            .map(Some)
            .map_err(|_| Failure::Said(said(&folder))),
        Ok(Some(false)) => Err(Failure::Said(said(&folder))),
        Ok(None) => Ok(None),
        Err(e) => Err(e.into()),
    };
    let _ = fs::remove_dir_all(&folder);
    output
}

fn made(folder: &Path) -> io::Result<Made> {
    let names = fs::read(folder.join("scene.glb.elsewhere"))?;
    Ok(Made {
        glb: fs::read(folder.join("scene.glb"))?,
        elsewhere: String::from_utf8_lossy(&names)
            .lines()
            .map(String::from)
            .collect(),
    })
}

/// Whether it went well
fn run(blender: &Path, file: &Path, folder: &Path, stop: &AtomicBool) -> io::Result<Option<bool>> {
    let log = File::create(folder.join("log"))?;
    let child = Command::new(blender)
        // Without the settings and add-ons of the user, and without the scripts in the file
        .args(["--background", "--factory-startup", "--disable-autoexec"])
        .args(["--python-exit-code", "1", "--python-expr", SCRIPT, "--"])
        .args([file, &folder.join("scene.glb")])
        .current_dir(folder)
        // It leaves files of its own there when it is stopped.
        .env("TMPDIR", folder)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .spawn()?;
    wait(child, stop)
}

/// Whether it went well. `None` when it was stopped: there is no limit for the time, because a large
/// scene may take long, so it is the user who ends one that hangs.
fn wait(mut child: Child, stop: &AtomicBool) -> io::Result<Option<bool>> {
    loop {
        if stop.load(Ordering::Relaxed) {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status.success()));
        }
        thread::sleep(LOOK);
    }
}

/// The last thing that Blender said about an error
fn said(folder: &Path) -> String {
    let log = fs::read(folder.join("log")).unwrap_or_default();
    let log = String::from_utf8_lossy(&log);
    let line = log.lines().rev().find(|l| l.contains("Error"));
    line.unwrap_or("Blender stopped without a reason").into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use miru3d_core::gltf::Loader;
    use std::sync::mpsc;

    /// `None` on a machine without Blender
    fn open(file: &Path) -> Option<Result<Made, String>> {
        let Some(blender) = find() else {
            eprintln!("skipped: there is no Blender");
            return None;
        };
        let (send, receive) = mpsc::channel();
        let _running = start(&blender, false, file, move |r| send.send(r).unwrap());
        Some(receive.recv().unwrap().map_err(|e| match e {
            Failure::Said(text) => text,
            Failure::Unsigned => panic!("the Blender of this machine is not signed"),
        }))
    }

    /// A program that does not stop by itself, and that nobody signed
    fn endless(name: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let program = std::env::temp_dir().join(format!("miru3d-{name}-{}", std::process::id()));
        fs::write(&program, "#!/bin/sh\ntouch \"$0.ran\"\nexec sleep 60\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    #[test]
    fn does_not_start_what_the_blender_foundation_did_not_sign() {
        let program = endless("unsigned");
        // The other one is signed, but by Apple.
        for blender in [&program, Path::new("/bin/cat")] {
            let (send, receive) = mpsc::channel();
            let _running = start(blender, false, Path::new("/dev/null"), move |r| {
                send.send(r.err()).unwrap()
            });
            assert_eq!(receive.recv().unwrap(), Some(Failure::Unsigned));
        }
        assert!(!program.with_extension("ran").exists());
        fs::remove_file(&program).unwrap();
    }

    #[test]
    fn names_what_is_from_outside_of_the_folder() {
        let Some(blender) = find() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("miru3d-elsewhere-{}", std::process::id()));
        fs::create_dir_all(dir.join("scene/tex")).unwrap();
        let image = fixture("outside/images/four colors.png");
        for name in ["scene/tex/own", "private", "sky", "packed"] {
            fs::copy(&image, dir.join(format!("{name}.png"))).unwrap();
        }
        let made = Command::new(blender)
            .args(["--background", "--factory-startup"])
            .args(["--python-exit-code", "1"])
            .args(["--python-expr", include_str!("../tests/elsewhere.py"), "--"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let made = open(&dir.join("scene/a.blend")).unwrap().unwrap();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(made.elsewhere, ["private.png"]);
        let scene = Loader::new(made.glb).unwrap().finish().unwrap();
        assert_eq!(scene.images.len(), 3, "all of them are shown");
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name)
    }

    #[test]
    fn opens_the_tube_and_leaves_its_script_alone() {
        // The script in it would put a large box into the scene.
        let Some(glb) = open(&fixture("tube.blend")) else {
            return;
        };
        let load = |glb| Loader::new(glb).unwrap().finish().unwrap();
        let glb = glb.unwrap();
        assert!(glb.elsewhere.is_empty());
        let ours = load(glb.glb);
        let theirs = load(fs::read(fixture("tube.glb")).unwrap());
        assert_eq!(ours.counts(), theirs.counts());
        assert_eq!(ours.bone_count(), 2);
        assert_eq!(ours.animations.len(), 1);
        assert_eq!(ours.images.len(), 1);
        let long = |s: &miru3d_core::scene::Scene| s.animations[0].duration;
        assert!((long(&ours) - long(&theirs)).abs() < 1e-3);
        for time in [None, Some((0, 0.5)), Some((0, 1.0))] {
            let (a, b) = (
                ours.bounds(&ours.pose(time)),
                theirs.bounds(&theirs.pose(time)),
            );
            let off = (a.0 - b.0).abs().max((a.1 - b.1).abs()).max_element();
            assert!(off < 1e-3, "{time:?}: {a:?} {b:?}");
        }
    }

    #[test]
    fn shows_what_geometry_nodes_place() {
        let Some(blender) = find() else {
            return;
        };
        let file = std::env::temp_dir().join(format!("miru3d-nodes-{}.blend", std::process::id()));
        let made = Command::new(blender)
            .args([
                "--background",
                "--factory-startup",
                "--python-exit-code",
                "1",
            ])
            .args(["--python-expr", include_str!("../tests/nodes.py"), "--"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let glb = open(&file).unwrap().unwrap().glb;
        fs::remove_file(&file).unwrap();
        let s = Loader::new(glb).unwrap().finish().unwrap();
        // 4 boxes on a mesh, and 4 on a curve
        assert_eq!(s.counts(), [0, 0, 8 * 12]);
    }

    #[test]
    fn takes_away_what_is_left() {
        let folder = |pid: u32| std::env::temp_dir().join(format!("{FOLDER}{pid}-tidy"));
        // No process has a number that large.
        let (gone, own) = (folder(99_999_999), folder(std::process::id()));
        for f in [&gone, &own] {
            fs::create_dir_all(f.join("blender_x")).unwrap();
        }
        tidy();
        assert!(!gone.exists() && own.exists());
        fs::remove_dir_all(own).unwrap();
    }

    #[test]
    fn says_why_a_broken_file_does_not_open() {
        let file = std::env::temp_dir().join(format!("miru3d-broken-{}.blend", std::process::id()));
        fs::write(&file, "BLENDER-v405 and nothing else").unwrap();
        let result = open(&file);
        fs::remove_file(&file).unwrap();
        if let Some(result) = result {
            assert!(result.err().unwrap().contains("Error"));
        }
    }

    #[test]
    fn stops_when_nobody_waits_any_more() {
        let null = Path::new("/dev/null");
        drop(start(Path::new("/bin/cat"), true, null, |_| {}));
        let (send, receive) = mpsc::channel::<()>();
        let program = endless("waits");
        let running = start(&program, true, null, move |_| drop(send));
        let ran = program.with_extension("ran");
        while !ran.exists() {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(receive.try_recv(), Err(mpsc::TryRecvError::Empty));
        drop(running);
        assert_eq!(receive.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        fs::remove_file(&program).unwrap();
        fs::remove_file(&ran).unwrap();
    }
}
