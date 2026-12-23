//! Texts that the interface shows for the values of the model.

use crate::common::date::Date;
use crate::engine::pairing::PairingError;
use crate::model::participants::Participant;
use crate::model::rounds::{ByeKind, GameOutcome, GameResult};
use crate::model::tournaments::{
    ByePolicy, GameCategory, HalfPoints, TieBreak, Tournament, TournamentError, TournamentStatus,
    ValidationProblem,
};

pub fn date(date: Date) -> String {
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

pub fn status(status: TournamentStatus) -> &'static str {
    match status {
        TournamentStatus::Draft => "Inscripción abierta",
        TournamentStatus::Ready => "Listo para empezar",
        TournamentStatus::InProgress => "En juego",
        TournamentStatus::Finished => "Terminado",
        TournamentStatus::Archived => "Archivado",
    }
}

pub fn category(category: GameCategory) -> &'static str {
    match category {
        GameCategory::Standard => "Clásico",
        GameCategory::Rapid => "Rápido",
        GameCategory::Blitz => "Relámpago",
    }
}

pub fn count(amount: usize, singular: &str, plural: &str) -> String {
    format!("{amount} {}", if amount == 1 { singular } else { plural })
}

pub fn full_name(last_name: &str, first_name: &str) -> String {
    if first_name.is_empty() {
        last_name.to_string()
    } else {
        format!("{last_name}, {first_name}")
    }
}

pub fn participant_name(participant: &Participant) -> String {
    full_name(&participant.last_name, &participant.first_name)
}

pub fn tie_break(tie_break: TieBreak) -> &'static str {
    match tie_break {
        TieBreak::Buchholz => "Buchholz",
        TieBreak::BuchholzCut1 => "Buchholz sin el peor",
        TieBreak::BuchholzCut2 => "Buchholz sin los dos peores",
        TieBreak::BuchholzMedian1 => "Buchholz mediano",
        TieBreak::BuchholzMedian2 => "Buchholz mediano 2",
        TieBreak::ForeBuchholz => "Buchholz previo a la última ronda",
        TieBreak::AverageOpponentsBuchholz => "Media del Buchholz de los rivales",
        TieBreak::SonnebornBerger => "Sonneborn-Berger",
        TieBreak::SonnebornBergerCut1 => "Sonneborn-Berger sin el peor",
        TieBreak::DirectEncounter => "Encuentro directo",
        TieBreak::NumberOfWins => "Número de victorias",
        TieBreak::GamesWon => "Victorias en el tablero",
        TieBreak::GamesWithBlack => "Partidas con negras",
        TieBreak::GamesWonWithBlack => "Victorias con negras",
        TieBreak::ProgressiveScores => "Progresivo",
        TieBreak::ProgressiveScoresCut1 => "Progresivo sin la primera ronda",
        TieBreak::RoundsElectedToPlay => "Rondas que eligió jugar",
        TieBreak::StandardPoints => "Puntos estándar",
        TieBreak::PairingNumber => "Número de emparejamiento",
        TieBreak::AverageRatingOpponents => "Elo medio de los rivales",
        TieBreak::AverageRatingOpponentsCut1 => "Elo medio de los rivales sin el peor",
        TieBreak::TournamentPerformance => "Rendimiento (TPR)",
        TieBreak::PerfectPerformance => "Rendimiento perfecto (PTP)",
        TieBreak::AveragePerformanceOpponents => "Rendimiento medio de los rivales",
        TieBreak::AveragePerfectPerformanceOpponents => "Rendimiento perfecto medio de los rivales",
        TieBreak::Rating => "Elo",
    }
}

/// Score with halves, for instance 3½
pub fn points(points: HalfPoints) -> String {
    match (points / 2, points % 2) {
        (whole, 0) => whole.to_string(),
        (0, _) => "½".to_string(),
        (whole, _) => format!("{whole}½"),
    }
}

/// Tie-break values have at most two decimals.
pub fn tie_break_value(value: f64) -> String {
    // Adding zero turns the negative zero of an empty sum into a normal one
    let text = format!("{:.2}", value + 0.0);
    text.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

/// White on the left. A forfeit is written with signs, as FIDE does.
pub fn result(result: GameResult) -> &'static str {
    match result {
        GameResult::Played(GameOutcome::WhiteWin) => "1 - 0",
        GameResult::Played(GameOutcome::Draw) => "½ - ½",
        GameResult::Played(GameOutcome::BlackWin) => "0 - 1",
        GameResult::WhiteForfeitWin => "+ - -",
        GameResult::BlackForfeitWin => "- - +",
        GameResult::DoubleForfeit => "- - -",
    }
}

