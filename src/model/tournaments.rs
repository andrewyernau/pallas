use std::fmt;

use serde::{Deserialize, Serialize};

use crate::common::date::Date;
use crate::engine::pairing::{self, PairingError};
use crate::model::participants::{Participant, ParticipantId, ParticipantStatus};
use crate::model::players::Player;
use crate::model::rounds::{
    BoardNumber, ByeAssignment, ByeKind, Color, GameResult, Round, RoundNumber, RoundStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TournamentId(pub u32);

/// The fields are private so that every change goes through a method that checks the status.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tournament {
    id: TournamentId,
    name: String,
    location: Location,
    start_date: Date,
    end_date: Date,
    status: TournamentStatus,
    config: TournamentConfig, // editable in Draft, frozen from Ready on

    /// Color drawn by lots before round 1 (C.04.3, 5.1)
    initial_color: Color,
    /// Last participant of the upper Baku group. It stays the same person when late entries
    /// shift the pairing numbers (C.04.7, 1.3.2). None = round 1 not paired or no acceleration.
    last_accelerated: Option<ParticipantId>,

    participants: Vec<Participant>, // always sorted by pairing number
    requested_byes: Vec<RequestedBye>,
    rounds: Vec<Round>,
    // Standings, tie-breaks and rating changes are derived from rounds, never stored here
}

/// A bye asked for in advance. It becomes a ByeAssignment when that round is paired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct RequestedBye {
    participant: ParticipantId,
    round: RoundNumber,
    kind: ByeKind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Location {
    // Example: Spain, Region de Murcia, Murcia, Calle Santo Cristo, 1, 30001
    pub country: String,
    pub region: String,
    pub city: String,
    pub locality: String,
    pub postcode: String, // "08001" loses its leading 0 as a number; other countries use letters
    pub street_number: String, // "12B", "s/n"...
    pub street_name: String,
    pub place: String,
}

