//! CAD files from someone else: one that the reader does not expect, and the limits. This is a
//! process of its own, as it sets the hook for panics.

use lens3_import_solidedge as solidedge;
use solidedge::{Code, Converted, Failure, Limits};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

static TOLD: AtomicUsize = AtomicUsize::new(0);

#[test]
fn a_panic_of_a_reader_is_a_broken_file_and_prints_nothing() {
    std::panic::set_hook(Box::new(|_| {
        TOLD.fetch_add(1, SeqCst);
    }));
    let mut bytes = std::fs::read(fixtures().join("bracket.par")).unwrap();
    // The reader cuts a text here, in the middle of a letter.
    bytes[1544] = 0;
    bytes[1546] = 128;
    for _ in 0..2 {
        let e = solidedge::convert_with("a.par", |_| Some(bytes.clone())).unwrap_err();
        assert_eq!(e.code, Code::Broken);
        assert!(e.detail.contains("did not expect"), "{e}");
    }
    assert_eq!(TOLD.load(SeqCst), 0);
    // The panics of others are told as before, and the next file opens.
    assert!(std::thread::spawn(|| panic!("mine")).join().is_err());
    assert_eq!(TOLD.load(SeqCst), 1);
    assert!(solidedge::convert_file(fixtures().join("bracket.par")).is_ok());
}

type Within = fn(PathBuf, &Limits) -> Result<Converted, Failure>;

#[test]
fn cad_files_open_within_the_limits_for_others_and_fail_within_none() {
    let all: [(&str, Within); 8] = [
        ("bracket.step", |p, l| {
            lens3_import_step::convert_file_within(p, l)
        }),
        ("bracket.igs", |p, l| {
            lens3_import_iges::convert_file_within(p, l)
        }),
        ("bracket.3dm", |p, l| {
            lens3_import_3dm::convert_file_within(p, l)
        }),
        ("bracket.FCStd", |p, l| {
            lens3_import_freecad::convert_file_within(p, l)
        }),
        ("bracket.sldprt", |p, l| {
            lens3_import_solidworks::convert_file_within(p, l)
        }),
        ("bracket.f3d", |p, l| {
            lens3_import_fusion::convert_file_within(p, l)
        }),
        ("bracket.prt", |p, l| {
            lens3_import_nx::convert_file_within(p, l)
        }),
        ("bracket.par", |p, l| solidedge::convert_file_within(p, l)),
    ];
    for (name, convert) in all {
        let path = || fixtures().join(name);
        let whole = convert(path(), &Limits::default()).unwrap();
        let same = convert(path(), &Limits::untrusted()).unwrap();
        assert!(whole.glb == same.glb, "{name}");
        let mut none = Limits::untrusted();
        none.memory = 10_000;
        let e = convert(path(), &none).unwrap_err();
        assert_eq!(e.code, Code::TooLarge, "{name}: {e}");
    }
}
