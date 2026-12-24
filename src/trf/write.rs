use std::fmt::Write;

use super::{DOUBLE_ROUND_ROBIN, DUTCH, DUTCH_WITH_BAKU, ROUND_ROBIN};
use crate::common::date::Date;
use crate::engine::pairing::virtual_points;
use crate::engine::standings::{Standing, standings};
use crate::model::participants::{Participant, ParticipantId, ParticipantStatus};
use crate::model::players::{Sex, Title};
use crate::model::rounds::{
    ByeKind, Color, GameOutcome, GameResult, Round, RoundNumber, RoundStatus,
};
use crate::model::tournaments::{
    HalfPoints, PairingSystem, ScoringSystem, TimeControl, Tournament, TournamentStatus,
};

/// The whole tournament with what is known now. Rounds without all their results are written
/// with the boards that are still being played.
pub fn write(tournament: &Tournament) -> String {
    let config = tournament.config();
    let report = tournament.report();
    let mut lines = vec![
        format!("012 {}", one_line(tournament.name())),
        format!("022 {}", one_line(&tournament.location().city)),
        format!("032 {}", one_line(&report.federation)),
        format!("042 {}", date(tournament.start_date())),
        format!("052 {}", date(tournament.end_date())),
        format!("062 {}", tournament.participants().len()),
        format!("072 {}", rated_players(tournament)),
        format!("092 {}", description(config.pairing_system)),
        format!("102 {}", one_line(&report.chief_arbiter)),
    ];
    let deputies = report.deputy_arbiters.iter();
    lines.extend(deputies.map(|name| format!("112 {}", one_line(name))));
    lines.extend(round_dates(&report.round_dates));
    lines.push(format!("142 {}", config.number_of_rounds));
    // Before that, the lots have not been drawn. In a round robin the tables decide the colors
    let is_round_robin = config.pairing_system.is_round_robin();
    let is_drawn = !matches!(
        tournament.status(),
        TournamentStatus::Draft | TournamentStatus::Ready
    );
    if is_drawn && !is_round_robin {
        let color = match tournament.initial_color() {
            Color::White => "W",
            Color::Black => "B",
        };
        lines.push(format!("152 {color}"));
    }
    lines.extend(scoring(tournament));
    lines.push(format!("182 Pallas {}", env!("CARGO_PKG_VERSION")));
    let system = match (config.pairing_system, config.acceleration) {
        (PairingSystem::FideDutch, None) => DUTCH,
        (PairingSystem::FideDutch, Some(_)) => DUTCH_WITH_BAKU,
        (PairingSystem::RoundRobin, _) => ROUND_ROBIN,
        (PairingSystem::DoubleRoundRobin, _) => DOUBLE_ROUND_ROBIN,
    };
    lines.push(format!("192 {system}"));
    if !config.tie_breaks.is_empty() {
        let codes: Vec<String> = config.tie_breaks.iter().map(|t| t.code()).collect();
        lines.push(format!("202 {}", codes.join(",")));
    }
    lines.push(format!("222 {}", time_control(config.time_control)));
    lines.extend(players(tournament));
    lines.extend(virtual_points_lines(tournament));
    if !is_round_robin {
        lines.extend(byes_of_next_rounds(tournament));
    }

    let mut text = String::new();
    for line in lines {
        text.push_str(line.trim_end());
        text.push_str("\r\n");
    }
    text
}

fn description(system: PairingSystem) -> &'static str {
    match system {
        PairingSystem::FideDutch => "Individual Swiss system",
        PairingSystem::RoundRobin => "Individual round robin",
        PairingSystem::DoubleRoundRobin => "Individual double round robin",
    }
}

fn rated_players(tournament: &Tournament) -> usize {
    let participants = tournament.participants().iter();
    participants.filter(|p| p.rating_at_start.is_some()).count()
}

/// Only when it is not the usual one, with the bye worth the same as a win.
fn scoring(tournament: &Tournament) -> Option<String> {
    let scoring = tournament.config().scoring;
    let bye = tournament.config().bye_policy.pairing_allocated;
    if scoring == ScoringSystem::CLASSIC && bye == scoring.win {
        return None;
    }
    let mut line = "162  ".to_string();
    let values = [
        ('W', scoring.win),
        ('D', scoring.draw),
        ('L', scoring.loss),
        ('P', bye),
    ];
    for (symbol, value) in values {
        write!(line, "{symbol}{:4.1}    ", points(value)).expect("a string can always grow");
    }
    Some(line)
}

/// Each date is over the column of its round.
fn round_dates(dates: &[Date]) -> Option<String> {
    if dates.is_empty() {
        return None;
    }
    let mut line = format!("{:<89}", "132");
    for &round_date in dates {
        write!(line, "  {}", &date(round_date)[2..]).expect("a string can always grow");
    }
    Some(line)
}

fn time_control(time_control: TimeControl) -> String {
    format!(
        "{}+{}",
        u32::from(time_control.base_minutes) * 60,
        time_control.increment_seconds
    )
}

fn players(tournament: &Tournament) -> Vec<String> {
    let ranking = standings(tournament, &tournament.config().tie_breaks);
    let standing_of = |id: ParticipantId| {
        let standing = ranking.iter().find(|standing| standing.participant == id);
        standing.expect("every participant is in the standings")
    };
    tournament
        .participants()
        .iter()
        .map(|participant| player(tournament, participant, standing_of(participant.id)))
        .collect()
}