/// FSM:
/// Draft = Add elements, modifiable -> Ready
/// Ready = Data validated -> InProgress, or back to Draft
/// InProgress = From round 1 to round N -> InProgress || Finished
/// Finished = Completed last round -> outputs all data, Elo, winner... -> Archived
/// Archived = Don't show the game. Only reachable through specific consults
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TournamentStatus {
    Draft,
    Ready,
    InProgress,
    Finished,
    Archived,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TournamentConfig {
    pub number_of_rounds: u8, //no need more
    pub pairing_system: PairingSystem,
    pub scoring: ScoringSystem,
    pub tie_breaks: Vec<TieBreak>, // applied in order

    pub rating: RatingConfig,
    pub bye_policy: ByePolicy,
    pub time_control: TimeControl,
    pub acceleration: Option<AccelerationSystem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingSystem {
    FideDutch,
}

/// Points are counted in half-points to avoid floats:
/// classic 1 - half - 0 => win: 2, draw: 1, loss: 0
pub type HalfPoints = u16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoringSystem {
    pub win: HalfPoints,
    pub draw: HalfPoints,
    pub loss: HalfPoints,
}

impl ScoringSystem {
    pub const CLASSIC: ScoringSystem = ScoringSystem {
        win: 2,
        draw: 1,
        loss: 0,
    };
}

/// Tie-breaks for individual Swiss tournaments (C.07, article 5). The comment is the FIDE acronym.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TieBreak {
    Buchholz,                           // BH
    BuchholzCut1,                       // BH-C1
    BuchholzCut2,                       // BH-C2
    BuchholzMedian1,                    // BH-M1
    BuchholzMedian2,                    // BH-M2
    ForeBuchholz,                       // FB
    AverageOpponentsBuchholz,           // AOB
    SonnebornBerger,                    // SB
    SonnebornBergerCut1,                // SB-C1
    DirectEncounter,                    // DE
    NumberOfWins,                       // WIN, forfeit wins and byes included
    GamesWon,                           // WON, only over the board
    GamesWithBlack,                     // BPG
    GamesWonWithBlack,                  // BWG
    ProgressiveScores,                  // PS
    ProgressiveScoresCut1,              // PS-C1
    RoundsElectedToPlay,                // REP
    StandardPoints,                     // STD
    PairingNumber,                      // TPN
    AverageRatingOpponents,             // ARO
    AverageRatingOpponentsCut1,         // ARO-C1
    TournamentPerformance,              // TPR
    PerfectPerformance,                 // PTP
    AveragePerformanceOpponents,        // APRO
    AveragePerfectPerformanceOpponents, // APPO
    Rating,                             // RTNG
}

impl TieBreak {
    pub const ALL: [TieBreak; 26] = [
        TieBreak::Buchholz,
        TieBreak::BuchholzCut1,
        TieBreak::BuchholzCut2,
        TieBreak::BuchholzMedian1,
        TieBreak::BuchholzMedian2,
        TieBreak::ForeBuchholz,
        TieBreak::AverageOpponentsBuchholz,
        TieBreak::SonnebornBerger,
        TieBreak::SonnebornBergerCut1,
        TieBreak::DirectEncounter,
        TieBreak::NumberOfWins,
        TieBreak::GamesWon,
        TieBreak::GamesWithBlack,
        TieBreak::GamesWonWithBlack,
        TieBreak::ProgressiveScores,
        TieBreak::ProgressiveScoresCut1,
        TieBreak::RoundsElectedToPlay,
        TieBreak::StandardPoints,
        TieBreak::PairingNumber,
        TieBreak::AverageRatingOpponents,
        TieBreak::AverageRatingOpponentsCut1,
        TieBreak::TournamentPerformance,
        TieBreak::PerfectPerformance,
        TieBreak::AveragePerformanceOpponents,
        TieBreak::AveragePerfectPerformanceOpponents,
        TieBreak::Rating,
    ];

    /// Short name used by FIDE
    pub fn acronym(self) -> &'static str {
        match self {
            TieBreak::Buchholz => "BH",
            TieBreak::BuchholzCut1 => "BH-C1",
            TieBreak::BuchholzCut2 => "BH-C2",
            TieBreak::BuchholzMedian1 => "BH-M1",
            TieBreak::BuchholzMedian2 => "BH-M2",
            TieBreak::ForeBuchholz => "FB",
            TieBreak::AverageOpponentsBuchholz => "AOB",
            TieBreak::SonnebornBerger => "SB",
            TieBreak::SonnebornBergerCut1 => "SB-C1",
            TieBreak::DirectEncounter => "DE",
            TieBreak::NumberOfWins => "WIN",
            TieBreak::GamesWon => "WON",
            TieBreak::GamesWithBlack => "BPG",
            TieBreak::GamesWonWithBlack => "BWG",
            TieBreak::ProgressiveScores => "PS",
            TieBreak::ProgressiveScoresCut1 => "PS-C1",
            TieBreak::RoundsElectedToPlay => "REP",
            TieBreak::StandardPoints => "STD",
            TieBreak::PairingNumber => "TPN",
            TieBreak::AverageRatingOpponents => "ARO",
            TieBreak::AverageRatingOpponentsCut1 => "ARO-C1",
            TieBreak::TournamentPerformance => "TPR",
            TieBreak::PerfectPerformance => "PTP",
            TieBreak::AveragePerformanceOpponents => "APRO",
            TieBreak::AveragePerfectPerformanceOpponents => "APPO",
            TieBreak::Rating => "RTNG",
        }
    }

    /// These must not be used when there are unrated players (C.07, article 10)
    pub fn needs_ratings(self) -> bool {
        matches!(
            self,
            TieBreak::AverageRatingOpponents
                | TieBreak::AverageRatingOpponentsCut1
                | TieBreak::TournamentPerformance
                | TieBreak::PerfectPerformance
                | TieBreak::AveragePerformanceOpponents
                | TieBreak::AveragePerfectPerformanceOpponents
                | TieBreak::Rating
        )
    }
}

/// Rating uses 1 / half / 0, whatever the ScoringSystem really is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RatingConfig {
    NotRated,
    FideRated, // category taken from time_control
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByePolicy {
    pub pairing_allocated: HalfPoints,
    pub half_point: HalfPoints,
    pub max_requested_byes: u8, // only half-point byes count, a zero-point bye is just an absence
}