/// Why somebody does not play a round.
pub fn bye(kind: ByeKind) -> &'static str {
    match kind {
        ByeKind::PairingAllocated => "Bye por ser impares",
        ByeKind::HalfPoint => "Bye pedido",
        ByeKind::ZeroPoint => "No juega",
    }
}

pub fn bye_points(policy: ByePolicy, kind: ByeKind) -> HalfPoints {
    match kind {
        ByeKind::PairingAllocated => policy.pairing_allocated,
        ByeKind::HalfPoint => policy.half_point,
        ByeKind::ZeroPoint => 0,
    }
}

pub fn standings_title(tournament: &Tournament) -> String {
    let rounds = tournament.rounds().iter();
    match rounds.filter(|round| round.has_all_results()).count() {
        0 => "Clasificación inicial".to_string(),
        rounds => format!("Clasificación tras la ronda {rounds}"),
    }
}

/// What is missing before the registration can be closed. The problems of the participants are
/// counted together, because the table already shows who has them.
pub fn problems(problems: &[ValidationProblem]) -> Vec<String> {
    let mut texts = Vec::new();
    let mut without_fide_id = 0;
    let mut without_federation = 0;
    for problem in problems {
        let text = match problem {
            ValidationProblem::EmptyName => "Falta el nombre del torneo.",
            ValidationProblem::EndsBeforeItStarts => "El torneo termina antes de empezar.",
            ValidationProblem::NoRounds => "El torneo no tiene rondas.",
            ValidationProblem::NotEnoughParticipants => "Hacen falta al menos dos participantes.",
            ValidationProblem::TooManyRounds => {
                "Hay demasiadas rondas para estos participantes, algunos tendrían que repetir rival."
            }
            ValidationProblem::InconsistentScoring => {
                "Ganar debe valer más que empatar, y empatar más que perder."
            }
            ValidationProblem::ScoringNotValidForBaku => {
                "La aceleración Baku necesita la puntuación clásica."
            }
            ValidationProblem::RatingTieBreakWithUnratedPlayers => {
                "Hay jugadores sin Elo y un desempate que lo necesita."
            }
            ValidationProblem::MissingFideId(_) => {
                without_fide_id += 1;
                continue;
            }
            ValidationProblem::MissingFederation(_) => {
                without_federation += 1;
                continue;
            }
        };
        texts.push(text.to_string());
    }
    if without_fide_id > 0 {
        let players = count(without_fide_id, "participante", "participantes");
        texts.push(format!("Falta el ID FIDE de {players}."));
    }
    if without_federation > 0 {
        let players = count(without_federation, "participante", "participantes");
        texts.push(format!("Falta la federación de {players}."));
    }
    texts
}

pub fn tournament_error(error: &TournamentError) -> String {
    match error {
        TournamentError::AlreadyRegistered => "Ese jugador ya está inscrito.".to_string(),
        TournamentError::Invalid(found) => problems(found).join(" "),
        TournamentError::WrongStatus(current) => {
            format!(
                "No se puede hacer con el torneo en este estado ({}).",
                status(*current)
            )
        }
        TournamentError::MissingResults(boards) => {
            let boards: Vec<String> = boards.iter().map(|board| board.to_string()).collect();
            format!("Faltan resultados en estas mesas, {}.", boards.join(", "))
        }
        TournamentError::TooManyRequestedByes => {
            "Ese jugador ya ha gastado sus byes de medio punto.".to_string()
        }
        TournamentError::Pairing(PairingError::NoLegalPairing) => {
            "No hay ningún emparejamiento que cumpla las normas. Tiene que decidir el árbitro \
             principal."
                .to_string()
        }
        TournamentError::Pairing(PairingError::NobodyToPair) => {
            "No hay jugadores disponibles para la ronda.".to_string()
        }
        other => format!("No se ha podido completar la operación ({other})."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_points_and_tie_breaks() {
        assert_eq!([0, 1, 2, 7].map(points), ["0", "½", "1", "3½"]);
        let values = [-0.0, 0.5, 12.0, 10.25, 2300.0];
        assert_eq!(
            values.map(tie_break_value),
            ["0", "0,5", "12", "10,25", "2300"]
        );
    }
}
