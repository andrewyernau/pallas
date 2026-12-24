//! What FIDE needs in the report of a rated tournament (the column R of the document).

use crate::model::participants::Participant;
use crate::model::tournaments::{Tournament, TournamentStatus};

/// The counts are the players without that data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingData {
    City,
    Federation,
    ChiefArbiter,
    RoundDates,
    FideIds(usize),
    /// FIDE accepts the report without these two, with a warning
    Sexes(usize),
    BirthDates(usize),
    /// There are still rounds to play
    Results,
}

/// What has to be completed before sending the file to FIDE.
pub fn missing_data(tournament: &Tournament) -> Vec<MissingData> {
    let report = tournament.report();
    let without = |has_data: fn(&Participant) -> bool| {
        let participants = tournament.participants().iter();
        participants.filter(|p| !has_data(p)).count()
    };
    let without_fide_id = without(|p| p.fide_id.is_some());
    let without_sex = without(|p| p.sex.is_some());
    let without_birth = without(|p| p.birth.is_some());
    let is_over = matches!(
        tournament.status(),
        TournamentStatus::Finished | TournamentStatus::Archived
    );
    let has_dates = report.round_dates.len() == usize::from(tournament.config().number_of_rounds);

    let checks = [
        (tournament.location().city.is_empty(), MissingData::City),
        (report.federation.is_empty(), MissingData::Federation),
        (report.chief_arbiter.is_empty(), MissingData::ChiefArbiter),
        (!has_dates, MissingData::RoundDates),
        (without_fide_id > 0, MissingData::FideIds(without_fide_id)),
        (without_sex > 0, MissingData::Sexes(without_sex)),
        (without_birth > 0, MissingData::BirthDates(without_birth)),
        (!is_over, MissingData::Results),
    ];
    let missing = checks.into_iter().filter(|(is_missing, _)| *is_missing);
    missing.map(|(_, data)| data).collect()
}
