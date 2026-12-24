use std::fmt;

use serde::{Deserialize, Serialize};

use crate::common::date::Date;
use crate::engine::pairing::{self, PairedRound, PairingError, round_robin};
use crate::model::participants::{Participant, ParticipantId, ParticipantStatus};
use crate::model::players::Player;
use crate::model::rounds::{
    BoardNumber, ByeAssignment, ByeKind, Color, GameResult, Pairing, Round, RoundNumber,
    RoundStatus,
};
use crate::model::tie_breaks::TieBreak;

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
    #[serde(default)]
    report: ReportData,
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

/// What the federation needs to send the tournament to FIDE, besides the results.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportData {
    pub federation: String, // FIDE 3-letter code of the one that registers the tournament
    pub chief_arbiter: String,
    pub deputy_arbiters: Vec<String>,
    /// One for each round, or empty when they are not known
    pub round_dates: Vec<Date>,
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
    /// In a round robin it is always calculated from the participants
    pub number_of_rounds: u8,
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
    /// Everybody plays against everybody, with the Berger tables
    RoundRobin,
    /// Twice against everybody, with the colors changed the second time
    DoubleRoundRobin,
}

impl PairingSystem {
    pub fn is_round_robin(self) -> bool {
        self != PairingSystem::FideDutch
    }

    /// How many times two participants of a round robin play against each other
    pub(crate) fn cycles(self) -> usize {
        match self {
            PairingSystem::DoubleRoundRobin => 2,
            _ => 1,
        }
    }
}

