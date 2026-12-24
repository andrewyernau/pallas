//! Texts that the interface shows for the values of the model.

use crate::common::date::Date;
use crate::database::RatingListError;
use crate::engine::pairing::{BrokenRule, PairingError};
use crate::language::tr;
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
        TournamentStatus::Draft => tr("Inscripción abierta", "Registration open"),
        TournamentStatus::Ready => tr("Listo para empezar", "Ready to start"),
        TournamentStatus::InProgress => tr("En juego", "In progress"),
        TournamentStatus::Finished => tr("Terminado", "Finished"),
        TournamentStatus::Archived => tr("Archivado", "Archived"),
    }
}

pub fn category(category: GameCategory) -> &'static str {
    match category {
        GameCategory::Standard => tr("Clásico", "Standard"),
        GameCategory::Rapid => tr("Rápido", "Rapid"),
        GameCategory::Blitz => tr("Relámpago", "Blitz"),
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
        TieBreak::AverageOpponentsBuchholz => tr(
            "Media del Buchholz de los rivales",
            "Average Buchholz of the opponents",
        )
        .to_string(),
        TieBreak::AverageOpponentsForeBuchholz => tr(
            "Media del Fore Buchholz de los rivales",
            "Average Fore Buchholz of the opponents",
        )
        .to_string(),
        TieBreak::SonnebornBerger(cut, forfeits) => {
            format!(
                "Sonneborn-Berger{}{}",
                cut_name(cut),
                forfeits_name(forfeits)
            )
        }
        TieBreak::Koya(0) => "Koya".to_string(),
        TieBreak::Koya(limit) => {
            let direction = if limit > 0 {
                tr("más", "higher")
            } else {
                tr("menos", "lower")
            };
            let change = points(HalfPoints::from(limit.unsigned_abs()));
            tr(
                format!("Koya, límite {change} {direction}"),
                format!("Koya, limit {change} {direction}"),
            )
        }
        TieBreak::DirectEncounter(forfeits) => tr(
            format!("Encuentro directo{}", forfeits_name(forfeits)),
            format!("Direct encounter{}", forfeits_name(forfeits)),
        ),
        TieBreak::NumberOfWins => tr("Número de victorias", "Number of wins").to_string(),
        TieBreak::GamesWon => tr("Victorias en el tablero", "Games won over the board").to_string(),
        TieBreak::GamesWithBlack => tr("Partidas con negras", "Games with black").to_string(),
        TieBreak::GamesWonWithBlack => {
            tr("Victorias con negras", "Games won with black").to_string()
        }
        TieBreak::ProgressiveScores(cut) => match cut.lowest() {
            0 => tr("Progresivo", "Progressive scores").to_string(),
            1 => tr(
                "Progresivo sin la primera ronda",
                "Progressive without the first round",
            )
            .to_string(),
            _ => tr(
                "Progresivo sin las dos primeras rondas",
                "Progressive without the first two rounds",
            )
            .to_string(),
        },
        TieBreak::RoundsElectedToPlay => {
            tr("Rondas que eligió jugar", "Rounds elected to play").to_string()
        }
        TieBreak::StandardPoints => tr("Puntos estándar", "Standard points").to_string(),
        TieBreak::PairingNumber(order) => tr(
            format!("Número de emparejamiento{}", order_name(order)),
            format!("Pairing number{}", order_name(order)),
        ),
        TieBreak::AverageRatingOpponents(cut) => tr(
            format!("Elo medio de los rivales{}", cut_name(cut)),
            format!("Average rating of the opponents{}", cut_name(cut)),
        ),
        TieBreak::TournamentPerformance => tr("Rendimiento", "Performance").to_string(),
        TieBreak::PerfectPerformance => {
            tr("Rendimiento perfecto", "Perfect performance").to_string()
        }
        TieBreak::AveragePerformanceOpponents => tr(
            "Rendimiento medio de los rivales",
            "Average performance of the opponents",
        )
        .to_string(),
        TieBreak::AveragePerfectPerformanceOpponents => tr(
            "Rendimiento perfecto medio de los rivales",
            "Average perfect performance of the opponents",
        )
        .to_string(),
        TieBreak::Rating(order) => tr(
            format!("Elo{}", order_name(order)),
            format!("Rating{}", order_name(order)),
        ),
    };
    format!("{} - {name}", tie_break.code())
}

