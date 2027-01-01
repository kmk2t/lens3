use miru3d_core::gltf::Loader;
use miru3d_import_mesh::{
    Code, Converted, Failure, Limits, convert_file, convert_file_within, convert_with,
    convert_within,
};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("miru3d-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (from, to) in files {
        let to = dir.join(to);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(fixtures().join(from), to).unwrap();
    }
    dir
}

fn triangles(glb: Vec<u8>) -> usize {
    let scene = Loader::new(glb).unwrap().finish().unwrap();
    let indices = scene.primitives.iter().map(|p| p.geometry.indices.len());
    indices.sum::<usize>() / 3
}

#[test]
fn an_obj_file_becomes_a_glb_with_its_material() {
    let done = convert_file(fixtures().join("tube.obj")).unwrap();
    assert_eq!(done.format, "OBJ");
    assert!(!done.unit);
    let with_material = done.glb.len();
    assert!(triangles(done.glb) > 0);

    let dir = folder("alone", &[("tube.obj", "tube.obj")]);
    let alone = convert_file(dir.join("tube.obj")).unwrap();
    assert!(alone.glb.len() < with_material);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn files_in_folders_below_the_model_are_read_also_by_a_way_around() {
    let files = [("tube.obj", "tube.obj"), ("tube.mtl", "mat/tube.mtl")];
    let dir = folder("below", &files);
    let obj = std::fs::read_to_string(dir.join("tube.obj")).unwrap();
    let alone = convert_file(dir.join("tube.obj")).unwrap().glb.len();
    let obj = obj.replace("mtllib tube.mtl", "mtllib mat/../mat/tube.mtl");
    std::fs::write(dir.join("tube.obj"), obj).unwrap();
    assert!(convert_file(dir.join("tube.obj")).unwrap().glb.len() > alone);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn nothing_outside_the_folder_of_the_model_is_read() {
    let files = [("tube.obj", "in/tube.obj"), ("tube.mtl", "tube.mtl")];
    let dir = folder("outside", &files);
    let model = dir.join("in/tube.obj");
    let alone = convert_file(&model).unwrap().glb;

    let obj = std::fs::read_to_string(&model).unwrap();
    std::fs::write(&model, obj.replace("mtllib tube.mtl", "mtllib ../tube.mtl")).unwrap();
    assert_eq!(convert_file(&model).unwrap().glb, alone);

    let outside = dir.join("tube.mtl").canonicalize().unwrap();
    let absolute = format!("mtllib {}", outside.to_str().unwrap());
    std::fs::write(&model, obj.replace("mtllib tube.mtl", &absolute)).unwrap();
    assert_eq!(convert_file(&model).unwrap().glb, alone);

    std::fs::write(&model, &obj).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("in/tube.mtl")).unwrap();
    assert_eq!(convert_file(&model).unwrap().glb, alone);
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_model_that_is_a_link_has_the_name_and_the_folder_of_the_link() {
    let files = [("tube.obj", "far/data"), ("tube.mtl", "far/tube.mtl")];
    let dir = folder("link", &files);
    std::fs::create_dir_all(dir.join("near")).unwrap();
    std::os::unix::fs::symlink(dir.join("far/data"), dir.join("near/tube.obj")).unwrap();
    let alone = convert_file(dir.join("near/tube.obj")).unwrap();
    assert_eq!(alone.format, "OBJ");

    std::fs::copy(fixtures().join("tube.mtl"), dir.join("near/paint")).unwrap();
    std::os::unix::fs::symlink(dir.join("near/paint"), dir.join("near/tube.mtl")).unwrap();
    let whole = convert_file(dir.join("near/tube.obj")).unwrap();
    assert!(whole.glb.len() > alone.glb.len());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_failure_has_a_code() {
    let e = convert_file(Path::new("there/is/no/such.obj")).unwrap_err();
    assert_eq!(e.code, Code::Read);
    let e = convert_with("empty.stl", |_| Some(vec![])).unwrap_err();
    assert_eq!(e.code, Code::Truncated);
    assert!(e.to_string().starts_with("truncated: "));
}

#[test]
fn files_from_anywhere_are_asked_for_by_name() {
    let mut asked = vec![];
    let done = convert_with("tube.obj", |name| {
        asked.push(name.to_string());
        std::fs::read(fixtures().join(name)).ok()
    });
    assert!(triangles(done.unwrap().glb) > 0);
    assert_eq!(asked, ["tube.obj", "tube.mtl"]);
}

/// An OBJ that names itself `count` times, in small and capital letters. Where names are the same
/// in both, that is one file.
fn names_itself(count: usize) -> String {
    let name = |i: usize| -> String {
        let letter = |(at, c): (usize, char)| match i >> at & 1 {
            1 => c.to_ascii_uppercase(),
            _ => c,
        };
        "abcdefghij".chars().enumerate().map(letter).collect()
    };
    let names = (0..count).map(|i| format!("mtllib {}.obj\n", name(i)));
    names.collect::<String>() + "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n"
}

#[test]
fn one_file_under_many_names_is_not_read_without_an_end() {
    let obj = names_itself(1024);
    let read = |limits: &Limits| {
        let mut opened = 0;
        let done = convert_within("abcdefghij.obj", limits, |_| {
            opened += 1;
            Some(obj.as_bytes())
        });
        (done.map(|_| ()).map_err(|e| e.code), opened)
    };
    assert_eq!(read(&Limits::default()), (Ok(()), 1024));
    assert_eq!(read(&Limits::untrusted()), (Err(Code::TooLarge), 1));

    let mut limits = Limits::untrusted();
    limits.files = 0;
    assert_eq!(read(&limits), (Err(Code::TooLarge), 0));

    // The names are allowed here, but not all that is in the files.
    limits.files = 2000;
    limits.bytes = obj.len() as u64 * 10;
    assert_eq!(read(&limits), (Err(Code::TooLarge), 11));
}

#[test]
fn no_more_is_read_than_there_is_room_for() {
    struct Endless(u64);
    impl std::io::Read for &mut Endless {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            to.fill(b'\n');
            self.0 += to.len() as u64;
            Ok(to.len())
        }
    }
    let mut limits = Limits::untrusted();
    limits.bytes = 1000;
    let mut endless = Endless(0);
    let mut from = Some(&mut endless);
    let done = convert_within("a.obj", &limits, |_| from.take());
    assert_eq!(done.unwrap_err().code, Code::TooLarge);
    assert_eq!(endless.0, 1001);

    let dir = folder("room", &[("tube.obj", "tube.obj")]);
    let size = std::fs::metadata(dir.join("tube.obj")).unwrap().len();
    limits.bytes = size;
    assert!(convert_file_within(dir.join("tube.obj"), &limits).is_ok());
    limits.bytes = size - 1;
    let done = convert_file_within(dir.join("tube.obj"), &limits);
    assert_eq!(done.unwrap_err().code, Code::TooLarge);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Fails the test when it takes longer than any of these files should.
#[cfg(unix)]
fn soon(path: PathBuf) -> Result<Converted, Failure> {
    let (to, from) = std::sync::mpsc::channel();
    std::thread::spawn(move || to.send(convert_file(path)));
    let time = std::time::Duration::from_secs(20);
    from.recv_timeout(time).expect("it waits for the file")
}

#[cfg(unix)]
#[test]
fn a_pipe_or_a_device_fails_and_is_not_waited_for() {
    let dir = folder("pipe", &[("tube.obj", "tube.obj")]);
    let pipe = |name: &str| {
        let mut make = std::process::Command::new("mkfifo");
        assert!(make.arg(dir.join(name)).status().unwrap().success());
    };
    pipe("tube.mtl");
    pipe("pipe.obj");
    std::os::unix::fs::symlink("/dev/zero", dir.join("zero.obj")).unwrap();
    for name in ["tube.obj", "pipe.obj", "zero.obj"] {
        let e = soon(dir.join(name)).unwrap_err();
        assert_eq!(e.code, Code::Read, "{name}");
        assert!(e.detail.ends_with("this is not a plain file"), "{e}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_model_from_someone_else_is_not_a_link_out_of_its_folder() {
    use std::os::unix::fs::symlink;
    let dir = folder(
        "away",
        &[("tube.obj", "far/tube.obj"), ("tube.obj", "in/a.obj")],
    );
    symlink(dir.join("far/tube.obj"), dir.join("in/out.obj")).unwrap();
    symlink(dir.join("in/a.obj"), dir.join("in/near.obj")).unwrap();
    let mut limits = Limits::untrusted();
    assert!(convert_file_within(dir.join("in/near.obj"), &limits).is_ok());
    let e = convert_file_within(dir.join("in/out.obj"), &limits).unwrap_err();
    assert_eq!(e.code, Code::Read);
    limits.links = true;
    assert!(convert_file_within(dir.join("in/out.obj"), &limits).is_ok());
    assert!(convert_file(dir.join("in/out.obj")).is_ok());
    std::fs::remove_dir_all(dir).unwrap();
}
