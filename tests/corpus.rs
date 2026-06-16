//! Corpus tests: every file under `tests/corpus/` must parse, round-trip
//! byte-for-byte, and produce no lenient warnings.
//!
//! For a format without a specification, the corpus *is* the specification.

use std::fs;
use std::path::PathBuf;

use surge_profile::Profile;

fn corpus_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("corpus dir exists")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|e| e == "conf" || e == "dconf")
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "corpus should not be empty");
    files
}

#[test]
fn corpus_round_trips_byte_for_byte() {
    for path in corpus_files() {
        let src = fs::read_to_string(&path).unwrap();
        let profile = Profile::parse(&src)
            .unwrap_or_else(|e| panic!("{}: parse failed: {e}", path.display()));
        assert_eq!(
            profile.to_string(),
            src,
            "{}: did not round-trip byte-for-byte",
            path.display()
        );
    }
}

#[test]
fn corpus_has_no_lenient_warnings() {
    for path in corpus_files() {
        let src = fs::read_to_string(&path).unwrap();
        let (_, warnings) = Profile::parse_lenient(&src);
        assert!(
            warnings.is_empty(),
            "{}: unexpected warnings: {warnings:?}",
            path.display()
        );
    }
}

#[test]
fn corpus_reparse_is_idempotent() {
    for path in corpus_files() {
        let src = fs::read_to_string(&path).unwrap();
        let once = Profile::parse(&src).unwrap();
        let twice = Profile::parse(&once.to_string()).unwrap();
        assert_eq!(once, twice, "{}: not idempotent", path.display());
    }
}