fn cut_name(cut: Cut) -> &'static str {
    match cut {
        Cut::None => "",
        Cut::Lowest => tr(" sin el peor", " without the lowest"),
        Cut::LowestTwo => tr(" sin dos peores", " without the lowest two"),
        Cut::Median => tr(" sin los extremos", " without the extremes"),
        Cut::MedianTwo => tr(" sin dos extremos", " without two extremes"),
    }
}

fn forfeits_name(forfeits: Forfeits) -> &'static str {
    match forfeits {
        Forfeits::AsUnplayed => "",
        Forfeits::AsPlayed => tr(", incomp.", ", forfeits"),
    }
}

fn order_name(order: Order) -> &'static str {
    match order {
        Order::Usual => "",
        Order::Reversed => tr(" al revés", " reversed"),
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
        .replace('.', tr(",", "."))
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
        ByeKind::PairingAllocated => tr("Bye por ser impares", "Pairing-allocated bye"),
        ByeKind::HalfPoint => tr("Bye pedido", "Requested bye"),
        ByeKind::ZeroPoint => tr("No juega", "Not playing"),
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
pub fn crosstable_note() -> &'static str {
    tr(
        "Los resultados son los del jugador de la fila. Las partidas de quien \
         se retira antes de la mitad no suman puntos.",
        "The results are those of the player of the row. The games of whoever \
         leaves before half of the tournament give no points.",
    )
}

/// Below the rating changes
pub fn initial_rating_note() -> &'static str {
    tr(
        "La FIDE publica el Elo inicial a partir de 5 partidas, que \
         pueden ser de varios torneos, y si llega a 1400.",
        "FIDE publishes the initial rating after 5 games, which can be from \
         several tournaments, and only if it is at least 1400.",
    )
}

pub fn standings_title(tournament: &Tournament) -> String {
    let rounds = tournament.rounds().iter();
    match rounds.filter(|round| round.has_all_results()).count() {
        0 => tr("Clasificación inicial", "Initial standings").to_string(),
        rounds => tr(
            format!("Clasificación tras la ronda {rounds}"),
            format!("Standings after round {rounds}"),
        ),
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
            ValidationProblem::EmptyName => {
                tr("Falta el nombre del torneo.", "The tournament has no name.")
            }
            ValidationProblem::EndsBeforeItStarts => tr(
                "El torneo termina antes de empezar.",
                "The tournament ends before it starts.",
            ),
            ValidationProblem::NoRounds => tr(
                "El torneo no tiene rondas.",
                "The tournament has no rounds.",
            ),
            ValidationProblem::NotEnoughParticipants => tr(
                "Hacen falta al menos dos participantes.",
                "At least two participants are needed.",
            ),
            ValidationProblem::TooManyRounds => tr(
                "Hay demasiadas rondas para estos participantes, algunos tendrían que repetir rival.",
                "There are too many rounds for these participants, some would have to \
                 repeat an opponent.",
            ),
            ValidationProblem::TooManyForRoundRobin => tr(
                "Una liga puede tener como mucho 128 participantes.",
                "A round robin can have 128 participants at most.",
            ),
            ValidationProblem::TieBreakNotValidInRoundRobin => tr(
                "Los desempates Buchholz no sirven para una liga.",
                "The Buchholz tie-breaks are not valid in a round robin.",
            ),
            ValidationProblem::InconsistentScoring => tr(
                "Ganar debe valer más que empatar, y empatar más que perder.",
                "A win must be worth more than a draw, and a draw more than a loss.",
            ),
            ValidationProblem::ScoringNotValidForBaku => tr(
                "La aceleración Baku necesita la puntuación clásica.",
                "The Baku acceleration needs the classic scoring.",
            ),
            ValidationProblem::RatingTieBreakWithUnratedPlayers => tr(
                "Hay jugadores sin Elo y un desempate que lo necesita.",
                "There are players without a rating and a tie-break that needs it.",
            ),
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
        let players = count(
            without_fide_id,
            tr("participante", "participant"),
            tr("participantes", "participants"),
        );
        texts.push(tr(
            format!("Falta el ID FIDE de {players}."),
            format!("The FIDE ID of {players} is missing."),
        ));
    }
    if without_federation > 0 {
        let players = count(
            without_federation,
            tr("participante", "participant"),
            tr("participantes", "participants"),
        );
        texts.push(tr(
            format!("Falta la federación de {players}."),
            format!("The federation of {players} is missing."),
        ));
    }
    texts
}

