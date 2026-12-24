//! What happened to a participant in each round, seen from their side of the board.

use crate::model::participants::ParticipantId;
use crate::model::rounds::{ByeKind, Color, GameOutcome, GameResult, Pairing, Round};
use crate::model::tournaments::{HalfPoints, Tournament, TournamentConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordKind {
    Played {
        color: Color,
        outcome: Outcome,
    },
    ForfeitWin,
    ForfeitLoss,
    PairingAllocatedBye,
    HalfPointBye,
    /// Also used for the rounds before a late entry and after a withdrawal
    ZeroPointBye,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundRecord {
    pub kind: RecordKind,
    /// Also present in forfeits, where the opponent was scheduled but there was no game
    pub opponent: Option<ParticipantId>,
    pub points: HalfPoints,
}

impl RoundRecord {
    pub fn was_played(&self) -> bool {
        matches!(self.kind, RecordKind::Played { .. })
    }

    /// Whether the participant was available and entered the pairing of the round
    pub fn was_paired(&self) -> bool {
        !matches!(
            self.kind,
            RecordKind::HalfPointBye | RecordKind::ZeroPointBye
        )
    }

    pub fn played_color(&self) -> Option<Color> {
        match self.kind {
            RecordKind::Played { color, .. } => Some(color),
            _ => None,
        }
    }
}

/// One record per completed round, in order.
pub fn history(tournament: &Tournament, participant: ParticipantId) -> Vec<RoundRecord> {
    tournament
        .rounds()
        .iter()
        .filter(|round| round.has_all_results())
        .map(|round| record_in_round(round, participant, tournament.config()))
        .collect()
}

/// The history without the games that do not count in the standings, which are those of whoever
/// left a round robin too early (C.05, 6.6). They are like rounds without playing.
pub fn counted_history(tournament: &Tournament, participant: ParticipantId) -> Vec<RoundRecord> {
    let mut records = history(tournament, participant);
    for record in &mut records {
        let counts = tournament.counts_in_standings(participant)
            && record
                .opponent
                .is_none_or(|opponent| tournament.counts_in_standings(opponent));
        if !counts {
            *record = RoundRecord {
                kind: RecordKind::ZeroPointBye,
                opponent: None,
                points: 0,
            };
        }
    }
    records
}

/// Points after the first `rounds` rounds.
pub fn points_after(
    tournament: &Tournament,
    participant: ParticipantId,
    rounds: usize,
) -> HalfPoints {
    counted_history(tournament, participant)
        .iter()
        .take(rounds)
        .map(|record| record.points)
        .sum()
}

fn record_in_round(
    round: &Round,
    participant: ParticipantId,
    config: &TournamentConfig,
) -> RoundRecord {
    for pairing in &round.pairings {
        if let Some(result) = pairing.result {
            if pairing.white == participant {
                return record_in_game(pairing, result, Color::White, config);
            }
            if pairing.black == participant {
                return record_in_game(pairing, result, Color::Black, config);
            }
        }
    }

    let bye = round.byes.iter().find(|bye| bye.participant == participant);
    let (kind, points) = match bye.map(|bye| bye.kind) {
        Some(ByeKind::PairingAllocated) => (
            RecordKind::PairingAllocatedBye,
            config.bye_policy.pairing_allocated,
        ),
        Some(ByeKind::HalfPoint) => (RecordKind::HalfPointBye, config.bye_policy.half_point),
        Some(ByeKind::ZeroPoint) | None => (RecordKind::ZeroPointBye, 0),
    };
    RoundRecord {
        kind,
        opponent: None,
        points,
    }
}

fn record_in_game(
    pairing: &Pairing,
    result: GameResult,
    color: Color,
    config: &TournamentConfig,
) -> RoundRecord {
    let kind = match (result, color) {
        (GameResult::Played(outcome), _) => RecordKind::Played {
            color,
            outcome: outcome_for(outcome, color),
        },
        (GameResult::WhiteForfeitWin, Color::White) => RecordKind::ForfeitWin,
        (GameResult::BlackForfeitWin, Color::Black) => RecordKind::ForfeitWin,
        _ => RecordKind::ForfeitLoss,
    };
    let scoring = config.scoring;
    let points = match kind {
        RecordKind::Played {
            outcome: Outcome::Win,
            ..
        }
        | RecordKind::ForfeitWin => scoring.win,
        RecordKind::Played {
            outcome: Outcome::Draw,
            ..
        } => scoring.draw,
        RecordKind::Played {
            outcome: Outcome::Loss,
            ..
        } => scoring.loss,
        _ => 0, // whoever does not show up scores nothing, even when a loss is worth something
    };
    let opponent = match color {
        Color::White => pairing.black,
        Color::Black => pairing.white,
    };
    RoundRecord {
        kind,
        opponent: Some(opponent),
        points,
    }
}

fn outcome_for(outcome: GameOutcome, color: Color) -> Outcome {
    match (outcome, color) {
        (GameOutcome::Draw, _) => Outcome::Draw,
        (GameOutcome::WhiteWin, Color::White) => Outcome::Win,
        (GameOutcome::BlackWin, Color::Black) => Outcome::Win,
        _ => Outcome::Loss,
    }
}
