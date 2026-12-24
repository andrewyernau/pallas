//! Checks the tie-breaks against TieBreakServer, the reference implementation of the FIDE
//! Technical Commission. Each `.tb` file holds the values it gives for the `.trf` with the same
//! name. PALLAS_TRF_DIR works like in `dutch_pairings`.

mod common;

use std::path::{Path, PathBuf};

use common::{TrfTournament, replay, tie_break_differences};

#[test]
fn gives_the_same_values_as_tie_break_server() {
    let directory = match std::env::var("PALLAS_TRF_DIR") {
        Ok(directory) => PathBuf::from(directory),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
    };
    let mut checked = 0;
    let mut differences = 0;
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "tb") {
            continue;
        }
        let trf = std::fs::read_to_string(path.with_extension("trf")).unwrap();
        let tournament = replay(&TrfTournament::parse(&trf)).unwrap();
        let values = std::fs::read_to_string(&path).unwrap();
        for difference in tie_break_differences(&tournament, &values) {
            eprintln!("{}: {difference}", path.display());
            differences += 1;
        }
        checked += 1;
    }
    assert!(checked > 0);
    assert_eq!(differences, 0);
}
