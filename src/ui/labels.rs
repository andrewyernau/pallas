//! Texts that the interface shows for the values of the model.

use crate::common::date::Date;
use crate::database::RatingListError;
use crate::engine::pairing::{BrokenRule, PairingError};
use crate::model::participants::Participant;
use crate::model::players::Birth;
use crate::model::rounds::{ByeKind, GameOutcome, GameResult};
use crate::model::tie_breaks::{Cut, Forfeits, Order, TieBreak};
use crate::model::tournaments::{
    ByePolicy, GameCategory, HalfPoints, Tournament, TournamentError, TournamentStatus,
    ValidationProblem,
};
use crate::trf::{MissingData, TrfError};

pub fn date(date: Date) -> String {
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

/// Day, month and year with four digits, for instance 31/12/2026
pub fn read_date(text: &str) -> Option<Date> {
    let mut parts = text.trim().split('/');
    let day = parts.next()?.trim().parse().ok()?;
    let month = parts.next()?.trim().parse().ok()?;
    let year = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() || !(1900..=2999).contains(&year) {
        return None;
    }
    Date::new(year, month, day)
}

/// The three capital letters that FIDE uses for each federation.
pub fn is_federation(text: &str) -> bool {
    text.len() == 3 && text.chars().all(|c| c.is_ascii_uppercase())
}

/// A date or only the year.
pub fn birth(birth: Birth) -> String {
    match birth {
        Birth::Year(year) => year.to_string(),
        Birth::Date(birth) => date(birth),
    }
}

pub fn read_birth(text: &str) -> Option<Birth> {
    let year = text.trim().parse().ok();
    let year = year.filter(|year| (1900..=2999).contains(year));
    year.map(Birth::Year)
        .or_else(|| read_date(text).map(Birth::Date))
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

/// The code goes first, because it is how the regulations name them. The names are short to fit
/// in one line of the form.
pub fn tie_break(tie_break: TieBreak) -> String {
    let name = match tie_break {
        TieBreak::Buchholz(cut, forfeits) => {
            format!("Buchholz{}{}", cut_name(cut), forfeits_name(forfeits))
        }
        TieBreak::ForeBuchholz(cut, forfeits) => {
            format!("Fore Buchholz{}{}", cut_name(cut), forfeits_name(forfeits))
        }
        TieBreak::AverageOpponentsBuchholz => "Media del Buchholz de los rivales".to_string(),
        TieBreak::AverageOpponentsForeBuchholz => {
            "Media del Fore Buchholz de los rivales".to_string()
        }
        TieBreak::SonnebornBerger(cut, forfeits) => {
            format!(
                "Sonneborn-Berger{}{}",
                cut_name(cut),
                forfeits_name(forfeits)
            )
        }
        TieBreak::Koya(0) => "Koya".to_string(),
        TieBreak::Koya(limit) => {
            let direction = if limit > 0 { "más" } else { "menos" };
            let change = points(HalfPoints::from(limit.unsigned_abs()));
            format!("Koya, límite {change} {direction}")
        }
        TieBreak::DirectEncounter(forfeits) => {
            format!("Encuentro directo{}", forfeits_name(forfeits))
        }
        TieBreak::NumberOfWins => "Número de victorias".to_string(),
        TieBreak::GamesWon => "Victorias en el tablero".to_string(),
        TieBreak::GamesWithBlack => "Partidas con negras".to_string(),
        TieBreak::GamesWonWithBlack => "Victorias con negras".to_string(),
        TieBreak::ProgressiveScores(cut) => match cut.lowest() {
            0 => "Progresivo".to_string(),
            1 => "Progresivo sin la primera ronda".to_string(),
            _ => "Progresivo sin las dos primeras rondas".to_string(),
        },
        TieBreak::RoundsElectedToPlay => "Rondas que eligió jugar".to_string(),
        TieBreak::StandardPoints => "Puntos estándar".to_string(),
        TieBreak::PairingNumber(order) => {
            format!("Número de emparejamiento{}", order_name(order))
        }
        TieBreak::AverageRatingOpponents(cut) => {
            format!("Elo medio de los rivales{}", cut_name(cut))
        }
        TieBreak::TournamentPerformance => "Rendimiento".to_string(),
        TieBreak::PerfectPerformance => "Rendimiento perfecto".to_string(),
        TieBreak::AveragePerformanceOpponents => "Rendimiento medio de los rivales".to_string(),
        TieBreak::AveragePerfectPerformanceOpponents => {
            "Rendimiento perfecto medio de los rivales".to_string()
        }
        TieBreak::Rating(order) => format!("Elo{}", order_name(order)),
    };
    format!("{} - {name}", tie_break.code())
}

fn cut_name(cut: Cut) -> &'static str {
    match cut {
        Cut::None => "",
        Cut::Lowest => " sin el peor",
        Cut::LowestTwo => " sin dos peores",
        Cut::Median => " sin los extremos",
        Cut::MedianTwo => " sin dos extremos",
    }
}

fn forfeits_name(forfeits: Forfeits) -> &'static str {
    match forfeits {
        Forfeits::AsUnplayed => "",
        Forfeits::AsPlayed => ", incomp.",
    }
}