fn player(tournament: &Tournament, participant: &Participant, standing: &Standing) -> String {
    let name = if participant.first_name.is_empty() {
        participant.last_name.clone()
    } else {
        format!("{}, {}", participant.last_name, participant.first_name)
    };
    let number_text = |number: Option<u32>| number.map_or(String::new(), |n| n.to_string());
    let mut line = format!(
        "001 {:4} {:1}{:>3} {:<33.33} {:>4} {:<3.3} {:>11} {:10} {:4.1} {:4}",
        participant.pairing_number,
        match participant.sex {
            Some(Sex::Male) => "m",
            Some(Sex::Female) => "w",
            None => "",
        },
        participant.title.map_or("", Title::abbreviation),
        one_line(&name),
        number_text(participant.rating_at_start.map(|rating| rating.0.into())),
        participant.federation.as_deref().unwrap_or(""),
        number_text(participant.fide_id),
        participant
            .birth
            .map_or(String::new(), |birth| birth.to_string()),
        points(standing.points),
        standing.rank,
    );
    for round in published_rounds(tournament) {
        line.push_str("  ");
        line.push_str(&cell(tournament, round, participant.id));
    }
    line
}

/// One round of a player, for instance `  12 w 1`. A board still being played has no result.
fn cell(tournament: &Tournament, round: &Round, player: ParticipantId) -> String {
    let number = |id| tournament.participant(id).map_or(0, |p| p.pairing_number);
    for pairing in &round.pairings {
        if pairing.white == player {
            let result = result_letter(pairing.result, Color::White);
            return format!("{:4} w {result}", number(pairing.black));
        }
        if pairing.black == player {
            let result = result_letter(pairing.result, Color::Black);
            return format!("{:4} b {result}", number(pairing.white));
        }
    }
    let bye = round.byes.iter().find(|bye| bye.participant == player);
    let letter = match bye.map(|bye| bye.kind) {
        Some(ByeKind::PairingAllocated) => 'U',
        Some(ByeKind::HalfPoint) => 'H',
        Some(ByeKind::ZeroPoint) | None => 'Z', // nobody has a bye before a late entry
    };
    format!("0000 - {letter}")
}

fn result_letter(result: Option<GameResult>, color: Color) -> char {
    match (result, color) {
        (None, _) => ' ',
        (Some(GameResult::Played(GameOutcome::Draw)), _) => '=',
        (Some(GameResult::Played(GameOutcome::WhiteWin)), Color::White) => '1',
        (Some(GameResult::Played(GameOutcome::BlackWin)), Color::Black) => '1',
        (Some(GameResult::Played(_)), _) => '0',
        (Some(GameResult::WhiteForfeitWin), Color::White) => '+',
        (Some(GameResult::BlackForfeitWin), Color::Black) => '+',
        (Some(_), _) => '-',
    }
}

/// The rounds that everybody can see. A draft can still change, so it is left out.
fn published_rounds(tournament: &Tournament) -> impl Iterator<Item = &Round> {
    let rounds = tournament.rounds().iter();
    rounds.filter(|round| round.status != RoundStatus::Paired)
}

/// The Baku points are written one by one, because the first group is not always half of the
/// final list. It keeps its last player when somebody enters late.
fn virtual_points_lines(tournament: &Tournament) -> Vec<String> {
    let Some(last) = tournament.last_accelerated() else {
        return Vec::new();
    };
    let points_in = |round: RoundNumber| virtual_points(tournament, 1, usize::from(round));
    let mut lines = Vec::new();
    let mut first_round = 1;
    for round in 1..=tournament.config().number_of_rounds {
        let is_last_with_these_points = points_in(round + 1) != points_in(round);
        if is_last_with_these_points && points_in(round) > 0 {
            lines.push(format!(
                "250      {:4.1} {first_round:03} {round:03} 0001 {:04}",
                points(points_in(round)),
                last.pairing_number
            ));
        }
        if is_last_with_these_points {
            first_round = round + 1;
        }
    }
    lines
}

/// The byes requested for the rounds that are not paired yet. Those who have left are absent in
/// all of them.
fn byes_of_next_rounds(tournament: &Tournament) -> Vec<String> {
    let mut lines = Vec::new();
    let next_round = published_rounds(tournament).count() as RoundNumber + 1;
    for round in next_round..=tournament.config().number_of_rounds {
        for (letter, wanted) in [('H', ByeKind::HalfPoint), ('Z', ByeKind::ZeroPoint)] {
            let mut line = format!("240 {letter} {round:03}");
            let mut has_players = false;
            for participant in tournament.participants() {
                let bye = if participant.status == ParticipantStatus::Active {
                    tournament.requested_bye(participant.id, round)
                } else {
                    Some(ByeKind::ZeroPoint)
                };
                if bye == Some(wanted) {
                    line.push_str(&format!(" {:04}", participant.pairing_number));
                    has_players = true;
                }
            }
            if has_players {
                lines.push(line);
            }
        }
    }
    lines
}

fn date(date: Date) -> String {
    format!("{:04}/{:02}/{:02}", date.year(), date.month(), date.day())
}

fn points(points: HalfPoints) -> f64 {
    f64::from(points) / 2.0
}

/// A line break inside a name would start another line of the file.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}
