//! FIDE rating calculations (B.02, in force since 1 March 2024, with the later amendments).

use super::history::{Outcome, RecordKind, history};
use crate::model::participants::ParticipantId;
use crate::model::players::Rating;
use crate::model::tournaments::{GameCategory, HalfPoints, Tournament};

/// Table 8.1.2. Largest rating difference for a scoring probability of 50%, 51%, 52%... 99%.
/// Above the last one the probability is 100%.
const LARGEST_DIFFERENCE: [i32; 50] = [
    3, 10, 17, 25, 32, 39, 46, 53, 61, 68, 76, 83, 91, 98, 106, 113, 121, 129, 137, 145, 153, 162,
    170, 179, 188, 197, 206, 215, 225, 235, 245, 256, 267, 278, 290, 302, 315, 328, 344, 357, 374,
    391, 411, 432, 456, 484, 517, 559, 619, 735,
];

/// Table 8.1.1. Rating difference for a score of 50%, 51%, 52%... 100%.
const DIFFERENCE_FOR_SCORE: [i32; 51] = [
    0, 7, 14, 21, 29, 36, 43, 50, 57, 65, 72, 80, 87, 95, 102, 110, 117, 125, 133, 141, 149, 158,
    166, 175, 184, 193, 202, 211, 220, 230, 240, 251, 262, 273, 284, 296, 309, 322, 336, 351, 366,
    383, 401, 422, 444, 470, 501, 538, 589, 677, 800,
];

const HYPOTHETICAL_OPPONENT: i32 = 1800;
const MAXIMUM_INITIAL_RATING: i32 = 2200;

/// Probability of scoring, in percent, with that rating difference over the opponent.
pub fn scoring_probability(difference: i32) -> i32 {
    let row = LARGEST_DIFFERENCE.partition_point(|&largest| largest < difference.abs());
    let favorite = 50 + row as i32;
    if difference >= 0 {
        favorite
    } else {
        100 - favorite
    }
}

/// Rating difference that corresponds to a score. The score is given in half points, so 5 out of
/// 8 half points are two and a half points in four games.
pub fn difference_for_score(half_points: i32, games: i32) -> i32 {
    // Percentage rounded to the nearest whole number, half rounded up
    let percentage = (100 * half_points + games) / (2 * games);
    if percentage >= 50 {
        DIFFERENCE_FOR_SCORE[(percentage - 50) as usize]
    } else {
        -DIFFERENCE_FOR_SCORE[(50 - percentage) as usize]
    }
}

/// One rated game: the rating of the opponent and the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatedGame {
    pub opponent: Rating,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RatingReport {
    /// The player was already rated
    Change {
        games: usize,
        score: HalfPoints,
        expected_score: f64,
        /// K really applied, after the limit of 700 for K x games. None if K is not known, as
        /// happens with a tournament imported from a file
        k_factor: Option<u8>,
        /// Without rounding, because FIDE rounds the sum of the whole rating period
        change: Option<f64>,
    },
    /// The player was unrated. FIDE publishes the rating when the player has 5 of these games,
    /// which may come from several tournaments, and only if it is at least 1400.
    Initial {
        games: usize,
        score: HalfPoints,
        rating: Rating,
    },
    /// No game counts for the rating of this player
    Nothing,
}

/// Effect of the tournament on the rating of a participant.
pub fn rating_report(tournament: &Tournament, participant: ParticipantId) -> RatingReport {
    let Some(data) = tournament.participant(participant) else {
        return RatingReport::Nothing;
    };
    let games = rated_games(tournament, participant);
    let category = tournament.config().time_control.category;
    match data.rating_at_start {
        Some(rating) => rating_change(rating, data.k_factor, category, &games),
        None => initial_rating(&games),
    }
}

/// Games over the board against rated opponents.
fn rated_games(tournament: &Tournament, participant: ParticipantId) -> Vec<RatedGame> {
    history(tournament, participant)
        .iter()
        .filter_map(|record| {
            let RecordKind::Played { outcome, .. } = record.kind else {
                return None;
            };
            let opponent = tournament.participant(record.opponent?)?.rating_at_start?;
            Some(RatedGame { opponent, outcome })
        })
        .collect()
}

pub fn half_points(outcome: Outcome) -> HalfPoints {
    match outcome {
        Outcome::Win => 2,
        Outcome::Draw => 1,
        Outcome::Loss => 0,
    }
}

/// Article 8.3
pub fn rating_change(
    rating: Rating,
    k_factor: Option<u8>,
    category: GameCategory,
    games: &[RatedGame],
) -> RatingReport {
    let own = i32::from(rating.0);
    let mut counted = 0;
    let mut score = 0;
    let mut expected_percent = 0;
    for game in games {
        let opponent = i32::from(game.opponent.0);
        let mut difference = own - opponent;
        if category == GameCategory::Standard {
            // Since 1 October 2025 the limit of 400 is only for players below 2650
            if own < 2650 {
                difference = difference.clamp(-400, 400);
            }
        } else {
            // Since 1 December 2024 the very uneven games of the top players are not rated
            if difference.abs() >= 600 && own.max(opponent) > 2600 {
                continue;
            }
            difference = difference.clamp(-400, 400);
        }
        counted += 1;
        score += half_points(game.outcome);
        expected_percent += scoring_probability(difference);
    }
    if counted == 0 {
        return RatingReport::Nothing;
    }

    let limit = u8::try_from(700 / counted).unwrap_or(u8::MAX);
    let k_factor = k_factor.map(|k_factor| k_factor.min(limit));
    let difference = 50 * i32::from(score) - expected_percent;
    RatingReport::Change {
        games: counted,
        score,
        expected_score: f64::from(expected_percent) / 100.0,
        k_factor,
        change: k_factor.map(|k_factor| f64::from(difference * i32::from(k_factor)) / 100.0),
    }
}