/// Decides which rating (standard/rapid/blitz) is used for participants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameCategory {
    Standard,
    Rapid,
    Blitz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeControl {
    pub category: GameCategory,
    pub base_minutes: u16,
    pub increment_seconds: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccelerationSystem {
    Baku,
}

/// Something that must be fixed before the tournament can leave Draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationProblem {
    EmptyName,
    EndsBeforeItStarts,
    NoRounds,
    NotEnoughParticipants,
    /// With N participants nobody can play more than N - 1 rounds without repeating
    TooManyRounds,
    /// A win must be worth more than a draw and a draw more than a loss
    InconsistentScoring,
    /// Baku needs win = 2 draws and loss = 0 (C.04.7, 1.1)
    ScoringNotValidForBaku,
    RatingTieBreakWithUnratedPlayers,
    MissingFideId(ParticipantId),
    MissingFederation(ParticipantId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TournamentError {
    /// The operation is not allowed in the current tournament status
    WrongStatus(TournamentStatus),
    /// The operation is not allowed in the current round status
    WrongRoundStatus(RoundStatus),
    Invalid(Vec<ValidationProblem>),
    AlreadyRegistered,
    UnknownParticipant,
    UnknownRound,
    UnknownBoard,
    /// The previous round is still open
    RoundNotCompleted,
    NoRoundsLeft,
    MissingResults(Vec<BoardNumber>),
    RoundAlreadyPaired,
    TooManyRequestedByes,
    Pairing(PairingError),
}

impl fmt::Display for TournamentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TournamentError::WrongStatus(status) => {
                write!(f, "not allowed while the tournament is {status:?}")
            }
            TournamentError::WrongRoundStatus(status) => {
                write!(f, "not allowed while the round is {status:?}")
            }
            TournamentError::Invalid(problems) => {
                write!(f, "the tournament has problems to fix {problems:?}")
            }
            TournamentError::AlreadyRegistered => write!(f, "the player is already registered"),
            TournamentError::UnknownParticipant => write!(f, "the participant does not exist"),
            TournamentError::UnknownRound => write!(f, "the round does not exist"),
            TournamentError::UnknownBoard => write!(f, "the board does not exist"),
            TournamentError::RoundNotCompleted => write!(f, "the previous round is still open"),
            TournamentError::NoRoundsLeft => write!(f, "all the rounds have been paired"),
            TournamentError::MissingResults(boards) => {
                write!(f, "there are boards without a result {boards:?}")
            }
            TournamentError::RoundAlreadyPaired => write!(f, "that round is already paired"),
            TournamentError::TooManyRequestedByes => {
                write!(f, "the participant has no requested byes left")
            }
            TournamentError::Pairing(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for TournamentError {}

impl From<PairingError> for TournamentError {
    fn from(error: PairingError) -> Self {
        TournamentError::Pairing(error)
    }
}

/// Setup
impl Tournament {
    pub fn new(
        id: TournamentId,
        name: String,
        location: Location,
        start_date: Date,
        end_date: Date,
        config: TournamentConfig,
    ) -> Self {
        Tournament {
            id,
            name,
            location,
            start_date,
            end_date,
            status: TournamentStatus::Draft,
            config,
            initial_color: Color::White,
            last_accelerated: None,
            participants: Vec::new(),
            requested_byes: Vec::new(),
            rounds: Vec::new(),
        }
    }

    pub fn set_details(
        &mut self,
        name: String,
        location: Location,
        start_date: Date,
        end_date: Date,
    ) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        self.name = name;
        self.location = location;
        self.start_date = start_date;
        self.end_date = end_date;
        Ok(())
    }

    /// If the category changes, the participants keep the rating of the old one until
    /// `update_registration` is called for each of them.
    pub fn set_config(&mut self, config: TournamentConfig) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        self.config = config;
        Ok(())
    }

    /// Registers a player. Once the tournament is in progress this is a late entry: the missed
    /// rounds score zero and the pairing numbers are assigned again (C.04.2, 2.4 and 2.5). The
    /// data must be complete, because it cannot be corrected later.
    pub fn register(&mut self, player: &Player) -> Result<ParticipantId, TournamentError> {
        let is_late_entry = self.status == TournamentStatus::InProgress;
        if !is_late_entry {
            self.require_status(TournamentStatus::Draft)?;
        }
        if self.participants.iter().any(|p| p.player_id == player.id) {
            return Err(TournamentError::AlreadyRegistered);
        }

        let highest_id = self.participants.iter().map(|p| p.id.0).max().unwrap_or(0);
        let id = ParticipantId(highest_id + 1);
        let category = self.config.time_control.category;
        self.participants
            .push(Participant::from_player(id, player, category));
        if is_late_entry {
            let problems = self.validate();
            if !problems.is_empty() {
                self.participants.pop();
                return Err(TournamentError::Invalid(problems));
            }
        }
        self.assign_pairing_numbers();
        Ok(id)
    }

    /// Removes someone who was registered by mistake. Later on, use `withdraw`.
    pub fn unregister(&mut self, participant: ParticipantId) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        self.participant_mut(participant)?;
        self.participants.retain(|p| p.id != participant);
        self.requested_byes
            .retain(|bye| bye.participant != participant);
        self.assign_pairing_numbers();
        Ok(())
    }

    /// Copies again the data of a registered player, after correcting it or changing the category.
    pub fn update_registration(&mut self, player: &Player) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        let category = self.config.time_control.category;
        let participant = self
            .participants
            .iter_mut()
            .find(|participant| participant.player_id == player.id)
            .ok_or(TournamentError::UnknownParticipant)?;
        *participant = Participant::from_player(participant.id, player, category);
        self.assign_pairing_numbers();
        Ok(())
    }

    pub fn validate(&self) -> Vec<ValidationProblem> {
        let mut problems = Vec::new();
        let config = &self.config;
        let scoring = config.scoring;

        if self.name.trim().is_empty() {
            problems.push(ValidationProblem::EmptyName);
        }
        if self.end_date < self.start_date {
            problems.push(ValidationProblem::EndsBeforeItStarts);
        }
        if config.number_of_rounds == 0 {
            problems.push(ValidationProblem::NoRounds);
        }
        if self.participants.len() < 2 {
            problems.push(ValidationProblem::NotEnoughParticipants);
        } else if usize::from(config.number_of_rounds) >= self.participants.len() {
            problems.push(ValidationProblem::TooManyRounds);
        }
        if scoring.win <= scoring.draw || scoring.draw <= scoring.loss {
            problems.push(ValidationProblem::InconsistentScoring);
        }
        let valid_for_baku = scoring.win == 2 * scoring.draw && scoring.loss == 0;
        if config.acceleration == Some(AccelerationSystem::Baku) && !valid_for_baku {
            problems.push(ValidationProblem::ScoringNotValidForBaku);
        }

        let has_unrated = self
            .participants
            .iter()
            .any(|p| p.rating_at_start.is_none());
        if has_unrated && config.tie_breaks.iter().any(|t| t.needs_ratings()) {
            problems.push(ValidationProblem::RatingTieBreakWithUnratedPlayers);
        }

        if config.rating == RatingConfig::FideRated {
            for participant in &self.participants {
                if participant.fide_id.is_none() {
                    problems.push(ValidationProblem::MissingFideId(participant.id));
                }
                if participant.federation.is_none() {
                    problems.push(ValidationProblem::MissingFederation(participant.id));
                }
            }
        }
        problems
    }

    /// Draft -> Ready, if the data has no problems.
    pub fn mark_ready(&mut self) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        let problems = self.validate();
        if !problems.is_empty() {
            return Err(TournamentError::Invalid(problems));
        }
        self.status = TournamentStatus::Ready;
        Ok(())
    }

    /// Ready -> Draft
    pub fn back_to_draft(&mut self) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Ready)?;
        self.status = TournamentStatus::Draft;
        Ok(())
    }

    /// Ready -> InProgress. The color comes from the drawing of lots.
    pub fn start(&mut self, initial_color: Color) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Ready)?;
        self.initial_color = initial_color;
        self.status = TournamentStatus::InProgress;
        Ok(())
    }

    /// Finished -> Archived
    pub fn archive(&mut self) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Finished)?;
        self.status = TournamentStatus::Archived;
        Ok(())
    }

    /// Initial ranking by rating, title and name (C.04.2, 2.2)
    fn assign_pairing_numbers(&mut self) {
        self.participants.sort_by(|a, b| {
            let by_rating = b.rating_at_start.cmp(&a.rating_at_start);
            let by_title = title_rank(a).cmp(&title_rank(b));
            let by_name = (&a.last_name, &a.first_name).cmp(&(&b.last_name, &b.first_name));
            by_rating.then(by_title).then(by_name).then(a.id.cmp(&b.id))
        });
        for (index, participant) in self.participants.iter_mut().enumerate() {
            participant.pairing_number = index as u16 + 1;
        }
    }
}