pub fn tournament_error(error: &TournamentError) -> String {
    match error {
        TournamentError::AlreadyRegistered => tr(
            "Ese jugador ya está inscrito.",
            "That player is already registered.",
        )
        .to_string(),
        TournamentError::Invalid(found) => problems(found).join(" "),
        TournamentError::WrongStatus(current) => tr(
            format!(
                "No se puede hacer con el torneo en este estado ({}).",
                status(*current)
            ),
            format!(
                "It is not possible with the tournament in this state ({}).",
                status(*current)
            ),
        ),
        TournamentError::MissingResults(boards) => {
            let boards: Vec<String> = boards.iter().map(|board| board.to_string()).collect();
            tr(
                format!("Faltan resultados en estas mesas, {}.", boards.join(", ")),
                format!(
                    "Results are missing on these boards, {}.",
                    boards.join(", ")
                ),
            )
        }
        TournamentError::TooManyRequestedByes => tr(
            "Ese jugador ya ha gastado sus byes de medio punto.",
            "That player has no half-point byes left.",
        )
        .to_string(),
        TournamentError::NotInRoundRobin => tr(
            "En una liga los emparejamientos están fijados desde el principio.",
            "In a round robin the pairings are fixed from the start.",
        )
        .to_string(),
        TournamentError::Pairing(PairingError::NoLegalPairing) => tr(
            "No hay ningún emparejamiento que cumpla las normas. Tiene que decidir el árbitro \
             principal.",
            "No pairing complies with the rules. The chief arbiter has to decide.",
        )
        .to_string(),
        TournamentError::Pairing(PairingError::NobodyToPair) => tr(
            "No hay jugadores disponibles para la ronda.",
            "There are no players available for the round.",
        )
        .to_string(),
        other => tr(
            format!("No se ha podido completar la operación ({other})."),
            format!("The operation could not be completed ({other})."),
        ),
    }
}

/// The rules that a pairing changed by the arbiter does not respect. Empty if it does.
pub fn broken_rules(tournament: &Tournament, broken: &[BrokenRule]) -> String {
    let name = |id| {
        let participant = tournament.participant(id);
        participant.map_or(String::new(), participant_name)
    };
    let texts = broken.iter().map(|rule| match *rule {
        BrokenRule::RepeatedOpponent(board) => tr(
            format!("Los jugadores de la mesa {board} ya se han enfrentado."),
            format!("The players of board {board} have already met."),
        ),
        BrokenRule::RepeatedBye(player) => tr(
            format!("{} ya ha ganado una ronda sin jugar.", name(player)),
            format!("{} has already won a round without playing.", name(player)),
        ),
        BrokenRule::RepeatedColor(player) => tr(
            format!("{} repite color más de lo permitido.", name(player)),
            format!("{} repeats a color more than allowed.", name(player)),
        ),
    });
    texts.collect::<Vec<_>>().join(" ")
}

pub fn rating_list_error(error: &RatingListError) -> String {
    let reason = match error {
        RatingListError::NotARatingList => tr(
            "ese archivo no es la lista combinada en texto. Es players_list.zip, y se descarga de \
             ratings.fide.com/download_lists.phtml",
            "that file is not the combined list in text. It is players_list.zip, from \
             ratings.fide.com/download_lists.phtml",
        )
        .to_string(),
        RatingListError::InvalidLine(line) => tr(
            format!("no se entiende la línea {line}"),
            format!("line {line} cannot be understood"),
        ),
        other => other.to_string(),
    };
    tr(
        format!("No se ha podido importar la lista porque {reason}."),
        format!("The list could not be imported because {reason}."),
    )
}

