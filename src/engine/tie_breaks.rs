//! Value of each tie-break (C.07). The numbers in the comments are the articles.

use std::collections::HashMap;

use super::history::{Outcome, RecordKind, RoundRecord, counted_history};
use super::rating::{difference_for_score, half_points, scoring_probability};
use crate::model::participants::ParticipantId;
use crate::model::rounds::Color;
use crate::model::tie_breaks::{Cut, Forfeits, TieBreak};
use crate::model::tournaments::{HalfPoints, ScoringSystem, Tournament};

/// Results of everybody. Players are handled by their position in the list of participants.
#[derive(Clone)]
pub struct Crosstable {
    /// The forfeits of a round robin are like any other game, except in the tie-breaks about
    /// ratings and about the own games (15.2)
    is_round_robin: bool,
    scoring: ScoringSystem,
    /// None = unrated
    ratings: Vec<Option<i32>>,
    records: Vec<Vec<RoundRecord>>,
    positions: HashMap<ParticipantId, usize>,
}

/// What a round adds to Buchholz or Sonneborn-Berger.
#[derive(Clone, Copy)]
struct Contribution {
    /// Score of the opponent, or of the dummy opponent in an unplayed round
    opponent_score: f64,
    value: f64,
    is_voluntary_absence: bool,
}

impl Crosstable {
    pub fn new(tournament: &Tournament) -> Self {
        let participants = tournament.participants();
        Crosstable {
            is_round_robin: tournament.config().pairing_system.is_round_robin(),
            scoring: tournament.config().scoring,
            ratings: participants
                .iter()
                .map(|p| p.rating_at_start.map(|rating| i32::from(rating.0)))
                .collect(),
            records: participants
                .iter()
                .map(|p| counted_history(tournament, p.id))
                .collect(),
            positions: participants
                .iter()
                .enumerate()
                .map(|(i, p)| (p.id, i))
                .collect(),
        }
    }

    pub fn points(&self, player: usize) -> HalfPoints {
        self.records[player]
            .iter()
            .map(|record| record.points)
            .sum()
    }

    fn opponent(&self, record: &RoundRecord) -> Option<usize> {
        self.positions.get(&record.opponent?).copied()
    }

    /// Opponents faced over the board.
    fn played_opponents(&self, player: usize) -> Vec<usize> {
        self.records[player]
            .iter()
            .filter(|record| record.was_played())
            .filter_map(|record| self.opponent(record))
            .collect()
    }

    fn count(&self, player: usize, condition: impl Fn(&RoundRecord) -> bool) -> f64 {
        self.records[player]
            .iter()
            .filter(|record| condition(record))
            .count() as f64
    }

    pub fn value(&self, tie_break: TieBreak, player: usize) -> f64 {
        match tie_break {
            TieBreak::Buchholz(cut, forfeits) => self.buchholz(player, cut, forfeits),
            TieBreak::ForeBuchholz(cut, forfeits) => {
                self.with_last_round_drawn().buchholz(player, cut, forfeits)
            }
            TieBreak::AverageOpponentsBuchholz => self.average_of_opponents(player, |opponent| {
                self.buchholz(opponent, Cut::None, Forfeits::AsUnplayed)
            }),
            TieBreak::AverageOpponentsForeBuchholz => {
                let fore = self.with_last_round_drawn();
                self.average_of_opponents(player, |opponent| {
                    fore.buchholz(opponent, Cut::None, Forfeits::AsUnplayed)
                })
            }
            TieBreak::SonnebornBerger(cut, forfeits) => {
                self.sonneborn_berger(player, cut, forfeits)
            }
            TieBreak::Koya(limit) => self.koya(player, limit),
            // It depends on who is tied, so `direct_encounter` computes it
            TieBreak::DirectEncounter(_) => 0.0,
            // 7.1 to 7.4
            TieBreak::NumberOfWins => self.count(player, |r| r.points == self.scoring.win),
            TieBreak::GamesWon => self.count(player, is_win_over_the_board),
            TieBreak::GamesWithBlack => {
                self.count(player, |r| r.played_color() == Some(Color::Black))
            }
            TieBreak::GamesWonWithBlack => self.count(player, |r| {
                is_win_over_the_board(r) && r.played_color() == Some(Color::Black)
            }),
            TieBreak::ProgressiveScores(cut) => {
                let scores = self.progressive_scores(player);
                scores.iter().skip(cut.lowest()).sum()
            }
            TieBreak::RoundsElectedToPlay => self.count(player, |r| !is_voluntary_absence(r)), // 7.6
            TieBreak::StandardPoints => self.standard_points(player),
            TieBreak::PairingNumber(_) => (player + 1) as f64, // participants are sorted by it
            TieBreak::AverageRatingOpponents(cut) => self.average_rating(player, cut),
            TieBreak::TournamentPerformance => self.tournament_performance(player),
            TieBreak::PerfectPerformance => self.perfect_performance(player),
            TieBreak::AveragePerformanceOpponents => round_half_up(
                self.average_of_opponents(player, |opponent| self.tournament_performance(opponent)),
            ),
            TieBreak::AveragePerfectPerformanceOpponents => round_half_up(
                self.average_of_opponents(player, |opponent| self.perfect_performance(opponent)),
            ),
            TieBreak::Rating(_) => self.ratings[player].map_or(0.0, f64::from),
        }
    }