/// Untitled players go after every titled one
fn title_rank(participant: &Participant) -> u8 {
    match participant.title {
        Some(title) => title as u8,
        None => u8::MAX,
    }
}

/// Participants during the tournament
impl Tournament {
    /// The participant is not paired again. The rounds left score zero.
    pub fn withdraw(&mut self, participant: ParticipantId) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        self.participant_mut(participant)?.status = ParticipantStatus::Withdrawn;
        Ok(())
    }

    pub fn disqualify(&mut self, participant: ParticipantId) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        self.participant_mut(participant)?.status = ParticipantStatus::Disqualified;
        Ok(())
    }

    /// Undoes a withdrawal, for instance one that was recorded by mistake.
    pub fn reinstate(&mut self, participant: ParticipantId) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        self.participant_mut(participant)?.status = ParticipantStatus::Active;
        Ok(())
    }

    /// The participant will not play that round and scores half a point.
    pub fn request_half_point_bye(
        &mut self,
        participant: ParticipantId,
        round: RoundNumber,
    ) -> Result<(), TournamentError> {
        let used = self
            .requested_byes
            .iter()
            .filter(|bye| bye.participant == participant && bye.round != round)
            .filter(|bye| bye.kind == ByeKind::HalfPoint)
            .count();
        if used >= usize::from(self.config.bye_policy.max_requested_byes) {
            return Err(TournamentError::TooManyRequestedByes);
        }
        self.request_bye(participant, round, ByeKind::HalfPoint)
    }

    /// The participant announced that they will not play that round.
    pub fn request_zero_point_bye(
        &mut self,
        participant: ParticipantId,
        round: RoundNumber,
    ) -> Result<(), TournamentError> {
        self.request_bye(participant, round, ByeKind::ZeroPoint)
    }

    /// The participant will play that round after all.
    pub fn cancel_requested_bye(
        &mut self,
        participant: ParticipantId,
        round: RoundNumber,
    ) -> Result<(), TournamentError> {
        if usize::from(round) <= self.rounds.len() {
            return Err(TournamentError::RoundAlreadyPaired);
        }
        self.requested_byes
            .retain(|bye| bye.participant != participant || bye.round != round);
        Ok(())
    }

    fn request_bye(
        &mut self,
        participant: ParticipantId,
        round: RoundNumber,
        kind: ByeKind,
    ) -> Result<(), TournamentError> {
        if matches!(
            self.status,
            TournamentStatus::Finished | TournamentStatus::Archived
        ) {
            return Err(TournamentError::WrongStatus(self.status));
        }
        self.participant_mut(participant)?;
        if round == 0 || round > self.config.number_of_rounds {
            return Err(TournamentError::UnknownRound);
        }
        if usize::from(round) <= self.rounds.len() {
            return Err(TournamentError::RoundAlreadyPaired);
        }
        self.requested_byes
            .retain(|bye| bye.participant != participant || bye.round != round);
        self.requested_byes.push(RequestedBye {
            participant,
            round,
            kind,
        });
        Ok(())
    }
}

