//! Standings with the tie-breaks of the tournament (C.07, in force since 1 March 2026).

use std::cmp::Ordering;

use super::tie_breaks::{Crosstable, direct_encounter};
use crate::model::participants::ParticipantId;
use crate::model::tie_breaks::{Order, TieBreak};
use crate::model::tournaments::{HalfPoints, Tournament};

#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    /// Starts at 1. Those who are still tied after all the tie-breaks share the same rank, and
    /// the regulations decide whether to draw lots (4.2).
    pub rank: usize,
    pub participant: ParticipantId,
    pub points: HalfPoints,
    /// One value for each tie-break, in the same order. For the direct encounter it is the
    /// position among those who were tied at that moment, 1 is the best.
    pub tie_breaks: Vec<f64>,
}

/// Standings after the last completed round, from first to last.
pub fn standings(tournament: &Tournament, tie_breaks: &[TieBreak]) -> Vec<Standing> {
    let crosstable = Crosstable::new(tournament);
    let mut rows: Vec<Standing> = tournament
        .participants()
        .iter()
        .enumerate()
        .map(|(player, participant)| Standing {
            rank: 1,
            participant: participant.id,
            points: crosstable.points(player),
            tie_breaks: Vec::new(),
        })
        .collect();

    // `order` holds positions in the list of participants. Each step sorts the players inside
    // every tied group and splits the group where the value changes.
    let mut order: Vec<usize> = (0..rows.len()).collect();
    let score = |player: usize| {
        // Whoever left a round robin too early goes below everybody
        let counts = tournament.counts_in_standings(rows[player].participant);
        (counts, rows[player].points)
    };
    order.sort_by_key(|&player| std::cmp::Reverse(score(player)));
    let mut groups = split(&order, |a, b| score(a) == score(b));

    for &tie_break in tie_breaks {
        let mut next_groups = Vec::new();
        for group in groups {
            let values = if let TieBreak::DirectEncounter(forfeits) = tie_break {
                direct_encounter(&crosstable, &group, forfeits)
            } else {
                group
                    .iter()
                    .map(|&player| crosstable.value(tie_break, player))
                    .collect()
            };
            for (&player, &value) in group.iter().zip(&values) {
                rows[player].tie_breaks.push(value);
            }

            let value_of =
                |player: usize| rows[player].tie_breaks[rows[player].tie_breaks.len() - 1];
            let mut sorted = group;
            sorted.sort_by(|&a, &b| best_first(tie_break, value_of(a), value_of(b)));
            next_groups.extend(split(&sorted, |a, b| value_of(a) == value_of(b)));
        }
        groups = next_groups;
    }

    let mut result = Vec::new();
    for group in groups {
        let rank = result.len() + 1;
        for player in group {
            rows[player].rank = rank;
            result.push(rows[player].clone());
        }
    }
    result
}

fn best_first(tie_break: TieBreak, a: f64, b: f64) -> Ordering {
    let lowest_is_best = matches!(
        tie_break,
        TieBreak::DirectEncounter(_)
            | TieBreak::PairingNumber(Order::Usual)
            | TieBreak::Rating(Order::Reversed)
    );
    if lowest_is_best {
        a.total_cmp(&b)
    } else {
        b.total_cmp(&a)
    }
}

fn split(order: &[usize], is_tied: impl Fn(usize, usize) -> bool) -> Vec<Vec<usize>> {
    order
        .chunk_by(|&a, &b| is_tied(a, b))
        .map(|group| group.to_vec())
        .collect()
}
