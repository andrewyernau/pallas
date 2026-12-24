//! Reads the TRF files used as reference and plays them with the public API.
#![allow(dead_code)] // each test file uses a different part

use pallas::common::date::Date;
use pallas::engine::standings::standings;
use pallas::model::participants::ParticipantId;
use pallas::model::players::{ListedRating, Player, PlayerId, Rating};
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult};
use pallas::model::tie_breaks::{Cut, Forfeits, TieBreak};
use pallas::model::tournaments::*;

/// One cell of the crosstable, for instance `  12 w 1`
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Pairing number, 0 = nobody
    pub opponent: u32,
    pub color: char,
    pub result: char,
}

pub struct TrfPlayer {
    pub rating: u16,
    pub cells: Vec<Cell>,
}

pub struct TrfTournament {
    pub players: Vec<TrfPlayer>, // the pairing number is the position + 1
    pub rounds: usize,
    pub is_accelerated: bool,
}

/// Name of the pairing system in the TRF when the Baku acceleration is used
pub const BAKU_SYSTEM: &str = "FIDE_DUTCH_2026_BAKU";

impl TrfTournament {
    pub fn parse(text: &str) -> Self {
        let mut players = Vec::new();
        for line in text
            .split(['\r', '\n'])
            .filter(|line| line.starts_with("001"))
        {
            let cells = line.as_bytes()[91..]
                .chunks(10)
                .map(|cell| Cell {
                    opponent: String::from_utf8_lossy(&cell[..4])
                        .trim()
                        .parse()
                        .unwrap_or(0),
                    color: *cell.get(5).unwrap_or(&b'-') as char,
                    result: *cell.get(7).unwrap_or(&b'Z') as char,
                })
                .collect();
            players.push(TrfPlayer {
                rating: line[48..52].trim().parse().unwrap(),
                cells,
            });
        }
        let rounds = players
            .iter()
            .map(|p: &TrfPlayer| p.cells.len())
            .max()
            .unwrap();
        let absent = Cell {
            opponent: 0,
            color: '-',
            result: 'Z',
        };
        for player in &mut players {
            player.cells.resize(rounds, absent);
        }
        TrfTournament {
            players,
            rounds,
            is_accelerated: text.contains(BAKU_SYSTEM),
        }
    }

    /// The color drawn by lots is the one of the odd players in their first round. Those who are
    /// absent do not count.
    fn initial_color(&self) -> Color {
        let is_absent = |cell: Cell| cell.opponent == 0 && cell.result != 'U';
        let present = self
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| !is_absent(p.cells[0]));
        for (position, (index, player)) in present.enumerate() {
            let cell = player.cells[0];
            if cell.opponent as usize > index + 1 {
                let is_white = cell.color == 'w';
                let is_odd = position % 2 == 0;
                return if is_white == is_odd {
                    Color::White
                } else {
                    Color::Black
                };
            }
        }
        Color::White
    }
}

pub fn test_config(rounds: usize) -> TournamentConfig {
    TournamentConfig {
        number_of_rounds: rounds as u8,
        pairing_system: PairingSystem::FideDutch,
        scoring: ScoringSystem::CLASSIC,
        tie_breaks: vec![
            TieBreak::Buchholz(Cut::Lowest, Forfeits::AsUnplayed),
            TieBreak::Buchholz(Cut::None, Forfeits::AsUnplayed),
        ],
        rating: RatingConfig::NotRated,
        bye_policy: ByePolicy {
            pairing_allocated: 2,
            half_point: 1,
            max_requested_byes: 99,
        },
        time_control: TimeControl {
            category: GameCategory::Standard,
            base_minutes: 90,
            increment_seconds: 30,
        },
        acceleration: None,
    }
}

pub fn test_player(number: u32, rating: Option<u16>) -> Player {
    Player {
        id: PlayerId(number),
        first_name: "Test".to_string(),
        last_name: format!("Player{number:04}"),
        national_id: None,
        sex: None,
        birth: None,
        fide_id: None,
        federation: None,
        title: None,
        standard_rating: rating.map(|rating| ListedRating {
            rating: Rating(rating),
            k_factor: 20,
        }),
        rapid_rating: None,
        blitz_rating: None,
    }
}

