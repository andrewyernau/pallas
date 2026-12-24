//! Compares the rating changes with the ones that FIDE has published.

use pallas::engine::history::Outcome;
use pallas::engine::rating::{RatedGame, RatingReport, rating_change};
use pallas::model::players::Rating;
use pallas::model::tournaments::GameCategory;

fn change(rating: u16, k_factor: u8, games: &[RatedGame]) -> f64 {
    let category = GameCategory::Standard;
    match rating_change(Rating(rating), Some(k_factor), category, games) {
        RatingReport::Change { change, .. } => change.unwrap(),
        report => panic!("{report:?}"),
    }
}

#[test]
fn gives_the_changes_published_by_fide() {
    let mut total_games = 0;
    for line in include_str!("fixtures/published_rating_changes.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut values = line.split(' ');
        let rating = values.next().unwrap().parse().unwrap();
        let k_factor = values.next().unwrap().parse().unwrap();
        let total: f64 = values.next().unwrap().parse().unwrap();

        let mut games = Vec::new();
        for value in values {
            let [opponent, score, published] = value.split(':').collect::<Vec<_>>()[..] else {
                panic!("{value} is not a game");
            };
            let game = RatedGame {
                opponent: Rating(opponent.parse().unwrap()),
                outcome: match score {
                    "1.00" => Outcome::Win,
                    "0.50" => Outcome::Draw,
                    "0.00" => Outcome::Loss,
                    _ => panic!("{score} is not a score"),
                },
            };
            let published: f64 = published.parse().unwrap();
            assert_close(change(rating, 1, &[game]), published, value);
            games.push(game);
        }
        assert_close(change(rating, k_factor, &games), total, line);
        total_games += games.len();
    }
    assert_eq!(total_games, 533);
}

fn assert_close(calculated: f64, published: f64, case: &str) {
    assert!(
        (calculated - published).abs() < 0.001,
        "{calculated} instead of {published} in {case}"
    );
}
