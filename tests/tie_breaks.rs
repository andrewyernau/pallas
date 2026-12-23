//! Checks the tie-breaks against TieBreakServer, the reference implementation of the FIDE
//! Technical Commission. Each `.tb` file holds the values it gives for the `.trf` with the same
//! name, one player per line. PALLAS_TRF_DIR works like in `dutch_pairings`.

mod common;

use std::path::{Path, PathBuf};

use common::{TrfTournament, replay};
use pallas::engine::standings::standings;
use pallas::model::participants::ParticipantId;
use pallas::model::tournaments::TieBreak;

/// Same order as the columns of the files. After them there is one more column with the rank
/// when the only tie-break is the direct encounter.
const TIE_BREAKS: [TieBreak; 25] = [
    TieBreak::Buchholz,
    TieBreak::BuchholzCut1,
    TieBreak::BuchholzCut2,
    TieBreak::BuchholzMedian1,
    TieBreak::BuchholzMedian2,
    TieBreak::ForeBuchholz,
    TieBreak::AverageOpponentsBuchholz,
    TieBreak::SonnebornBerger,
    TieBreak::SonnebornBergerCut1,
    TieBreak::NumberOfWins,
    TieBreak::GamesWon,
    TieBreak::GamesWithBlack,
    TieBreak::GamesWonWithBlack,
    TieBreak::ProgressiveScores,
    TieBreak::ProgressiveScoresCut1,
    TieBreak::RoundsElectedToPlay,
    TieBreak::StandardPoints,
    TieBreak::PairingNumber,
    TieBreak::AverageRatingOpponents,
    TieBreak::AverageRatingOpponentsCut1,
    TieBreak::TournamentPerformance,
    TieBreak::PerfectPerformance,
    TieBreak::AveragePerformanceOpponents,
    TieBreak::AveragePerfectPerformanceOpponents,
    TieBreak::Rating,
];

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
        let by_values = standings(&tournament, &TIE_BREAKS);
        let by_encounter = standings(&tournament, &[TieBreak::DirectEncounter]);

        for (index, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
            let id = ParticipantId(index as u32 + 1);
            let expected: Vec<f64> = line
                .split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect();
            let row = by_values.iter().find(|row| row.participant == id).unwrap();
            let encounter = by_encounter
                .iter()
                .find(|row| row.participant == id)
                .unwrap();
            for (position, tie_break) in TIE_BREAKS.iter().enumerate() {
                let value = row.tie_breaks[position];
                if (value - expected[position]).abs() > 0.0051 {
                    differences += 1;
                    let wanted = expected[position];
                    eprintln!(
                        "{} {} {tie_break:?}: {value} not {wanted}",
                        path.display(),
                        id.0
                    );
                }
            }
            let wanted = expected[TIE_BREAKS.len()];
            if encounter.rank as f64 != wanted {
                differences += 1;
                eprintln!(
                    "{} {} DE: {} not {wanted}",
                    path.display(),
                    id.0,
                    encounter.rank
                );
            }
            checked += 1;
        }
    }
    assert!(checked > 0);
    assert_eq!(
        differences, 0,
        "{differences} differences in {checked} players"
    );
}
