//! Pairing of a round with the FIDE (Dutch) system in force since 1 February 2026 (C.04.3).

mod acceleration;
mod card;
mod color;
mod dutch;
mod matching;
mod weight;

use std::cmp::Reverse;
use std::fmt;

use crate::model::participants::ParticipantId;
use crate::model::rounds::{BoardNumber, Color, Pairing};
use crate::model::tournaments::{PairingSystem, Tournament};

pub(crate) use acceleration::last_accelerated_participant;
use card::PlayerCard;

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

/// Pairs the next round among the available participants.
pub fn pair_round(
    tournament: &Tournament,
    available: &[ParticipantId],
) -> Result<PairedRound, PairingError> {
    if available.is_empty() {
        return Err(PairingError::NobodyToPair);
    }
    let mut cards = card::build_cards(tournament, available);
    cards.sort_by_key(|card| (Reverse(card.pairing_score), card.effective_number));

    let result = match tournament.config().pairing_system {
        PairingSystem::FideDutch => dutch::pair(&cards)?,
    };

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
    Ok(PairedRound {
        pairings,
        bye: result.bye.map(|index| cards[index].id),
    })
}
