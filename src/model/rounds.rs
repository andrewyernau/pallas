use serde::{Deserialize, Serialize};

use crate::model::participants::ParticipantId;

pub type RoundNumber = u8;
pub type BoardNumber = u16;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Round {
    pub number: RoundNumber,
    pub status: RoundStatus,

    pub pairings: Vec<Pairing>, // Here we will allocate all player pairings i-j per round
    // Vec, not Option: at most one pairing-allocated bye, but several players can request a bye
    pub byes: Vec<ByeAssignment>,
    /// The arbiter changed the calculated pairing, so it may not respect all the rules
    #[serde(default)]
    pub changed_by_hand: bool,
}

impl Round {
    pub fn has_all_results(&self) -> bool {
        self.pairings.iter().all(|pairing| pairing.result.is_some())
    }
}

/// Paired (draft, arbiter reviews) -> Published (locked) -> InProgress -> Completed
/// A round that has not been paired yet does not exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundStatus {
    Paired,
    Published,
    InProgress,
    Completed,
}

/// Here we place the parings -> once the specific pairing is finished
/// we can add the result value
/// F.e: Board 10
/// player A vs player B
/// wins white (player A) -> GameResult::Played(WhiteWin)
/// How many points that is (1-0, 2-0...) is decided by the ScoringSystem, not stored here.
///
/// A pairing always has two players. An odd player out is not a pairing, it is a bye.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pairing {
    pub board: BoardNumber,

    pub white: ParticipantId,
    pub black: ParticipantId,

    pub result: Option<GameResult>, // None = not finished yet
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn opposite(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameOutcome {
    WhiteWin,
    Draw,
    BlackWin,
}

/// Forfeits give points but don't count for rating nor as a played game
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameResult {
    Played(GameOutcome),

    WhiteForfeitWin,
    BlackForfeitWin,

    DoubleForfeit,
}

/// No opponent, no color, no rating. Its points come from ByePolicy (derived, not stored)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByeAssignment {
    pub participant: ParticipantId,
    pub kind: ByeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ByeKind {
    PairingAllocated, // odd number of players, usually worth a win
    HalfPoint,        // requested by the player
    ZeroPoint,        // requested by the player / absent
}