/// Rounds
impl Tournament {
    /// Creates the next round as a draft that the arbiter can review.
    pub fn pair_next_round(&mut self) -> Result<&Round, TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        if self
            .rounds
            .last()
            .is_some_and(|round| round.status != RoundStatus::Completed)
        {
            return Err(TournamentError::RoundNotCompleted);
        }
        let number = self.next_round().ok_or(TournamentError::NoRoundsLeft)?;

        // Everybody who is not playing needs a bye, so that the round accounts for all of them
        let mut byes = Vec::new();
        let mut available = Vec::new();
        for participant in &self.participants {
            let kind = if participant.status != ParticipantStatus::Active {
                Some(ByeKind::ZeroPoint)
            } else {
                self.requested_bye(participant.id, number)
            };
            match kind {
                Some(kind) => byes.push(ByeAssignment {
                    participant: participant.id,
                    kind,
                }),
                None => available.push(participant.id),
            }
        }

        if number == 1 && self.config.acceleration == Some(AccelerationSystem::Baku) {
            self.last_accelerated = pairing::last_accelerated_participant(self);
        }
        let paired = pairing::pair_round(self, &available)?;
        if let Some(participant) = paired.bye {
            byes.push(ByeAssignment {
                participant,
                kind: ByeKind::PairingAllocated,
            });
        }

