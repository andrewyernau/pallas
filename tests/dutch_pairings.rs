//! Plays again tournaments paired by bbpPairings 6.0, an independent implementation of the 2026
//! Dutch rules, and checks that Pallas makes the same pairings in every round.
//!
//! The fixtures are a small sample. To check a larger set, put the TRF files in a directory and
//! run `PALLAS_TRF_DIR=/path cargo test --release --test dutch_pairings`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{TrfTournament, replay};

fn trf_files(directory: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "trf"))
        .collect();
    files.sort();
    files
}

#[test]
fn makes_the_same_pairings_as_bbp_pairings() {
    let directory = match std::env::var("PALLAS_TRF_DIR") {
        Ok(directory) => PathBuf::from(directory),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
    };
    let files = trf_files(&directory);
    assert!(!files.is_empty());

    let next_file = AtomicUsize::new(0);
    let failures = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads.div_ceil(2) {
            scope.spawn(|| {
                while let Some(file) = files.get(next_file.fetch_add(1, Ordering::Relaxed)) {
                    let text = std::fs::read_to_string(file).unwrap();
                    if let Err(problem) = replay(&TrfTournament::parse(&text)) {
                        failures.fetch_add(1, Ordering::Relaxed);
                        eprintln!("{}: {problem}", file.display());
                    }
                }
            });
        }
    });
    let failures = failures.into_inner();
    assert_eq!(
        failures,
        0,
        "{failures} of {} tournaments differ",
        files.len()
    );
}
