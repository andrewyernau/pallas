//! Checks the tie-breaks against TieBreakServer, the reference implementation of the FIDE
//! Technical Commission. Each `.tb` file holds the values it gives for the `.trf` with the same
//! name. The first line has the codes of the tie-breaks, and then there is one line per player.
//! For the direct encounter it has the rank of the player when it is the only tie-break.
//! PALLAS_TRF_DIR works like in `dutch_pairings`.

mod common;

use std::path::{Path, PathBuf};

use common::{TrfTournament, replay};
use pallas::engine::standings::standings;
use pallas::model::tie_breaks::TieBreak;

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
        let expected = std::fs::read_to_string(&path).unwrap();
        let mut lines = expected.lines();
        let codes: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let expected: Vec<Vec<f64>> = lines
            .map(|line| {
                line.split_whitespace()
                    .map(|v| v.parse().unwrap())
                    .collect()
            })
            .collect();

        for (column, code) in codes.iter().enumerate() {
            let tie_break = TieBreak::from_code(code).unwrap();
            for row in standings(&tournament, &[tie_break]) {
                let value = match tie_break {
                    TieBreak::DirectEncounter(_) => row.rank as f64,
                    _ => row.tie_breaks[0],
                };
                let wanted = expected[row.participant.0 as usize - 1][column];
                if (value - wanted).abs() > 0.0051 {
                    differences += 1;
                    let player = row.participant.0;
                    eprintln!("{} {player} {code}: {value} not {wanted}", path.display());
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 0);
    assert_eq!(
        differences, 0,
        "{differences} differences in {checked} values"
    );
}
