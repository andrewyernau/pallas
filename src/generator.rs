//! Plays random tournaments, to test Pallas and other programs with them.

use crate::common::date::Date;
use crate::engine::rating::scoring_probability;
use crate::model::participants::ParticipantStatus;
use crate::model::players::{ListedRating, Player, PlayerId, Rating};
use crate::model::rounds::{Color, GameOutcome, GameResult, RoundNumber};
use crate::model::tie_breaks::TieBreak;
use crate::model::tournaments::{
    AccelerationSystem, ByePolicy, GameCategory, Location, PairingSystem, RatingConfig,
    ScoringSystem, TimeControl, Tournament, TournamentConfig, TournamentError, TournamentId,
};

/// The percentages go from 0 to 100.
#[derive(Debug, Clone)]
pub struct Settings {
    pub players: u16,
    pub system: PairingSystem,
    /// Not used in a round robin, where they depend on the players
    pub rounds: RoundNumber,
    pub lowest_rating: u16,
    pub highest_rating: u16,
    pub acceleration: Option<AccelerationSystem>,
    pub tie_breaks: Vec<TieBreak>,
    /// Games drawn between players with the same rating. There are fewer in uneven games
    pub draws: u8,
    /// Games where somebody does not show up
    pub forfeits: u8,
    /// Players who ask for a half-point bye in each round. A round robin does not have them, nor
    /// the absences
    pub half_point_byes: u8,
    /// Players who announce that they will miss the round
    pub absences: u8,
    /// Players who leave after each round
    pub withdrawals: u8,
}

/// The same settings and the same seed always give the same tournament. It fails when a round
/// has no legal pairing, which can happen with few players and many rounds.
pub fn generate(settings: &Settings, seed: u64) -> Result<Tournament, TournamentError> {
    let mut random = Random(seed);
    let mut tournament = register_players(settings, seed, &mut random)?;
    tournament.mark_ready()?;
    let initial_color = if random.happens(50) {
        Color::White
    } else {
        Color::Black
    };
    tournament.start(initial_color)?;
    while let Some(round) = tournament.next_round() {
        choose_who_is_missing(&mut tournament, settings, round, &mut random)?;
        tournament.pair_next_round()?;
        tournament.publish_round()?;
        play_round(&mut tournament, settings, round, &mut random)?;
        tournament.complete_round()?;
    }
    Ok(tournament)
}

fn register_players(
    settings: &Settings,
    seed: u64,
    random: &mut Random,
) -> Result<Tournament, TournamentError> {
    let config = TournamentConfig {
        number_of_rounds: settings.rounds,
        pairing_system: settings.system,
        scoring: ScoringSystem::CLASSIC,
        tie_breaks: settings.tie_breaks.clone(),
        rating: RatingConfig::NotRated,
        bye_policy: ByePolicy {
            pairing_allocated: ScoringSystem::CLASSIC.win,
            half_point: ScoringSystem::CLASSIC.draw,
            max_requested_byes: settings.rounds,
        },
        time_control: TimeControl {
            category: GameCategory::Standard,
            base_minutes: 90,
            increment_seconds: 30,
        },
        acceleration: settings.acceleration,
    };
    let date = Date::new(2026, 2, 1).expect("the date exists");
    let mut tournament = Tournament::new(
        TournamentId(1),
        format!("Random tournament {seed}"),
        Location::default(),
        date,
        date,
        config,
    );
    let range = u64::from(
        settings
            .highest_rating
            .saturating_sub(settings.lowest_rating),
    ) + 1;
    for number in 1..=settings.players {
        let rating = settings.lowest_rating + random.below(range) as u16;
        tournament.register(&Player {
            id: PlayerId(number.into()),
            first_name: "Random".to_string(),
            last_name: format!("Player{number:04}"),
            national_id: None,
            sex: None,
            birth: None,
            fide_id: None,
            federation: None,
            title: None,
            standard_rating: Some(ListedRating {
                rating: Rating(rating),
                k_factor: 20,
            }),
            rapid_rating: None,
            blitz_rating: None,
        })?;
    }
    Ok(tournament)
}

fn choose_who_is_missing(
    tournament: &mut Tournament,
    settings: &Settings,
    round: RoundNumber,
    random: &mut Random,
) -> Result<(), TournamentError> {
    for participant in tournament.participants().to_vec() {
        if participant.status != ParticipantStatus::Active {
            continue;
        }
        if round > 1 && random.happens(settings.withdrawals) {
            tournament.withdraw(participant.id)?;
        } else if settings.system.is_round_robin() {
            continue;
        } else if random.happens(settings.half_point_byes) {
            tournament.request_half_point_bye(participant.id, round)?;
        } else if random.happens(settings.absences) {
            tournament.request_zero_point_bye(participant.id, round)?;
        }
    }
    Ok(())
}

fn play_round(
    tournament: &mut Tournament,
    settings: &Settings,
    round: RoundNumber,
    random: &mut Random,
) -> Result<(), TournamentError> {
    let pairings = tournament.rounds()[usize::from(round) - 1].pairings.clone();
    for pairing in pairings {
        if pairing.result.is_some() {
            continue; // somebody has left
        }
        let rating = |id| {
            let participant = tournament.participant(id);
            let rating = participant.and_then(|participant| participant.rating_at_start);
            rating.map_or(0, |rating| i32::from(rating.0))
        };
        let difference = rating(pairing.white) - rating(pairing.black);
        let result = if random.happens(settings.forfeits) {
            match random.below(5) {
                0 => GameResult::DoubleForfeit,
                1 | 2 => GameResult::WhiteForfeitWin,
                _ => GameResult::BlackForfeitWin,
            }
        } else {
            GameResult::Played(play_game(difference, settings.draws, random))
        };
        tournament.set_result(round, pairing.board, result)?;
    }
    Ok(())
}

/// Each player scores on average what the FIDE table expects, whatever the percentage of draws.
/// The difference is the rating of White minus the one of Black.
fn play_game(difference: i32, draws: u8, random: &mut Random) -> GameOutcome {
    let expected = scoring_probability(difference);
    let draws = i32::from(draws).min(2 * expected.min(100 - expected));
    // In half percentages, because a draw is half a point for each one
    let white_wins = 2 * expected - draws;
    let number = random.below(200) as i32;
    if number < white_wins {
        GameOutcome::WhiteWin
    } else if number < white_wins + 2 * draws {
        GameOutcome::Draw
    } else {
        GameOutcome::BlackWin
    }
}

/// SplitMix64. It gives the same numbers in every computer and in every version of Pallas.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut number = self.0;
        number = (number ^ (number >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        number = (number ^ (number >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        number ^ (number >> 31)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }

    fn happens(&mut self, percentage: u8) -> bool {
        self.below(100) < percentage.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_follow_the_rating_difference() {
        let mut random = Random(1);
        for (difference, draws) in [(0, 0), (0, 100), (200, 30), (-350, 50), (900, 50)] {
            let games = 20_000;
            let mut half_points = 0;
            for _ in 0..games {
                half_points += match play_game(difference, draws, &mut random) {
                    GameOutcome::WhiteWin => 2,
                    GameOutcome::Draw => 1,
                    GameOutcome::BlackWin => 0,
                };
            }
            let score = 50.0 * f64::from(half_points) / f64::from(games);
            let expected = f64::from(scoring_probability(difference));
            assert!((score - expected).abs() < 1.5, "{difference} gives {score}");
        }
    }
}
