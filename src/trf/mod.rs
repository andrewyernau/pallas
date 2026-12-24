//! Tournament Report File, the text format that FIDE uses to exchange tournaments. The version
//! of 2026 (TRF26, appendix A of C.02.03) is written, and the previous ones can also be read.
//!
//! Every line starts with a number of three digits that says what it holds. The rest is found by
//! its position in the line, and the positions in this module are the ones of the document.

mod build;
mod check;
mod parse;
mod report;
mod write;

use std::fmt;

use crate::model::tournaments::ValidationProblem;

pub use build::ImportedTournament;
pub use check::{Difference, Report, check};
pub use parse::TrfFile;
pub use report::{MissingData, missing_data};
pub use write::write;

/// Codes of the pairing systems that Pallas has (annex ETT26)
const DUTCH: &str = "FIDE_DUTCH_2026";
const DUTCH_WITH_BAKU: &str = "FIDE_DUTCH_2026_BAKU";
const ROUND_ROBIN: &str = "BERGER_ROUNDROBIN";
/// The Berger tables twice, with the last two rounds of the first time in reverse order
const DOUBLE_ROUND_ROBIN: &str = "FIDE_DOUBLEROUNDROBIN";

/// Why a file cannot be imported. The lines start at 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrfError {
    NoPlayers,
    /// Something in the line is not written as the format says
    InvalidLine(usize),
    /// Teams, prohibited pairings and other data that Pallas does not have
    UnsupportedRecord(usize),
    /// Full-point byes and games of less than one move
    UnsupportedResult(usize),
    UnsupportedSystem(String),
    UnsupportedTieBreak(String),
    /// The boards of a round robin that is not over are not the ones of its tables
    NotInBergerTables(usize),
    /// The virtual points are not the ones of the Baku system
    UnsupportedAcceleration,
    /// Two players have the same number, or the same FIDE identifier
    RepeatedPlayer(u16),
    /// The cell of a player does not agree with the one of the opponent
    Contradiction {
        player: u16,
        round: usize,
    },
    /// A round has boards without a result, and it is not the last one
    UnfinishedRound(usize),
    Invalid(Vec<ValidationProblem>),
}

impl fmt::Display for TrfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrfError::NoPlayers => write!(f, "there are no players"),
            TrfError::InvalidLine(line) => write!(f, "line {line} is not valid"),
            TrfError::UnsupportedRecord(line) => {
                write!(f, "line {line} has data that is not supported")
            }
            TrfError::UnsupportedResult(line) => {
                write!(f, "line {line} has a result that is not supported")
            }
            TrfError::NotInBergerTables(round) => {
                write!(f, "round {round} does not follow the Berger tables")
            }
            TrfError::UnsupportedSystem(code) => write!(f, "the system {code} is not supported"),
            TrfError::UnsupportedTieBreak(code) => {
                write!(f, "the tie-break {code} is not supported")
            }
            TrfError::UnsupportedAcceleration => {
                write!(f, "the virtual points are not the ones of the Baku system")
            }
            TrfError::RepeatedPlayer(player) => write!(f, "player {player} is repeated"),
            TrfError::Contradiction { player, round } => write!(
                f,
                "round {round} of player {player} does not agree with the opponent"
            ),
            TrfError::UnfinishedRound(round) => write!(f, "round {round} is not finished"),
            TrfError::Invalid(problems) => write!(f, "the tournament has problems {problems:?}"),
        }
    }
}

impl std::error::Error for TrfError {}
