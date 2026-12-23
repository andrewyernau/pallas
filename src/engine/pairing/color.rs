//! Color allocation (C.04.3, article 5).

use super::card::PlayerCard;
use crate::model::rounds::Color;

/// Color for the higher ranked player of the pair. The other one gets the opposite.
pub fn color_of_higher(higher: &PlayerCard, lower: &PlayerCard, initial_color: Color) -> Color {
    let (Some(higher_wants), Some(lower_wants)) = (higher.preference, lower.preference) else {
        // 5.2.1, when at most one of them has a preference
        return match (higher.preference, lower.preference) {
            (Some(preference), None) => preference.color,
            (None, Some(preference)) => preference.color.opposite(),
            _ if higher.effective_number % 2 == 1 => initial_color, // 5.2.5
            _ => initial_color.opposite(),
        };
    };

    // 5.2.1 Both get what they want
    if higher_wants.color != lower_wants.color {
        return higher_wants.color;
    }
    // 5.2.2 The stronger preference, and between two absolute ones the wider difference
    if higher_wants.strength != lower_wants.strength {
        return if higher_wants.strength > lower_wants.strength {
            higher_wants.color
        } else {
            lower_wants.color.opposite()
        };
    }
    let higher_difference = higher.color_difference.abs();
    let lower_difference = lower.color_difference.abs();
    if higher.has_absolute_preference() && higher_difference != lower_difference {
        return if higher_difference > lower_difference {
            higher_wants.color
        } else {
            lower_wants.color.opposite()
        };
    }
    // 5.2.3 Alternate from the last time they had different colors
    let recent_games = higher.colors.iter().rev().zip(lower.colors.iter().rev());
    for (&higher_color, &lower_color) in recent_games {
        if higher_color != lower_color {
            return higher_color.opposite();
        }
    }
    // 5.2.4 The higher ranked player
    higher_wants.color
}