/// Article 8.2. Two draws against opponents rated 1800 are added to the real games.
pub fn initial_rating(games: &[RatedGame]) -> RatingReport {
    let score: HalfPoints = games.iter().map(|game| half_points(game.outcome)).sum();
    if score == 0 {
        return RatingReport::Nothing; // a first event without points is disregarded
    }
    let total_games = games.len() as i32 + 2;
    let sum: i32 = games.iter().map(|game| i32::from(game.opponent.0)).sum();
    let average = f64::from(sum + 2 * HYPOTHETICAL_OPPONENT) / f64::from(total_games);
    let difference = difference_for_score(i32::from(score) + 2, total_games);
    let rating = (average + f64::from(difference)).round() as i32;
    RatingReport::Initial {
        games: games.len(),
        score,
        rating: Rating(rating.clamp(0, MAXIMUM_INITIAL_RATING) as u16),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(opponent: u16, outcome: Outcome) -> RatedGame {
        RatedGame {
            opponent: Rating(opponent),
            outcome,
        }
    }

    fn change(rating: u16, k: u8, category: GameCategory, games: &[RatedGame]) -> f64 {
        match rating_change(Rating(rating), Some(k), category, games) {
            RatingReport::Change { change, .. } => change.unwrap(),
            _ => 0.0,
        }
    }

    #[test]
    fn probability_table_edges() {
        for (difference, expected) in [
            (0, 50),
            (3, 50),
            (4, 51),
            (-4, 49),
            (98, 63),
            (99, 64),
            (344, 88),
            (345, 89),
            (400, 92),
            (-400, 8),
            (735, 99),
            (736, 100),
            (-736, 0),
        ] {
            assert_eq!(
                scoring_probability(difference),
                expected,
                "difference {difference}"
            );
        }
    }

    #[test]
    fn score_table() {
        assert_eq!(difference_for_score(9, 9), 0);
        assert_eq!(difference_for_score(18, 9), 800);
        assert_eq!(difference_for_score(0, 9), -800);
        assert_eq!(difference_for_score(3, 2), 193); // 75%
        assert_eq!(difference_for_score(1, 2), -193); // 25%
    }

    #[test]
    fn change_of_a_rated_player() {
        let games = [
            game(1500, Outcome::Win),  // +100, expected 0.64
            game(1700, Outcome::Draw), // -100, expected 0.36
            game(1600, Outcome::Loss), // expected 0.50
        ];
        // 1.5 points scored, 1.5 expected
        assert_eq!(change(1600, 20, GameCategory::Standard, &games), 0.0);
        assert_eq!(change(1600, 20, GameCategory::Standard, &games[..1]), 7.2);
    }

    #[test]
    fn without_k_there_is_only_an_expected_score() {
        let games = [game(1600, Outcome::Win)];
        let report = rating_change(Rating(1600), None, GameCategory::Standard, &games);
        let expected = RatingReport::Change {
            games: 1,
            score: 2,
            expected_score: 0.5,
            k_factor: None,
            change: None,
        };
        assert_eq!(report, expected);
    }

    #[test]
    fn limit_of_400_points() {
        let easy_win = [game(1500, Outcome::Win)];
        assert_eq!(change(2500, 10, GameCategory::Standard, &easy_win), 0.8);
        assert_eq!(change(2700, 10, GameCategory::Standard, &easy_win), 0.0);
        // In rapid that game is not even rated for a 2700 player
        let report = rating_change(Rating(2700), Some(10), GameCategory::Rapid, &easy_win);
        assert_eq!(report, RatingReport::Nothing);
        assert_eq!(change(2500, 10, GameCategory::Rapid, &easy_win), 0.8);
    }

    #[test]
    fn k_is_reduced_with_many_games() {
        let games = vec![game(1600, Outcome::Win); 20];
        assert_eq!(change(1600, 40, GameCategory::Blitz, &games), 350.0); // K 35 x 20 x 0.5
    }

    #[test]
    fn first_rating() {
        // (5 x 1600 + 2 x 1800) / 7 = 1657.14, and 3.5 points in 7 games is a 50%
        let games = [
            game(1600, Outcome::Win),
            game(1600, Outcome::Win),
            game(1600, Outcome::Draw),
            game(1600, Outcome::Loss),
            game(1600, Outcome::Loss),
        ];
        let expected = RatingReport::Initial {
            games: 5,
            score: 5,
            rating: Rating(1657),
        };
        assert_eq!(initial_rating(&games), expected);
        assert_eq!(initial_rating(&games[3..]), RatingReport::Nothing);
        let wins = [game(2300, Outcome::Win); 9];
        let RatingReport::Initial { rating, .. } = initial_rating(&wins) else {
            panic!()
        };
        assert_eq!(rating, Rating(2200));
    }
}