    fn average_of_opponents(&self, player: usize, value: impl Fn(usize) -> f64) -> f64 {
        average(
            &self
                .played_opponents(player)
                .into_iter()
                .map(value)
                .collect::<Vec<_>>(),
        )
    }

    /// 7.5 Score after each round
    fn progressive_scores(&self, player: usize) -> Vec<f64> {
        let mut score = 0;
        let mut scores = Vec::new();
        for record in &self.records[player] {
            score += record.points;
            scores.push(to_points(score));
        }
        scores
    }

    /// 9.2 Points against the opponents who reached half of the points, or the moved limit.
    /// Forfeits count too.
    fn koya(&self, player: usize, limit: i8) -> f64 {
        let rounds = self.rounds_to_score(player) as i32;
        let needed = i32::from(self.scoring.win) * rounds / 2 + i32::from(limit);
        let points: HalfPoints = self.records[player]
            .iter()
            .filter(|record| {
                self.opponent(record)
                    .is_some_and(|opponent| i32::from(self.points(opponent)) >= needed)
            })
            .map(|record| record.points)
            .sum();
        to_points(points)
    }

    /// In a round robin nobody can score in the round of rest, nor against those who left.
    fn rounds_to_score(&self, player: usize) -> usize {
        let records = self.records[player].iter();
        records
            .filter(|record| !self.is_round_robin || record.opponent.is_some())
            .count()
    }

    /// 7.7 One point for scoring more than the opponent and half for scoring the same. Without a
    /// game, the points are compared with those of a draw.
    fn standard_points(&self, player: usize) -> f64 {
        let mut total = 0.0;
        for (round, record) in self.records[player].iter().enumerate() {
            let rival_points = match self.opponent(record) {
                Some(opponent) if record.was_played() => self.records[opponent][round].points,
                _ => self.scoring.draw,
            };
            if record.points > rival_points {
                total += 1.0;
            } else if record.points == rival_points {
                total += 0.5;
            }
        }
        total
    }
}

/// Buchholz and Sonneborn-Berger, with the rules for unplayed rounds (article 16)
impl Crosstable {
    /// Score of a player when it counts for the tie-breaks of the opponents (16.3). The byes
    /// requested for the end of the tournament count as draws.
    fn adjusted_score(&self, player: usize) -> HalfPoints {
        if self.is_round_robin {
            return self.points(player);
        }
        let mut score = 0;
        let mut plays_later = false;
        for record in self.records[player].iter().rev() {
            let is_requested_bye = matches!(
                record.kind,
                RecordKind::HalfPointBye | RecordKind::ZeroPointBye
            );
            score += if is_requested_bye && !plays_later {
                self.scoring.draw
            } else {
                record.points
            };
            if !is_voluntary_absence(record) {
                plays_later = true;
            }
        }
        score
    }

    /// Score of the opponent in that round. In an unplayed round it is a dummy with the same
    /// score as the player, up to a limit (16.4).
    fn opponent_score(&self, player: usize, record: &RoundRecord, forfeits: Forfeits) -> f64 {
        let scheduled = self
            .opponent(record)
            .map(|opponent| self.adjusted_score(opponent));
        let score = match scheduled {
            Some(score) if record.was_played() || forfeits == Forfeits::AsPlayed => score,
            Some(score) => score.min(self.points(player)),
            None => {
                let rounds = self.records[player].len() as HalfPoints;
                self.points(player).min(self.scoring.draw * rounds)
            }
        };
        to_points(score)
    }

    /// 8.1 Sum of the scores of the opponents
    fn buchholz(&self, player: usize, cut: Cut, forfeits: Forfeits) -> f64 {
        let contributions = self.records[player]
            .iter()
            .map(|record| {
                let score = self.opponent_score(player, record, forfeits);
                self.contribution(record, forfeits, score, score)
            })
            .collect();
        sum_after_cuts(contributions, cut)
    }