/// With more, a double round robin would have more rounds than a `RoundNumber` can count
pub const LARGEST_ROUND_ROBIN: usize = 128;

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
    TooManyForRoundRobin,
    /// A win must be worth more than a draw and a draw more than a loss
    InconsistentScoring,
    /// Baku needs win = 2 draws and loss = 0 (C.04.7, 1.1)
    ScoringNotValidForBaku,
    RatingTieBreakWithUnratedPlayers,
    /// Buchholz and the ones that come from it (C.07, 8)
    TieBreakNotValidInRoundRobin,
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
    /// The participant does not play that round
    NotPaired,
    /// The previous round is still open
    RoundNotCompleted,
    NoRoundsLeft,
    MissingResults(Vec<BoardNumber>),
    RoundAlreadyPaired,
    TooManyRequestedByes,
    /// The tables decide who plays in every round, so nothing can change
    NotInRoundRobin,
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
            TournamentError::NotPaired => write!(f, "the participant does not play that round"),
            TournamentError::RoundNotCompleted => write!(f, "the previous round is still open"),
            TournamentError::NoRoundsLeft => write!(f, "all the rounds have been paired"),
            TournamentError::MissingResults(boards) => {
                write!(f, "there are boards without a result {boards:?}")
            }
            TournamentError::RoundAlreadyPaired => write!(f, "that round is already paired"),
            TournamentError::TooManyRequestedByes => {
                write!(f, "the participant has no requested byes left")
            }
            TournamentError::NotInRoundRobin => write!(f, "not possible in a round robin"),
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
        let mut tournament = Tournament {
            id,
            name,
            location,
            start_date,
            end_date,
            report: ReportData::default(),
            status: TournamentStatus::Draft,
            config,
            initial_color: Color::White,
            last_accelerated: None,
            participants: Vec::new(),
            requested_byes: Vec::new(),
            rounds: Vec::new(),
        };
        tournament.update_number_of_rounds();
        tournament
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

    /// It is usually completed when the tournament is over, so only the archive closes it.
    pub fn set_report(&mut self, city: String, report: ReportData) -> Result<(), TournamentError> {
        if self.status == TournamentStatus::Archived {
            return Err(TournamentError::WrongStatus(self.status));
        }
        self.location.city = city;
        self.report = report;
        Ok(())
    }

    /// If the category changes, the participants keep the rating of the old one until
    /// `update_registration` is called for each of them.
    pub fn set_config(&mut self, config: TournamentConfig) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Draft)?;
        self.config = config;
        if self.config.pairing_system.is_round_robin() {
            self.requested_byes.clear();
        }
        self.update_number_of_rounds();
        Ok(())
    }

    /// Registers a player. Once the tournament is in progress this is a late entry: the missed
    /// rounds score zero and the pairing numbers are assigned again (C.04.2, 2.4 and 2.5). The
    /// data must be complete, because it cannot be corrected later.
    pub fn register(&mut self, player: &Player) -> Result<ParticipantId, TournamentError> {
        let is_late_entry = self.status == TournamentStatus::InProgress;
        if is_late_entry {
            self.require_swiss()?;
        } else {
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

    /// Corrects the data of a participant that does not change the pairings, which is possible
    /// until the tournament is archived. The rating and the title stay as they were.
    pub fn update_personal_data(&mut self, player: &Player) -> Result<(), TournamentError> {
        if self.status == TournamentStatus::Archived {
            return Err(TournamentError::WrongStatus(self.status));
        }
        let category = self.config.time_control.category;
        let participant = self
            .participants
            .iter_mut()
            .find(|participant| participant.player_id == player.id)
            .ok_or(TournamentError::UnknownParticipant)?;
        let corrected = Participant::from_player(participant.id, player, category);
        participant.last_name = corrected.last_name;
        participant.first_name = corrected.first_name;
        participant.fide_id = corrected.fide_id;
        participant.federation = corrected.federation;
        participant.sex = corrected.sex;
        participant.birth = corrected.birth;
        // K goes with a rating, so the one of another month is not valid
        if participant.rating_at_start == corrected.rating_at_start {
            participant.k_factor = corrected.k_factor;
        }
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
        let is_round_robin = config.pairing_system.is_round_robin();
        if config.number_of_rounds == 0 && !is_round_robin {
            problems.push(ValidationProblem::NoRounds);
        }
        if self.participants.len() < 2 {
            problems.push(ValidationProblem::NotEnoughParticipants);
        } else if is_round_robin {
            if self.participants.len() > LARGEST_ROUND_ROBIN {
                problems.push(ValidationProblem::TooManyForRoundRobin);
            }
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

        let mut tie_breaks = config.tie_breaks.iter();
        if is_round_robin && !tie_breaks.all(|t| t.is_valid_in_round_robin()) {
            problems.push(ValidationProblem::TieBreakNotValidInRoundRobin);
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
        self.update_number_of_rounds();
    }

    /// In a round robin the pairing numbers are the places in the tables, and they are usually
    /// drawn by lots just before starting (C.05, 6.2). The order has every participant once.
    pub fn set_pairing_order(&mut self, order: &[ParticipantId]) -> Result<(), TournamentError> {
        self.require_status(TournamentStatus::Ready)?;
        for participant in &self.participants {
            if !order.contains(&participant.id) {
                return Err(TournamentError::UnknownParticipant);
            }
        }
        self.participants
            .sort_by_key(|participant| order.iter().position(|&id| id == participant.id));
        for (index, participant) in self.participants.iter_mut().enumerate() {
            participant.pairing_number = index as u16 + 1;
        }
        Ok(())
    }

    fn update_number_of_rounds(&mut self) {
        let system = self.config.pairing_system;
        if system.is_round_robin() {
            let rounds = round_robin::number_of_rounds(self.participants.len(), system);
            self.config.number_of_rounds =
                RoundNumber::try_from(rounds).unwrap_or(RoundNumber::MAX);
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
        self.require_swiss()?;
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
        self.add_round(pairing::pair_round, false)
    }

    /// Creates the next round without looking at the rules, for the arbiter to arrange it. It is
    /// for when they leave no legal pairing.
    pub fn pair_next_round_by_hand(&mut self) -> Result<&Round, TournamentError> {
        self.require_swiss()?;
        self.add_round(pairing::pair_neighbors, true)
    }

    fn add_round(
        &mut self,
        pair: fn(&Tournament, &[ParticipantId]) -> Result<PairedRound, PairingError>,
        changed_by_hand: bool,
    ) -> Result<&Round, TournamentError> {
        self.require_status(TournamentStatus::InProgress)?;
        if self
            .rounds
            .last()
            .is_some_and(|round| round.status != RoundStatus::Completed)
        {
            return Err(TournamentError::RoundNotCompleted);
        }
        let number = self.next_round().ok_or(TournamentError::NoRoundsLeft)?;
        if self.config.pairing_system.is_round_robin() {
            return self.add_round_robin_round(number);
        }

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
        let paired = pair(self, &available)?;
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
            changed_by_hand,
        });
        Ok(&self.rounds[self.rounds.len() - 1])
    }

    /// Whoever has left still has their boards, and the opponents win without playing (C.05, 6.6).
    fn add_round_robin_round(&mut self, number: RoundNumber) -> Result<&Round, TournamentError> {
        let everybody: Vec<ParticipantId> = self.participants.iter().map(|p| p.id).collect();
        let mut pairings = pairing::pair_round(self, &everybody)?.pairings;
        let is_active = |id| {
            let participant = self.participant(id);
            participant.is_some_and(|p| p.status == ParticipantStatus::Active)
        };
        for pairing in &mut pairings {
            pairing.result = match (is_active(pairing.white), is_active(pairing.black)) {
                (true, true) => None,
                (true, false) => Some(GameResult::WhiteForfeitWin),
                (false, true) => Some(GameResult::BlackForfeitWin),
                (false, false) => Some(GameResult::DoubleForfeit),
            };
        }
        let has_board = |id| pairings.iter().any(|p| p.white == id || p.black == id);
        let rests = everybody.into_iter().filter(|&id| !has_board(id));
        let byes = rests.map(|participant| ByeAssignment {
            participant,
            kind: ByeKind::ZeroPoint,
        });

        let round = Round {
            number,
            status: RoundStatus::Paired,
            byes: byes.collect(),
            pairings,
            changed_by_hand: false,
        };
        self.rounds.push(round);
        Ok(&self.rounds[self.rounds.len() - 1])
    }

    /// Each one takes the place of the other in the draft, with its color or its bye. Those who
    /// asked for a bye do not have a place to change.
    pub fn swap_players(
        &mut self,
        first: ParticipantId,
        second: ParticipantId,
    ) -> Result<(), TournamentError> {
        self.require_swiss()?;
        let round = self.require_last_round(&[RoundStatus::Paired])?;
        let mut places: Vec<&mut ParticipantId> = Vec::new();
        for pairing in &mut round.pairings {
            places.extend([&mut pairing.white, &mut pairing.black]);
        }
        for bye in &mut round.byes {
            if bye.kind == ByeKind::PairingAllocated {
                places.push(&mut bye.participant);
            }
        }
        places.retain(|place| **place == first || **place == second);
        let [one, other] = &mut places[..] else {
            return Err(TournamentError::NotPaired);
        };
        std::mem::swap(*one, *other);
        round.changed_by_hand = true;
        Ok(())
    }

    pub fn swap_colors(&mut self, board: BoardNumber) -> Result<(), TournamentError> {
        self.require_swiss()?;
        let round = self.require_last_round(&[RoundStatus::Paired])?;
        let pairing = round.pairings.iter_mut().find(|p| p.board == board);
        let pairing = pairing.ok_or(TournamentError::UnknownBoard)?;
        std::mem::swap(&mut pairing.white, &mut pairing.black);
        round.changed_by_hand = true;
        Ok(())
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

/// A tournament played with another program. The importer has checked that the data agrees.
impl Tournament {
    /// They keep the pairing numbers that they had.
    pub(crate) fn import_participants(&mut self, participants: Vec<Participant>) {
        self.participants = participants;
        self.participants.sort_by_key(|p| p.pairing_number);
        self.update_number_of_rounds();
    }

    /// Those who left a round robin before playing half of their games. The file does not say it.
    pub(crate) fn import_withdrawals(&mut self, withdrawn: &[ParticipantId]) {
        for participant in &mut self.participants {
            if withdrawn.contains(&participant.id) {
                participant.status = ParticipantStatus::Withdrawn;
            }
        }
    }

    /// Without a last accelerated participant, it is the one that the rules say.
    pub(crate) fn import_start(
        &mut self,
        initial_color: Color,
        last_accelerated: Option<ParticipantId>,
    ) {
        self.status = TournamentStatus::InProgress;
        self.initial_color = initial_color;
        if self.config.acceleration == Some(AccelerationSystem::Baku) {
            self.last_accelerated =
                last_accelerated.or_else(|| pairing::last_accelerated_participant(self));
        }
    }

    /// The round is completed when it has all the results.
    pub(crate) fn import_round(&mut self, pairings: Vec<Pairing>, byes: Vec<ByeAssignment>) {
        let results = pairings.iter().filter(|p| p.result.is_some()).count();
        let status = if results == pairings.len() {
            RoundStatus::Completed
        } else if results > 0 {
            RoundStatus::InProgress
        } else {
            RoundStatus::Published
        };
        self.rounds.push(Round {
            number: self.rounds.len() as RoundNumber + 1,
            status,
            pairings,
            byes,
            changed_by_hand: false, // the file does not say it
        });
        let is_last = self.rounds.len() == usize::from(self.config.number_of_rounds);
        if is_last && status == RoundStatus::Completed {
            self.status = TournamentStatus::Finished;
        }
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

    pub fn report(&self) -> &ReportData {
        &self.report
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

    /// The games of whoever leaves a round robin before playing half of them stay in the table,
    /// but they do not count for anybody in the standings (C.05, 6.6).
    pub fn counts_in_standings(&self, id: ParticipantId) -> bool {
        let is_active = |p: &Participant| p.status == ParticipantStatus::Active;
        !self.config.pairing_system.is_round_robin()
            || self.participant(id).is_none_or(is_active)
            || self.has_played_half(id)
    }

    /// If the participant has completed half of the games of the round robin. The games that the
    /// opponent did not play count, but not their own absences.
    pub(crate) fn has_played_half(&self, id: ParticipantId) -> bool {
        let pairings = self.rounds.iter().flat_map(|round| &round.pairings);
        let completed = pairings.filter(|pairing| match pairing.result {
            Some(GameResult::Played(_)) => pairing.white == id || pairing.black == id,
            Some(GameResult::WhiteForfeitWin) => pairing.white == id,
            Some(GameResult::BlackForfeitWin) => pairing.black == id,
            Some(GameResult::DoubleForfeit) | None => false,
        });
        let games = (self.participants.len() - 1) * self.config.pairing_system.cycles();
        completed.count() * 2 >= games
    }

    pub fn rounds(&self) -> &[Round] {
        &self.rounds
    }

    /// The next round to be paired, None if there are no more.
    pub fn next_round(&self) -> Option<RoundNumber> {
        let next = self.rounds.len() as RoundNumber + 1;
        (next <= self.config.number_of_rounds).then_some(next)
    }

    /// How the tournament was when that round was about to be paired.
    pub(crate) fn before_round(&self, round: RoundNumber) -> Tournament {
        let mut tournament = self.clone();
        tournament.rounds.retain(|other| other.number < round);
        tournament.status = TournamentStatus::InProgress;
        tournament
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

    fn require_swiss(&self) -> Result<(), TournamentError> {
        if self.config.pairing_system.is_round_robin() {
            return Err(TournamentError::NotInRoundRobin);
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
