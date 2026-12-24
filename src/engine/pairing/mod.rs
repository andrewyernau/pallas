//! Pairing of a round with the FIDE (Dutch) system in force since 1 February 2026 (C.04.3), or
//! with the Berger tables in a round robin.

mod acceleration;
mod card;
mod color;
mod dutch;
mod matching;
pub(crate) mod round_robin;
mod rules;
mod weight;

use std::cmp::{Ordering, Reverse};
use std::fmt;

use crate::engine::history::points_after;
use crate::model::participants::ParticipantId;
use crate::model::rounds::{BoardNumber, Color, Pairing};
use crate::model::tournaments::{HalfPoints, PairingSystem, Tournament};

pub(crate) use acceleration::{last_accelerated_participant, virtual_points};
use card::PlayerCard;
pub use rules::{BrokenRule, broken_rules};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingError {
    /// The absolute rules leave no legal pairing. The Chief Arbiter decides (C.04.3, 1.9.3).
    NoLegalPairing,
    NobodyToPair,
}

impl fmt::Display for PairingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingError::NoLegalPairing => {
                write!(
                    f,
                    "there is no pairing that respects the rules, the arbiter must decide"
                )
            }
            PairingError::NobodyToPair => write!(f, "there is nobody to pair"),
        }
    }
}

impl std::error::Error for PairingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedRound {
    pub pairings: Vec<Pairing>,
    /// Who gets the pairing-allocated bye when the number of participants is odd
    pub bye: Option<ParticipantId>,
}

/// The players are positions in the list of cards.
struct PairedCards {
    /// (higher ranked, lower ranked)
    pairs: Vec<(usize, usize)>,
    bye: Option<usize>,
}

/// Pairs the next round among the available participants. In a round robin the tables pair
/// everybody, also those who are not there.
pub fn pair_round(
    tournament: &Tournament,
    available: &[ParticipantId],
) -> Result<PairedRound, PairingError> {
    if available.is_empty() {
        return Err(PairingError::NobodyToPair);
    }
    if tournament.config().pairing_system != PairingSystem::FideDutch {
        return Ok(pair_with_tables(tournament));
    }
    let cards = sorted_cards(tournament, available);
    let result = dutch::pair(&cards)?;
    Ok(boards(tournament, &cards, result))
}

fn pair_with_tables(tournament: &Tournament) -> PairedRound {
    let participants = tournament.participants(); // sorted by pairing number
    let round = tournament.rounds().len() + 1;
    let system = tournament.config().pairing_system;
    let pairs = round_robin::pairs(participants.len(), round, system).into_iter();
    let pairings = pairs.enumerate().map(|(index, (white, black))| Pairing {
        board: index as BoardNumber + 1,
        white: participants[white - 1].id,
        black: participants[black - 1].id,
        result: None,
    });
    PairedRound {
        pairings: pairings.collect(),
        bye: None, // whoever rests does not score
    }
}

/// Puts together those who are next to each other in the standings, even if they have already
/// played. It is where the arbiter starts when the rules leave no legal pairing.
pub fn pair_neighbors(
    tournament: &Tournament,
    available: &[ParticipantId],
) -> Result<PairedRound, PairingError> {
    if available.is_empty() {
        return Err(PairingError::NobodyToPair);
    }
    let cards = sorted_cards(tournament, available);
    let mut players: Vec<usize> = (0..cards.len()).collect();
    let mut bye = None;
    if players.len() % 2 == 1 {
        let last = players.len() - 1;
        let lowest_allowed = cards.iter().rposition(|card| card.can_receive_bye);
        bye = Some(players.remove(lowest_allowed.unwrap_or(last)));
    }
    let pairs = players.chunks(2).map(|pair| (pair[0], pair[1])).collect();
    Ok(boards(tournament, &cards, PairedCards { pairs, bye }))
}

fn sorted_cards(tournament: &Tournament, available: &[ParticipantId]) -> Vec<PlayerCard> {
    let mut cards = card::build_cards(tournament, available);
    cards.sort_by_key(|card| (Reverse(card.pairing_score), card.effective_number));
    cards
}

/// Decides the colors and the order of the boards.
fn boards(tournament: &Tournament, cards: &[PlayerCard], result: PairedCards) -> PairedRound {
    let mut pairs: Vec<(&PlayerCard, &PlayerCard)> = result
        .pairs
        .iter()
        .map(|&(higher, lower)| (&cards[higher], &cards[lower]))
        .collect();
    // Board order (C.04.2, 3.6)
    pairs.sort_by_key(|(higher, lower)| {
        let sum = higher.pairing_score + lower.pairing_score;
        (
            Reverse(higher.pairing_score),
            Reverse(sum),
            higher.effective_number,
        )
    });

    let mut pairings = Vec::new();
    for (index, (higher, lower)) in pairs.into_iter().enumerate() {
        let (white, black) = match color::color_of_higher(higher, lower, tournament.initial_color())
        {
            Color::White => (higher.id, lower.id),
            Color::Black => (lower.id, higher.id),
        };
        pairings.push(Pairing {
            board: index as BoardNumber + 1,
            white,
            black,
            result: None,
        });
    }
    PairedRound {
        pairings,
        bye: result.bye.map(|index| cards[index].id),
    }
}

/// Key to sort the boards of the next round as `pair_round` does, for the pairings made by
/// another program.
pub(crate) fn board_order(
    tournament: &Tournament,
    white: ParticipantId,
    black: ParticipantId,
) -> impl Ord {
    let completed_rounds = tournament.rounds().len();
    let score_and_number = |id: ParticipantId| -> (HalfPoints, u16) {
        let number = tournament.participant(id).map_or(0, |p| p.pairing_number);
        let points = points_after(tournament, id, completed_rounds);
        let score = points + virtual_points(tournament, number, completed_rounds + 1);
        (score, number)
    };
    let (white_score, white_number) = score_and_number(white);
    let (black_score, black_number) = score_and_number(black);
    let higher_number = match white_score.cmp(&black_score) {
        Ordering::Greater => white_number,
        Ordering::Less => black_number,
        Ordering::Equal => white_number.min(black_number),
    };
    (
        Reverse(white_score.max(black_score)),
        Reverse(white_score + black_score),
        higher_number,
    )
}