    /// 9.1 Score of each opponent multiplied by the points scored against them
    fn sonneborn_berger(&self, player: usize, cut: Cut, forfeits: Forfeits) -> f64 {
        let forfeits = self.forfeits(forfeits);
        let contributions = self.records[player]
            .iter()
            .filter(|record| !self.is_round_robin || record.opponent.is_some())
            .map(|record| {
                let score = self.opponent_score(player, record, forfeits);
                self.contribution(record, forfeits, score, score * to_points(record.points))
            })
            .collect();
        sum_after_cuts(contributions, cut)
    }

    fn forfeits(&self, chosen: Forfeits) -> Forfeits {
        if self.is_round_robin {
            Forfeits::AsPlayed
        } else {
            chosen
        }
    }

    fn contribution(
        &self,
        record: &RoundRecord,
        forfeits: Forfeits,
        opponent_score: f64,
        value: f64,
    ) -> Contribution {
        // A forfeited game that counts as played is not an absence
        let counts_as_played = record.opponent.is_some() && forfeits == Forfeits::AsPlayed;
        Contribution {
            opponent_score,
            value,
            is_voluntary_absence: is_voluntary_absence(record) && !counts_as_played,
        }
    }

    /// 8.3 As if every game of the last round had ended in a draw
    fn with_last_round_drawn(&self) -> Crosstable {
        let mut crosstable = self.clone();
        for records in &mut crosstable.records {
            if let Some(record) = records.last_mut()
                && record.opponent.is_some()
            {
                let color = record.played_color().unwrap_or(Color::White);
                record.kind = RecordKind::Played {
                    color,
                    outcome: Outcome::Draw,
                };
                record.points = self.scoring.draw;
            }
        }
        crosstable
    }
}

/// Tie-breaks based on ratings (article 10)
impl Crosstable {
    fn opponent_ratings(&self, player: usize) -> Vec<i32> {
        self.played_opponents(player)
            .into_iter()
            .filter_map(|o| self.ratings[o])
            .collect()
    }

    /// 10.1
    fn average_rating(&self, player: usize, cut: Cut) -> f64 {
        let mut ratings = self.opponent_ratings(player);
        ratings.sort();
        ratings.truncate(ratings.len().saturating_sub(cut.highest()));
        let kept: Vec<f64> = ratings
            .into_iter()
            .skip(cut.lowest())
            .map(f64::from)
            .collect();
        round_half_up(average(&kept))
    }

    /// Half points over the board, always counting 1, half and 0
    fn half_points_over_the_board(&self, player: usize) -> i32 {
        self.records[player]
            .iter()
            .map(|record| match record.kind {
                RecordKind::Played { outcome, .. } => i32::from(half_points(outcome)),
                _ => 0,
            })
            .sum()
    }

    /// 10.2
    fn tournament_performance(&self, player: usize) -> f64 {
        let games = self.played_opponents(player).len() as i32;
        if games == 0 {
            return 0.0;
        }
        let score = self.half_points_over_the_board(player);
        self.average_rating(player, Cut::None) + f64::from(difference_for_score(score, games))
    }

    /// 10.3 The lowest rating whose expected score reaches the real one
    fn perfect_performance(&self, player: usize) -> f64 {
        let ratings = self.opponent_ratings(player);
        let (Some(&lowest), Some(&highest)) = (ratings.iter().min(), ratings.iter().max()) else {
            return 0.0;
        };
        let score = self.half_points_over_the_board(player);
        if score == 0 {
            return f64::from(lowest - 800);
        }
        let expected_reaches_score = |rating: i32| {
            let expected: i32 = ratings
                .iter()
                .map(|r| scoring_probability(rating - r))
                .sum();
            expected >= 50 * score
        };
        // 800 points above everybody the expected score is already the maximum
        let performance = (lowest - 800..=highest + 800).find(|&r| expected_reaches_score(r));
        f64::from(performance.unwrap_or(highest + 800))
    }
}

/// Position of each tied player after looking only at the games among them (article 6). The best
/// is 1, and those who remain tied get the same position.
pub fn direct_encounter(crosstable: &Crosstable, tied: &[usize], forfeits: Forfeits) -> Vec<f64> {
    let forfeits = crosstable.forfeits(forfeits);
    let mut positions = HashMap::new();
    rank_by_encounters(crosstable, tied, forfeits, 1, &mut positions);
    tied.iter().map(|player| positions[player] as f64).collect()
}

