//! The data the pairing rules need about each participant, taken from the previous rounds.

use std::collections::HashMap;

use super::acceleration::virtual_points;
use crate::engine::history::{RecordKind, RoundRecord, history};
use crate::model::participants::ParticipantId;
use crate::model::rounds::Color;
use crate::model::tournaments::{HalfPoints, Tournament};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    Down,
    Up,
    None,
}

/// From weakest to strongest, so they can be compared (C.04.3, 1.7)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreferenceStrength {
    Mild,
    Strong,
    Absolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorPreference {
    pub color: Color,
    pub strength: PreferenceStrength,
}

#[derive(Debug, Clone)]
pub struct PlayerCard {
    pub id: ParticipantId,
    /// Pairing number without counting those who have not entered any pairing yet. They are late
    /// entries (C.04.2, 2.4), so their number is not real until they arrive. It gives the same
    /// order as the official number, but it can change who is odd or even.
    pub effective_number: u16,
    /// Real points plus the virtual ones of the acceleration
    pub pairing_score: HalfPoints,

    /// Colors of the games really played, oldest first
    pub colors: Vec<Color>,
    /// Games with White minus games with Black
    pub color_difference: i32,
    pub preference: Option<ColorPreference>, // None = no games played yet

    /// Only opponents faced over the board, a forfeited game can be paired again
    pub opponents: Vec<ParticipantId>,
    pub unplayed_rounds: usize,
    pub can_receive_bye: bool,
    pub last_float: Float,
    pub float_two_rounds_ago: Float,
    /// More than half of the maximum score when pairing the last round (1.8)
    pub is_topscorer: bool,
}

impl PlayerCard {
    pub fn has_absolute_preference(&self) -> bool {
        self.preference
            .is_some_and(|p| p.strength == PreferenceStrength::Absolute)
    }
}

pub fn build_cards(tournament: &Tournament, available: &[ParticipantId]) -> Vec<PlayerCard> {
    let config = tournament.config();
    let completed_rounds = tournament.rounds().len();
    let next_round = completed_rounds + 1;
    let is_last_round = next_round >= usize::from(config.number_of_rounds);
    let maximum_score = config.scoring.win * completed_rounds as HalfPoints;

    let histories: HashMap<ParticipantId, Vec<RoundRecord>> = tournament
        .participants()
        .iter()
        .map(|p| (p.id, history(tournament, p.id)))
        .collect();

    // Score used to pair a round, needed for the next one and to know the floats of the past ones
    let score_before_round = |id: ParticipantId, round: usize| -> HalfPoints {
        let points: HalfPoints = histories[&id][..round - 1].iter().map(|r| r.points).sum();
        let number = tournament.participant(id).map_or(0, |p| p.pairing_number);
        points + virtual_points(tournament, number, round)
    };

    let float_in_round = |id: ParticipantId, round: usize| -> Float {
        let record = &histories[&id][round - 1];
        let Some(opponent) = record.opponent.filter(|_| record.was_played()) else {
            // Scoring without playing counts as a downfloat (1.4.3)
            return if record.points > config.scoring.loss {
                Float::Down
            } else {
                Float::None
            };
        };
        let own = score_before_round(id, round);
        let theirs = score_before_round(opponent, round);
        if own > theirs {
            Float::Down
        } else if own < theirs {
            Float::Up
        } else {
            Float::None
        }
    };

    let mut cards = Vec::new();
    let mut effective_number = 0;
    for participant in tournament.participants() {
        let id = participant.id;
        let records = &histories[&id];
        let is_available = available.contains(&id);
        if is_available || records.iter().any(|record| record.was_paired()) {
            effective_number += 1;
        }
        if !is_available {
            continue;
        }

        let colors: Vec<Color> = records.iter().filter_map(|r| r.played_color()).collect();
        let whites = colors
            .iter()
            .filter(|&&color| color == Color::White)
            .count() as i32;
        let color_difference = 2 * whites - colors.len() as i32;
        let pairing_score = score_before_round(id, next_round);

        cards.push(PlayerCard {
            id,
            effective_number,
            pairing_score,
            preference: color_preference(&colors, color_difference),
            color_difference,
            opponents: records
                .iter()
                .filter(|r| r.was_played())
                .filter_map(|r| r.opponent)
                .collect(),
            unplayed_rounds: completed_rounds - colors.len(),
            colors,
            can_receive_bye: !records.iter().any(|r| blocks_bye(r, config.scoring.win)),
            last_float: match completed_rounds {
                0 => Float::None,
                last => float_in_round(id, last),
            },
            float_two_rounds_ago: match completed_rounds {
                0 | 1 => Float::None,
                last => float_in_round(id, last - 1),
            },
            is_topscorer: is_last_round && 2 * pairing_score > maximum_score,
        });
    }
    cards
}

/// Nobody gets the bye twice, nor after scoring a full point without playing (C.04.1, 4)
fn blocks_bye(record: &RoundRecord, win: HalfPoints) -> bool {
    record.kind == RecordKind::PairingAllocatedBye || (!record.was_played() && record.points >= win)
}

fn color_preference(colors: &[Color], color_difference: i32) -> Option<ColorPreference> {
    let last = *colors.last()?;
    let repeated_last = colors.len() >= 2 && colors[colors.len() - 2] == last;
    let color_played_less = if color_difference > 0 {
        Color::Black
    } else {
        Color::White
    };

    let (color, strength) = if color_difference.abs() > 1 {
        (color_played_less, PreferenceStrength::Absolute)
    } else if repeated_last {
        (last.opposite(), PreferenceStrength::Absolute)
    } else if color_difference != 0 {
        (color_played_less, PreferenceStrength::Strong)
    } else {
        (last.opposite(), PreferenceStrength::Mild)
    };
    Some(ColorPreference { color, strength })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Color::{Black, White};

    fn preference(colors: &[Color]) -> Option<(Color, PreferenceStrength)> {
        let whites = colors.iter().filter(|&&c| c == White).count() as i32;
        let difference = 2 * whites - colors.len() as i32;
        color_preference(colors, difference).map(|p| (p.color, p.strength))
    }

    #[test]
    fn color_preferences_follow_article_1_7() {
        assert_eq!(preference(&[]), None);
        assert_eq!(
            preference(&[White]),
            Some((Black, PreferenceStrength::Strong))
        );
        assert_eq!(
            preference(&[White, Black]),
            Some((White, PreferenceStrength::Mild))
        );
        assert_eq!(
            preference(&[White, White]),
            Some((Black, PreferenceStrength::Absolute))
        );
        // Balanced colors, but the same one in the last two games
        assert_eq!(
            preference(&[White, White, Black, Black]),
            Some((White, PreferenceStrength::Absolute))
        );
        // One more White, but the last two were Black
        assert_eq!(
            preference(&[White, White, White, Black, Black]),
            Some((White, PreferenceStrength::Absolute))
        );
    }
}