/// What the arbiter has to complete before sending the file to FIDE. Empty if it has everything.
pub fn missing_data(missing: &[MissingData]) -> String {
    let players = |count_of| {
        count(
            count_of,
            tr("jugador", "player"),
            tr("jugadores", "players"),
        )
    };
    let texts = missing.iter().map(|data| match *data {
        MissingData::City => tr("la ciudad", "the city").to_string(),
        MissingData::Federation => tr(
            "la federación del torneo",
            "the federation of the tournament",
        )
        .to_string(),
        MissingData::ChiefArbiter => tr("el árbitro principal", "the chief arbiter").to_string(),
        MissingData::RoundDates => {
            tr("las fechas de las rondas", "the dates of the rounds").to_string()
        }
        MissingData::FideIds(number) => tr(
            format!("el ID FIDE de {}", players(number)),
            format!("the FIDE ID of {}", players(number)),
        ),
        MissingData::Sexes(number) => tr(
            format!("el sexo de {}", players(number)),
            format!("the sex of {}", players(number)),
        ),
        MissingData::BirthDates(number) => tr(
            format!("el nacimiento de {}", players(number)),
            format!("the birth of {}", players(number)),
        ),
        MissingData::Results => tr("terminar las rondas", "finishing the rounds").to_string(),
    });
    let texts: Vec<String> = texts.collect();
    if texts.is_empty() {
        return String::new();
    }
    tr(
        format!("Para enviarlo a la FIDE falta {}.", texts.join(", ")),
        format!(
            "Before sending it to FIDE, this is missing, {}.",
            texts.join(", ")
        ),
    )
}

/// Why a file of another program has not been imported.
pub fn trf_error(error: &TrfError) -> String {
    let reason = match error {
        TrfError::NoPlayers => tr("no tiene jugadores", "it has no players").to_string(),
        TrfError::InvalidLine(line) => tr(
            format!("la línea {line} no sigue el formato TRF"),
            format!("line {line} does not follow the TRF format"),
        ),
        TrfError::UnsupportedRecord(line) => tr(
            format!("la línea {line} tiene datos que Pallas todavía no admite"),
            format!("line {line} has data that Pallas does not support yet"),
        ),
        TrfError::UnsupportedResult(line) => tr(
            format!("la línea {line} tiene un resultado que Pallas todavía no admite"),
            format!("line {line} has a result that Pallas does not support yet"),
        ),
        TrfError::NotInBergerTables(round) => tr(
            format!("la ronda {round} no sigue las tablas de Berger"),
            format!("round {round} does not follow the Berger tables"),
        ),
        TrfError::UnsupportedSystem(code) => tr(
            format!("Pallas no tiene el sistema de emparejamiento {code}"),
            format!("Pallas does not have the pairing system {code}"),
        ),
        TrfError::UnsupportedTieBreak(code) => tr(
            format!("Pallas no tiene el desempate {code}"),
            format!("Pallas does not have the tie-break {code}"),
        ),
        TrfError::UnsupportedAcceleration => tr(
            "los puntos virtuales no son los del sistema Baku",
            "the virtual points are not those of the Baku system",
        )
        .to_string(),
        TrfError::RepeatedPlayer(player) => tr(
            format!("el número o el ID FIDE del jugador {player} está repetido"),
            format!("the number or the FIDE ID of player {player} is repeated"),
        ),
        TrfError::Contradiction { player, round } => tr(
            format!("los datos de la ronda {round} del jugador {player} se contradicen"),
            format!("the data of player {player} in round {round} is contradictory"),
        ),
        TrfError::UnfinishedRound(round) => tr(
            format!("faltan resultados en la ronda {round}, que no es la última"),
            format!("results are missing in round {round}, which is not the last one"),
        ),
        TrfError::Invalid(found) => {
            return tr(
                format!(
                    "No se ha podido importar el torneo. {}",
                    problems(found).join(" ")
                ),
                format!(
                    "The tournament could not be imported. {}",
                    problems(found).join(" ")
                ),
            );
        }
    };
    tr(
        format!("No se ha podido importar el torneo porque {reason}."),
        format!("The tournament could not be imported because {reason}."),
    )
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