fn order_name(order: Order) -> &'static str {
    match order {
        Order::Usual => "",
        Order::Reversed => " al revés",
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

/// Below the crosstable of a round robin
pub const CROSSTABLE: &str = "Los resultados son los del jugador de la fila. Las partidas de quien \
    se retira antes de la mitad no suman puntos.";

/// Below the rating changes
pub const INITIAL_RATING: &str = "La FIDE publica el Elo inicial a partir de 5 partidas, que \
    pueden ser de varios torneos, y si llega a 1400.";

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
            ValidationProblem::TooManyForRoundRobin => {
                "Una liga puede tener como mucho 128 participantes."
            }
            ValidationProblem::TieBreakNotValidInRoundRobin => {
                "Los desempates Buchholz no sirven para una liga."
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
        TournamentError::NotInRoundRobin => {
            "En una liga los emparejamientos están fijados desde el principio.".to_string()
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

/// The rules that a pairing changed by the arbiter does not respect. Empty if it does.
pub fn broken_rules(tournament: &Tournament, broken: &[BrokenRule]) -> String {
    let name = |id| {
        let participant = tournament.participant(id);
        participant.map_or(String::new(), participant_name)
    };
    let texts = broken.iter().map(|rule| match *rule {
        BrokenRule::RepeatedOpponent(board) => {
            format!("Los jugadores de la mesa {board} ya se han enfrentado.")
        }
        BrokenRule::RepeatedBye(player) => {
            format!("{} ya ha ganado una ronda sin jugar.", name(player))
        }
        BrokenRule::RepeatedColor(player) => {
            format!("{} repite color más de lo permitido.", name(player))
        }
    });
    texts.collect::<Vec<_>>().join(" ")
}

pub fn rating_list_error(error: &RatingListError) -> String {
    let reason = match error {
        RatingListError::NotARatingList => {
            "ese archivo no es la lista combinada en texto. Es players_list.zip, y se descarga de \
             ratings.fide.com/download_lists.phtml"
                .to_string()
        }
        RatingListError::InvalidLine(line) => format!("no se entiende la línea {line}"),
        other => other.to_string(),
    };
    format!("No se ha podido importar la lista porque {reason}.")
}

/// What the arbiter has to complete before sending the file to FIDE. Empty if it has everything.
pub fn missing_data(missing: &[MissingData]) -> String {
    let players = |count_of| count(count_of, "jugador", "jugadores");
    let texts = missing.iter().map(|data| match *data {
        MissingData::City => "la ciudad".to_string(),
        MissingData::Federation => "la federación del torneo".to_string(),
        MissingData::ChiefArbiter => "el árbitro principal".to_string(),
        MissingData::RoundDates => "las fechas de las rondas".to_string(),
        MissingData::FideIds(number) => format!("el ID FIDE de {}", players(number)),
        MissingData::Sexes(number) => format!("el sexo de {}", players(number)),
        MissingData::BirthDates(number) => format!("el nacimiento de {}", players(number)),
        MissingData::Results => "terminar las rondas".to_string(),
    });
    let texts: Vec<String> = texts.collect();
    if texts.is_empty() {
        return String::new();
    }
    format!("Para enviarlo a la FIDE falta {}.", texts.join(", "))
}

/// Why a file of another program has not been imported.
pub fn trf_error(error: &TrfError) -> String {
    let reason = match error {
        TrfError::NoPlayers => "no tiene jugadores".to_string(),
        TrfError::InvalidLine(line) => format!("la línea {line} no sigue el formato TRF"),
        TrfError::UnsupportedRecord(line) => {
            format!("la línea {line} tiene datos que Pallas todavía no admite")
        }
        TrfError::UnsupportedResult(line) => {
            format!("la línea {line} tiene un resultado que Pallas todavía no admite")
        }
        TrfError::NotInBergerTables(round) => {
            format!("la ronda {round} no sigue las tablas de Berger")
        }
        TrfError::UnsupportedSystem(code) => {
            format!("Pallas no tiene el sistema de emparejamiento {code}")
        }
        TrfError::UnsupportedTieBreak(code) => format!("Pallas no tiene el desempate {code}"),
        TrfError::UnsupportedAcceleration => {
            "los puntos virtuales no son los del sistema Baku".to_string()
        }
        TrfError::RepeatedPlayer(player) => {
            format!("el número o el ID FIDE del jugador {player} está repetido")
        }
        TrfError::Contradiction { player, round } => {
            format!("los datos de la ronda {round} del jugador {player} se contradicen")
        }
        TrfError::UnfinishedRound(round) => {
            format!("faltan resultados en la ronda {round}, que no es la última")
        }
        TrfError::Invalid(found) => {
            return format!(
                "No se ha podido importar el torneo. {}",
                problems(found).join(" ")
            );
        }
    };
    format!("No se ha podido importar el torneo porque {reason}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_dates_as_they_are_written_in_spain() {
        assert_eq!(read_date("5/1/2027"), Date::new(2027, 1, 5));
        assert_eq!(read_date(" 31/12/2026 "), Date::new(2026, 12, 31));
        for wrong in ["31/2/2026", "2026-12-31", "1/1/26", "1/1/2026/3", ""] {
            assert_eq!(read_date(wrong), None, "{wrong}");
        }
        assert_eq!(read_birth("1990"), Some(Birth::Year(1990)));
        assert_eq!(
            read_birth("18/5/1990"),
            Date::new(1990, 5, 18).map(Birth::Date)
        );
        assert_eq!(read_birth("90"), None);
    }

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