/// A tournament already started. The players must come from the strongest to the weakest, so
/// that the ParticipantId, the PlayerId and the pairing number are the same.
pub fn started_tournament(
    config: TournamentConfig,
    ratings: &[u16],
    initial_color: Color,
) -> Tournament {
    let mut tournament = Tournament::new(
        TournamentId(1),
        "Test".to_string(),
        Location::default(),
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 9).unwrap(),
        config,
    );
    for (index, &rating) in ratings.iter().enumerate() {
        tournament
            .register(&test_player(index as u32 + 1, Some(rating)))
            .unwrap();
    }
    tournament.mark_ready().unwrap();
    tournament.start(initial_color).unwrap();
    tournament
}

/// Returns the finished tournament, or a description of the first round that is different.
pub fn replay(trf: &TrfTournament) -> Result<Tournament, String> {
    let ratings: Vec<u16> = trf.players.iter().map(|p| p.rating).collect();
    let mut config = test_config(trf.rounds);
    config.acceleration = trf.is_accelerated.then_some(AccelerationSystem::Baku);
    let mut tournament = started_tournament(config, &ratings, trf.initial_color());

    for round in 0..trf.rounds {
        let number = round as u8 + 1;
        let mut expected = Vec::new();
        let mut expected_bye = None;
        for (index, player) in trf.players.iter().enumerate() {
            let id = ParticipantId(index as u32 + 1);
            let cell = player.cells[round];
            match (cell.opponent, cell.result) {
                (0, 'U') => expected_bye = Some(id),
                (0, 'H') => tournament.request_half_point_bye(id, number).unwrap(),
                (0, _) => tournament.request_zero_point_bye(id, number).unwrap(),
                (opponent, _) if cell.color == 'w' => expected.push((id.0, opponent)),
                _ => {}
            }
        }

        let paired = tournament
            .pair_next_round()
            .map_err(|e| format!("round {number}: {e}"))?;
        let mut pairs: Vec<(u32, u32)> = paired
            .pairings
            .iter()
            .map(|p| (p.white.0, p.black.0))
            .collect();
        pairs.sort();
        let bye = paired
            .byes
            .iter()
            .find(|b| b.kind == ByeKind::PairingAllocated)
            .map(|b| b.participant);
        if pairs != expected || bye != expected_bye {
            let extra: Vec<_> = pairs.iter().filter(|p| !expected.contains(p)).collect();
            let missing: Vec<_> = expected.iter().filter(|p| !pairs.contains(p)).collect();
            return Err(format!(
                "round {number}: got {extra:?} {bye:?}, expected {missing:?} {expected_bye:?}"
            ));
        }

        let boards: Vec<_> = paired.pairings.iter().map(|p| (p.board, p.white)).collect();
        tournament.publish_round().unwrap();
        for (board, white) in boards {
            let cell = trf.players[white.0 as usize - 1].cells[round];
            let black = trf.players[cell.opponent as usize - 1].cells[round];
            let result = match (cell.result, black.result) {
                ('1', _) => GameResult::Played(GameOutcome::WhiteWin),
                ('=', _) => GameResult::Played(GameOutcome::Draw),
                ('0', _) => GameResult::Played(GameOutcome::BlackWin),
                ('+', _) => GameResult::WhiteForfeitWin,
                ('-', '+') => GameResult::BlackForfeitWin,
                ('-', '-') => GameResult::DoubleForfeit,
                other => panic!("unknown result {other:?}"),
            };
            tournament.set_result(number, board, result).unwrap();
        }
        tournament.complete_round().unwrap();
    }
    Ok(tournament)
}

/// What is not the same as in TieBreakServer. The first line of its values has the codes of the
/// tie-breaks, and then there is one line per player. For the direct encounter it has the rank of
/// the player when it is the only tie-break.
pub fn tie_break_differences(tournament: &Tournament, values: &str) -> Vec<String> {
    let mut lines = values.lines();
    let codes = lines.next().unwrap().split_whitespace();
    let expected: Vec<Vec<f64>> = lines
        .map(|line| {
            let values = line.split_whitespace();
            values.map(|value| value.parse().unwrap()).collect()
        })
        .collect();
    assert_eq!(expected.len(), tournament.participants().len());

    let mut differences = Vec::new();
    for (column, code) in codes.enumerate() {
        let tie_break = TieBreak::from_code(code).unwrap();
        for row in standings(tournament, &[tie_break]) {
            let value = match tie_break {
                TieBreak::DirectEncounter(_) => row.rank as f64,
                _ => row.tie_breaks[0],
            };
            let player = row.participant.0;
            let wanted = expected[player as usize - 1][column];
            if (value - wanted).abs() > 0.0051 {
                differences.push(format!("player {player} {code}: {value} not {wanted}"));
            }
        }
    }
    differences
}
