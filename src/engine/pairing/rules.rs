//! Rules that a pairing changed by the arbiter does not respect. The calculated ones always do.

use super::card::{PlayerCard, build_cards};
use crate::model::participants::ParticipantId;
use crate::model::rounds::{BoardNumber, ByeKind, Color, Round};
use crate::model::tournaments::Tournament;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrokenRule {
    /// The players of the board have already played each other (C.04.1, 2)
    RepeatedOpponent(BoardNumber),
    /// The player with the bye had it before, or won a game without playing (C.04.1, 4)
    RepeatedBye(ParticipantId),
    /// The color difference would be more than two, or it would be the third time in a row with
    /// the same color (C.04.1, 6 and 7)
    RepeatedColor(ParticipantId),
}

pub fn broken_rules(tournament: &Tournament, round: &Round) -> Vec<BrokenRule> {
    let everybody: Vec<ParticipantId> = tournament.participants().iter().map(|p| p.id).collect();
    let cards = build_cards(&tournament.before_round(round.number), &everybody);
    let card_of = |id: ParticipantId| cards.iter().find(|card| card.id == id);

    let mut broken = Vec::new();
    for pairing in &round.pairings {
        let (Some(white), Some(black)) = (card_of(pairing.white), card_of(pairing.black)) else {
            continue;
        };
        if white.opponents.contains(&black.id) {
            broken.push(BrokenRule::RepeatedOpponent(pairing.board));
        }
        // The colors of those who fight for the first places can be repeated in the last round
        if white.is_topscorer || black.is_topscorer {
            continue;
        }
        for (card, color) in [(white, Color::White), (black, Color::Black)] {
            if needs_other_color(card, color) {
                broken.push(BrokenRule::RepeatedColor(card.id));
            }
        }
    }
    for bye in &round.byes {
        let can_receive_bye = card_of(bye.participant).is_none_or(|card| card.can_receive_bye);
        if bye.kind == ByeKind::PairingAllocated && !can_receive_bye {
            broken.push(BrokenRule::RepeatedBye(bye.participant));
        }
    }
    broken
}

fn needs_other_color(card: &PlayerCard, color: Color) -> bool {
    let wants_other = card
        .preference
        .is_some_and(|preference| preference.color != color);
    card.has_absolute_preference() && wants_other
}