fn rank_by_encounters(
    crosstable: &Crosstable,
    group: &[usize],
    forfeits: Forfeits,
    first_position: usize,
    positions: &mut HashMap<usize, usize>,
) {
    // Lowest and highest score of each player against the rest of the group. They are the same
    // when all the games were played (6.1).
    let scoring = crosstable.scoring;
    let mut scores: Vec<(usize, f64, f64)> = group
        .iter()
        .map(|&player| {
            // Two players can be paired again after a forfeit. When forfeits count as played,
            // they have more than one result and the average is used (6.1.2)
            let mut results: HashMap<usize, Vec<f64>> = HashMap::new();
            for record in &crosstable.records[player] {
                let counts = record.was_played() || forfeits == Forfeits::AsPlayed;
                if let Some(opponent) = crosstable.opponent(record)
                    && counts
                    && group.contains(&opponent)
                {
                    let points = to_points(record.points);
                    results.entry(opponent).or_default().push(points);
                }
            }
            let score: f64 = results.values().map(|points| average(points)).sum();
            let missing = (group.len() - 1 - results.len()) as f64;
            (
                player,
                score + missing * to_points(scoring.loss),
                score + missing * to_points(scoring.win),
            )
        })
        .collect();
    scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    let everybody_met = scores.iter().all(|&(_, lowest, highest)| lowest == highest);

    if everybody_met {
        // 6.2 The scores decide, and the players still tied are compared again among themselves
        let subgroups: Vec<Vec<usize>> = scores
            .chunk_by(|a, b| a.1 == b.1)
            .map(|chunk| chunk.iter().map(|&(player, _, _)| player).collect())
            .collect();
        if subgroups.len() > 1 {
            let mut position = first_position;
            for subgroup in subgroups {
                rank_by_encounters(crosstable, &subgroup, forfeits, position, positions);
                position += subgroup.len();
            }
            return;
        }
    } else {
        // 6.3 Only those who are first whatever happens in the missing games get their position
        let mut decided = 0;
        while decided < scores.len() {
            let (player, lowest, _) = scores[decided];
            let is_alone = scores[decided + 1..]
                .iter()
                .all(|&(_, _, highest)| lowest > highest);
            if !is_alone {
                break;
            }
            positions.insert(player, first_position + decided);
            decided += 1;
        }
        if decided == scores.len() {
            return;
        }
        if decided > 0 {
            let rest: Vec<usize> = scores[decided..]
                .iter()
                .map(|&(player, _, _)| player)
                .collect();
            rank_by_encounters(
                crosstable,
                &rest,
                forfeits,
                first_position + decided,
                positions,
            );
            return;
        }
    }

    for &player in group {
        positions.insert(player, first_position);
    }
}

/// The modifiers leave out the opponents with the lowest and the highest scores (article 14).
fn sum_after_cuts(mut contributions: Vec<Contribution>, cut: Cut) -> f64 {
    contributions.sort_by(|a, b| {
        let by_opponent = a.opponent_score.total_cmp(&b.opponent_score);
        by_opponent.then(a.value.total_cmp(&b.value))
    });
    for _ in 0..cut.lowest().min(contributions.len()) {
        // 16.5.1 With voluntary absences, the lowest of them is cut unless the least significant
        // value is higher
        let lowest_absence = (0..contributions.len())
            .filter(|&index| contributions[index].is_voluntary_absence)
            .min_by(|&a, &b| contributions[a].value.total_cmp(&contributions[b].value));
        let position = match lowest_absence {
            Some(absence) if contributions[absence].value >= contributions[0].value => absence,
            _ => 0,
        };
        contributions.remove(position);
    }
    contributions.truncate(contributions.len().saturating_sub(cut.highest()));
    contributions.iter().map(|c| c.value).sum()
}

/// Rounds where the participant was not available to play (16.1.2)
fn is_voluntary_absence(record: &RoundRecord) -> bool {
    matches!(
        record.kind,
        RecordKind::HalfPointBye | RecordKind::ZeroPointBye | RecordKind::ForfeitLoss
    )
}

fn is_win_over_the_board(record: &RoundRecord) -> bool {
    matches!(
        record.kind,
        RecordKind::Played {
            outcome: Outcome::Win,
            ..
        }
    )
}

fn to_points(half_points: HalfPoints) -> f64 {
    f64::from(half_points) / 2.0
}

fn average(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

fn round_half_up(value: f64) -> f64 {
    (value + 0.5).floor()
}