        self.rounds.push(Round {
            number,
            status: RoundStatus::Paired,
            pairings: paired.pairings,
            byes,
        });
        Ok(&self.rounds[self.rounds.len() - 1])
    }

    /// Throws away a pairing that has not been published yet.
    pub fn discard_draft_round(&mut self) -> Result<(), TournamentError> {
        self.require_last_round(&[RoundStatus::Paired])?;
        self.rounds.pop();
        Ok(())
    }

    /// Paired -> Published. From here on the pairings cannot change.
    pub fn publish_round(&mut self) -> Result<(), TournamentError> {
        self.require_last_round(&[RoundStatus::Paired])?.status = RoundStatus::Published;
        Ok(())
    }

    /// Records or corrects a result. A correction in an older round only affects the standings
    /// and the pairings still to be made (C.04.2, 4.3).
    pub fn set_result(
        &mut self,
        round: RoundNumber,
        board: BoardNumber,
        result: GameResult,
    ) -> Result<(), TournamentError> {
        if !matches!(
            self.status,
            TournamentStatus::InProgress | TournamentStatus::Finished
        ) {
            return Err(TournamentError::WrongStatus(self.status));
        }
        let round = self
            .rounds
            .iter_mut()
            .find(|r| r.number == round)
            .ok_or(TournamentError::UnknownRound)?;
        if round.status == RoundStatus::Paired {
            return Err(TournamentError::WrongRoundStatus(round.status));
        }
        let pairing = round
            .pairings
            .iter_mut()
            .find(|p| p.board == board)
            .ok_or(TournamentError::UnknownBoard)?;
        pairing.result = Some(result);
        if round.status == RoundStatus::Published {
            round.status = RoundStatus::InProgress;
        }
        Ok(())
    }

    /// InProgress -> Completed. After the last round the tournament is Finished.
    pub fn complete_round(&mut self) -> Result<(), TournamentError> {
        let round = self.require_last_round(&[RoundStatus::Published, RoundStatus::InProgress])?;
        let missing: Vec<BoardNumber> = round
            .pairings
            .iter()
            .filter(|p| p.result.is_none())
            .map(|p| p.board)
            .collect();
        if !missing.is_empty() {
            return Err(TournamentError::MissingResults(missing));
        }
        round.status = RoundStatus::Completed;
        if self.rounds.len() == usize::from(self.config.number_of_rounds) {
            self.status = TournamentStatus::Finished;
        }
        Ok(())
    }
}

/// Queries
impl Tournament {
    pub fn id(&self) -> TournamentId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn location(&self) -> &Location {
        &self.location
    }

    pub fn start_date(&self) -> Date {
        self.start_date
    }

    pub fn end_date(&self) -> Date {
        self.end_date
    }

    pub fn status(&self) -> TournamentStatus {
        self.status
    }

    pub fn config(&self) -> &TournamentConfig {
        &self.config
    }

    pub fn initial_color(&self) -> Color {
        self.initial_color
    }

    pub fn participants(&self) -> &[Participant] {
        &self.participants
    }

    pub fn participant(&self, id: ParticipantId) -> Option<&Participant> {
        self.participants.iter().find(|p| p.id == id)
    }

    pub fn rounds(&self) -> &[Round] {
        &self.rounds
    }

    /// The next round to be paired, None if there are no more.
    pub fn next_round(&self) -> Option<RoundNumber> {
        let next = self.rounds.len() as RoundNumber + 1;
        (next <= self.config.number_of_rounds).then_some(next)
    }

    /// The bye that the participant asked for in that round.
    pub fn requested_bye(&self, participant: ParticipantId, round: RoundNumber) -> Option<ByeKind> {
        self.requested_byes
            .iter()
            .find(|bye| bye.participant == participant && bye.round == round)
            .map(|bye| bye.kind)
    }

    pub(crate) fn last_accelerated(&self) -> Option<&Participant> {
        self.participant(self.last_accelerated?)
    }
}

/// Checks shared by the operations above
impl Tournament {
    fn require_status(&self, expected: TournamentStatus) -> Result<(), TournamentError> {
        if self.status != expected {
            return Err(TournamentError::WrongStatus(self.status));
        }
        Ok(())
    }

    fn require_last_round(
        &mut self,
        allowed: &[RoundStatus],
    ) -> Result<&mut Round, TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        let round = self
            .rounds
            .last_mut()
            .ok_or(TournamentError::UnknownRound)?;
        if !allowed.contains(&round.status) {
            return Err(TournamentError::WrongRoundStatus(round.status));
        }
        Ok(round)
    }

    fn participant_mut(&mut self, id: ParticipantId) -> Result<&mut Participant, TournamentError> {
        self.participants
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(TournamentError::UnknownParticipant)
    }
}
