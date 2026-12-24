//! bbpPairings cannot generate accelerated tournaments, but it can check them. This plays random
//! tournaments with the Baku acceleration and writes them as TRF, to be checked with
//! `bbpPairings.exe --dutch file.trf -c`. The fixtures that start with `baku` come from here.
//!
//! The virtual points are written explicitly. bbpPairings 6.0 can also compute them, but it does
//! not round the upper group to an even number as C.04.7, 1.2 requires (its example says that with
//! 161 participants the group has 82, and bbpPairings takes 81).
//!
//! `PALLAS_TRF_OUT=/path cargo test --release --test baku_acceleration -- --ignored`

mod common;

use std::path::Path;

use common::{started_tournament, test_config};
use pallas::model::rounds::{Color, GameOutcome, GameResult};
use pallas::model::tournaments::{AccelerationSystem, Tournament};
use pallas::trf::write;

struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % limit
    }
}

fn play(random: &mut Random) -> Tournament {
    let players = 20 + random.below(60);
    let rounds = 5 + random.below(5) as u8;
    let ratings: Vec<u16> = (0..players).map(|i| 2500 - 15 * i as u16).collect();
    let mut config = test_config(usize::from(rounds));
    config.acceleration = Some(AccelerationSystem::Baku);
    let initial_color = if random.below(2) == 0 {
        Color::White
    } else {
        Color::Black
    };
    let mut tournament = started_tournament(config, &ratings, initial_color);

    for round in 1..=rounds {
        for participant in tournament.participants().to_vec() {
            if round > 1 && random.below(25) == 0 {
                tournament
                    .request_half_point_bye(participant.id, round)
                    .unwrap();
            }
        }
        let boards: Vec<_> = match tournament.pair_next_round() {
            Ok(paired) => paired
                .pairings
                .iter()
                .map(|p| (p.board, p.white, p.black))
                .collect(),
            Err(error) => panic!("round {round}: {error}"),
        };
        tournament.publish_round().unwrap();
        for (board, white, black) in boards {
            let favorite = if white < black {
                GameOutcome::WhiteWin
            } else {
                GameOutcome::BlackWin
            };
            let surprise = if white < black {
                GameOutcome::BlackWin
            } else {
                GameOutcome::WhiteWin
            };
            let result = match random.below(20) {
                0 => GameResult::WhiteForfeitWin,
                1..=5 => GameResult::Played(GameOutcome::Draw),
                6..=9 => GameResult::Played(surprise),
                _ => GameResult::Played(favorite),
            };
            tournament.set_result(round, board, result).unwrap();
        }
        tournament.complete_round().unwrap();
    }
    tournament
}

#[test]
#[ignore = "writes files to be checked with bbpPairings"]
fn write_accelerated_tournaments() {
    let directory = std::env::var("PALLAS_TRF_OUT").expect("PALLAS_TRF_OUT is not set");
    let mut random = Random(2026);
    for number in 0..400 {
        let file = Path::new(&directory).join(format!("baku_{number:03}.trf"));
        let trf = write(&play(&mut random));
        // bbpPairings 6.0 does not know the code of the accelerated system
        let lines = trf.lines().filter(|line| !line.starts_with("192"));
        std::fs::write(file, lines.collect::<Vec<_>>().join("\n")).unwrap();
    }
}
