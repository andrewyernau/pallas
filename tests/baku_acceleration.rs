//! bbpPairings cannot generate accelerated tournaments, but it can check them. This plays random
//! tournaments with the Baku acceleration and writes them as TRF, to be checked with
//! `bbpPairings.exe --dutch file.trf -c`. The fixtures that start with `baku` come from here.
//!
//! The virtual points are written explicitly in XXA lines. bbpPairings 6.0 can also compute them,
//! but it does not round the upper group to an even number as C.04.7, 1.2 requires (its example
//! says that with 161 participants the group has 82, and bbpPairings takes 81).
//!
//! `PALLAS_TRF_OUT=/path cargo test --release --test baku_acceleration -- --ignored`

mod common;

use std::fmt::Write;
use std::path::Path;

use common::{BAKU_SYSTEM, started_tournament, test_config};
use pallas::engine::history::{Outcome, RecordKind, history};
use pallas::model::rounds::{Color, GameOutcome, GameResult};
use pallas::model::tournaments::{AccelerationSystem, Tournament};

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

fn to_trf(tournament: &Tournament) -> String {
    let mut text = format!("012 Pallas test\n192 {BAKU_SYSTEM}\n");
    for participant in tournament.participants() {
        let records = history(tournament, participant.id);
        let points: u16 = records.iter().map(|record| record.points).sum();
        let mut line = format!(
            "001 {:4}      {:<33} {:4}{:28}{:4.1} {:4}",
            participant.pairing_number,
            participant.last_name,
            participant.rating_at_start.unwrap().0,
            "",
            f64::from(points) / 2.0,
            participant.pairing_number,
        );
        for (record, round) in records.iter().zip(tournament.rounds()) {
            let opponent = record.opponent.map_or(0, |id| id.0);
            let is_white = round.pairings.iter().any(|p| p.white == participant.id);
            let color = if opponent == 0 {
                '-'
            } else if is_white {
                'w'
            } else {
                'b'
            };
            let result = match record.kind {
                RecordKind::Played {
                    outcome: Outcome::Win,
                    ..
                } => '1',
                RecordKind::Played {
                    outcome: Outcome::Draw,
                    ..
                } => '=',
                RecordKind::Played {
                    outcome: Outcome::Loss,
                    ..
                } => '0',
                RecordKind::ForfeitWin => '+',
                RecordKind::ForfeitLoss => '-',
                RecordKind::PairingAllocatedBye => 'U',
                RecordKind::HalfPointBye => 'H',
                RecordKind::ZeroPointBye => 'Z',
            };
            write!(line, "  {opponent:04} {color} {result}").unwrap();
        }
        writeln!(text, "{line}").unwrap();
    }

    // With the classic scoring, one virtual point and then half in the accelerated rounds
    let rounds = tournament.rounds().len();
    let accelerated_rounds = rounds.div_ceil(2);
    let full_rounds = accelerated_rounds.div_ceil(2);
    let upper_group = 2 * tournament.participants().len().div_ceil(4);
    for number in 1..=upper_group {
        write!(text, "XXA {number:4}").unwrap();
        for round in 1..=accelerated_rounds {
            let points = if round <= full_rounds { 1.0 } else { 0.5 };
            write!(text, " {points:4.1}").unwrap();
        }
        text.push('\n');
    }
    text
}

#[test]
#[ignore = "writes files to be checked with bbpPairings"]
fn write_accelerated_tournaments() {
    let directory = std::env::var("PALLAS_TRF_OUT").expect("PALLAS_TRF_OUT is not set");
    let mut random = Random(2026);
    for number in 0..400 {
        let file = Path::new(&directory).join(format!("baku_{number:03}.trf"));
        std::fs::write(file, to_trf(&play(&mut random))).unwrap();
    }
}
