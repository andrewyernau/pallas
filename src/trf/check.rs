//! Repeats the work of the program that made a file, to find where the results are different.

use std::collections::BTreeSet;
use std::fmt;

use super::{TrfError, TrfFile};
use crate::common::date::Date;
use crate::engine::pairing::{PairingError, pair_round};
use crate::engine::standings::standings;
use crate::model::participants::ParticipantId;
use crate::model::players::PlayerId;
use crate::model::rounds::{ByeAssignment, ByeKind, Pairing, Round, RoundNumber};
use crate::model::tournaments::{HalfPoints, Tournament, TournamentId};

pub struct Report {
    /// The tournament of the file, for whoever wants to look at it
    pub tournament: Tournament,
    /// Points and ranks can only be checked when the last round has all the results. The ranks
    /// also need to know the tie-breaks.
    pub checked_points: bool,
    pub checked_ranks: bool,
    pub differences: Vec<Difference>,
}

/// The players are named by their pairing number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Difference {
    Pairing {
        round: RoundNumber,
        /// White and black
        only_in_file: Vec<(u32, u32)>,
        only_calculated: Vec<(u32, u32)>,
        bye_in_file: Option<u32>,
        calculated_bye: Option<u32>,
    },
    /// The rules do not give any pairing for the players of that round
    NoPairing {
        round: RoundNumber,
        error: PairingError,
    },
    Points {
        player: u16,
        in_file: HalfPoints,
        calculated: HalfPoints,
    },
    Rank {
        player: u16,
        in_file: usize,
        calculated: usize,
    },
}

/// Pairs again every round, and calculates again the points and the ranks.
pub fn check(content: &[u8]) -> Result<Report, TrfError> {
    let any_date = Date::new(2026, 1, 1).expect("the date exists");
    let file = TrfFile::parse(content, "Tournament", any_date)?;
    // These can be imported when they are over, but they were paired with other rules
    if let Some(system) = &file.system
        && system.starts_with("FIDE_DUTCH_2017")
    {
        return Err(TrfError::UnsupportedSystem(system.clone()));
    }
    let written: Vec<_> = file
        .players
        .iter()
        .map(|player| (player.number, player.points, player.rank))
        .collect();
    let tournament = file
        .into_tournament(TournamentId(1), &[], PlayerId(1))?
        .tournament;

    let rounds = tournament.rounds().iter();
    let mut differences: Vec<Difference> = rounds
        .filter_map(|round| check_round(&tournament, round))
        .collect();

    let tie_breaks = &tournament.config().tie_breaks;
    let checked_points = tournament.rounds().iter().all(Round::has_all_results);
    let checked_ranks = checked_points && !tie_breaks.is_empty();
    let ranking = standings(&tournament, tie_breaks);
    for (player, points, rank) in written {
        let standing = ranking
            .iter()
            .find(|standing| standing.participant.0 == u32::from(player))
            .expect("every participant is in the standings");
        if let Some(in_file) = points
            && checked_points
            && in_file != standing.points
        {
            differences.push(Difference::Points {
                player,
                in_file,
                calculated: standing.points,
            });
        }
        if let Some(in_file) = rank
            && checked_ranks
            && in_file != standing.rank
        {
            differences.push(Difference::Rank {
                player,
                in_file,
                calculated: standing.rank,
            });
        }
    }
    Ok(Report {
        tournament,
        checked_points,
        checked_ranks,
        differences,
    })
}

fn check_round(tournament: &Tournament, round: &Round) -> Option<Difference> {
    let mut available: Vec<ParticipantId> = Vec::new();
    for pairing in &round.pairings {
        available.extend([pairing.white, pairing.black]);
    }
    let bye_in_file = allocated_bye(&round.byes);
    available.extend(bye_in_file);

    let paired = match pair_round(&tournament.before_round(round.number), &available) {
        Ok(paired) => paired,
        Err(error) => {
            return Some(Difference::NoPairing {
                round: round.number,
                error,
            });
        }
    };
    let in_file = numbers(&round.pairings);
    let calculated = numbers(&paired.pairings);
    if in_file == calculated && bye_in_file == paired.bye {
        return None;
    }
    Some(Difference::Pairing {
        round: round.number,
        only_in_file: in_file.difference(&calculated).copied().collect(),
        only_calculated: calculated.difference(&in_file).copied().collect(),
        bye_in_file: bye_in_file.map(|id| id.0),
        calculated_bye: paired.bye.map(|id| id.0),
    })
}

fn allocated_bye(byes: &[ByeAssignment]) -> Option<ParticipantId> {
    let bye = byes
        .iter()
        .find(|bye| bye.kind == ByeKind::PairingAllocated);
    bye.map(|bye| bye.participant)
}

/// In an imported tournament the identifiers are the pairing numbers.
fn numbers(pairings: &[Pairing]) -> BTreeSet<(u32, u32)> {
    pairings.iter().map(|p| (p.white.0, p.black.0)).collect()
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Difference::Pairing {
                round,
                only_in_file,
                only_calculated,
                bye_in_file,
                calculated_bye,
            } => {
                write!(
                    f,
                    "round {round} has {} in the file and {} calculated",
                    round_text(only_in_file, *bye_in_file),
                    round_text(only_calculated, *calculated_bye)
                )
            }
            Difference::NoPairing { round, error } => write!(f, "round {round}, {error}"),
            Difference::Points {
                player,
                in_file,
                calculated,
            } => write!(
                f,
                "player {player} has {:.1} points in the file and {:.1} calculated",
                f64::from(*in_file) / 2.0,
                f64::from(*calculated) / 2.0
            ),
            Difference::Rank {
                player,
                in_file,
                calculated,
            } => write!(
                f,
                "player {player} has rank {in_file} in the file and {calculated} calculated"
            ),
        }
    }
}

/// For instance `1-14 9-3 bye 7`, with White first.
fn round_text(pairs: &[(u32, u32)], bye: Option<u32>) -> String {
    let mut texts: Vec<String> = pairs.iter().map(|(w, b)| format!("{w}-{b}")).collect();
    if let Some(player) = bye {
        texts.push(format!("bye {player}"));
    }
    if texts.is_empty() {
        return "nothing else".to_string();
    }
    texts.join(" ")
}
