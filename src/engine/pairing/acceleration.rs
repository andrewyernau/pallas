//! Baku acceleration (C.04.7). The upper half of the list gets virtual points in the first
//! rounds, only for pairing purposes.

use crate::model::participants::ParticipantId;
use crate::model::tournaments::{AccelerationSystem, HalfPoints, Tournament};

/// The upper group is the first half of the list, rounded up to an even number.
pub(crate) fn last_accelerated_participant(tournament: &Tournament) -> Option<ParticipantId> {
    let participants = tournament.participants();
    let group_size = 2 * participants.len().div_ceil(4);
    let last_index = group_size.min(participants.len()).checked_sub(1)?;
    Some(participants[last_index].id)
}

/// Virtual points that count when pairing the given round.
pub fn virtual_points(tournament: &Tournament, pairing_number: u16, round: usize) -> HalfPoints {
    let config = tournament.config();
    let Some(AccelerationSystem::Baku) = config.acceleration else {
        return 0;
    };
    let Some(last_accelerated) = tournament.last_accelerated() else {
        return 0;
    };
    if pairing_number > last_accelerated.pairing_number {
        return 0;
    }

    let accelerated_rounds = usize::from(config.number_of_rounds).div_ceil(2);
    let full_rounds = accelerated_rounds.div_ceil(2);
    if round <= full_rounds {
        config.scoring.win
    } else if round <= accelerated_rounds {
        config.scoring.win / 2
    } else {
        0
    }
}
