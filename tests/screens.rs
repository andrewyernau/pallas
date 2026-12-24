//! The main paths of the interface, from the first tournament to the closed registration.

#[path = "common/screen.rs"]
mod screen;

use std::path::Path;

use pallas::app::{ExportFormat, Message};
use pallas::common::date::Date;
use pallas::database::{Database, RatingList};
use pallas::model::players::Birth;
use pallas::model::rounds::{GameOutcome, GameResult};
use pallas::model::tournaments::{GameCategory, PairingSystem, TournamentStatus};
use pallas::ui::menu::{self, Command};
use pallas::ui::{participants, swap_form, tournament_form};
use screen::Screen;

const LAST_NAME: &str = "player-last-name";
const FIRST_NAME: &str = "player-first-name";
const RATING: &str = "player-rating";
const FIDE_ID: &str = "player-fide-id";

/// A database in a temporary file, to look at what the application has saved.
struct TemporaryFile(tempfile::TempDir);

impl TemporaryFile {
    fn new() -> Self {
        TemporaryFile(tempfile::tempdir().expect("there is a temporary directory"))
    }

    fn database(&self) -> Database {
        Database::open(&self.0.path().join("pallas.db")).expect("the database is opened")
    }
}

fn create_tournament(screen: &mut Screen, name: &str) {
    screen.choose("Archivo", "Nuevo torneo...");
    screen.write("tournament-name", name);
    screen.click("Aceptar");
}

/// With the dialog to add players already open.
fn add_player(screen: &mut Screen, last_name: &str, first_name: &str, rating: &str) {
    screen.write(LAST_NAME, last_name);
    screen.write(FIRST_NAME, first_name);
    screen.write(RATING, rating);
    screen.press_enter(RATING);
}

fn change_form(screen: &mut Screen, message: tournament_form::Message) {
    screen.choose("Torneo", "Datos del torneo...");
    screen.send(vec![Message::TournamentForm(message)]);
    screen.click("Aceptar");
}

#[test]
fn registers_players_and_closes_the_registration() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Open de Navidad");
    assert_eq!(screen.title(), "Open de Navidad - Pallas");

    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    assert!(screen.shows("Se ha añadido a Ruiz, Ana."));
    for (last_name, rating) in [("Soler", "2100"), ("Vidal", ""), ("Pons", "1700")] {
        add_player(&mut screen, last_name, "Joan", rating);
    }
    screen.click("Cerrar");

    // Seven rounds are too many for four players
    screen.choose("Torneo", "Cerrar inscripción");
    let explanation =
        "Hay demasiadas rondas para estos participantes, algunos tendrían que repetir rival.";
    assert!(screen.shows(explanation));
    screen.click("Aceptar");
    let rounds = tournament_form::Message::Typed(tournament_form::Input::Rounds, "3".to_string());
    change_form(&mut screen, rounds);
    screen.choose("Torneo", "Cerrar inscripción");

    let saved = &file.database().tournaments().unwrap()[0];
    assert_eq!(saved.status(), TournamentStatus::Ready);
    let names: Vec<&str> = saved
        .participants()
        .iter()
        .map(|p| p.last_name.as_str())
        .collect();
    assert_eq!(names, ["Soler", "Ruiz", "Pons", "Vidal"]);

    screen.choose("Torneo", "Reabrir inscripción");
    screen.choose("Archivo", "Cerrar torneo");
    assert!(screen.shows("Open de Navidad"));
    assert!(screen.shows("Inscripción abierta"));
}

#[test]
fn the_form_explains_what_is_wrong() {
    let mut screen = Screen::open(Database::open_in_memory().unwrap());
    screen.choose("Archivo", "Nuevo torneo...");
    screen.write("tournament-start", "9");
    screen.click("Aceptar");
    assert!(screen.shows("Escribe el nombre del torneo."));
    assert!(screen.shows("Escribe la fecha como 31/12/2026."));

    screen.click("Cancelar");
    assert!(!screen.shows("Escribe el nombre del torneo."));
}

#[test]
fn corrects_and_removes_a_player() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    add_player(&mut screen, "Soler", "Joan", "2100");
    screen.click("Cerrar");

    screen.click("Ruiz, Ana");
    screen.choose("Jugadores", "Modificar jugador...");
    screen.write(LAST_NAME, " Gil");
    screen.click("Aceptar");
    assert!(screen.shows("Ruiz Gil, Ana"));
    assert_eq!(file.database().players().unwrap().len(), 2);

    screen.click("Soler, Joan");
    screen.choose("Jugadores", "Quitar jugador...");
    screen.click("Aceptar");
    let saved = &file.database().tournaments().unwrap()[0];
    assert_eq!(saved.participants().len(), 1);
    assert_eq!(saved.participants()[0].last_name, "Ruiz Gil");
    assert_eq!(saved.participants()[0].pairing_number, 1);
}

#[test]
fn offers_players_from_other_tournaments() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Enero");
    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    screen.click("Cerrar");

    create_tournament(&mut screen, "Febrero");
    screen.choose("Jugadores", "Añadir jugador...");
    screen.write(LAST_NAME, "ru");
    screen.click("Ruiz, Ana");
    let saved = file.database().tournaments().unwrap();
    assert!(
        saved
            .iter()
            .all(|tournament| tournament.participants().len() == 1)
    );
    assert_eq!(file.database().players().unwrap().len(), 1);

    // Once registered, it is not offered again
    screen.write(LAST_NAME, "ru");
    assert!(!screen.shows("Ya guardados"));
}

#[test]
fn two_players_cannot_have_the_same_fide_id() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    screen.choose("Jugadores", "Añadir jugador...");
    screen.write(FIDE_ID, "2200001");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    screen.write(FIDE_ID, "2200001");
    add_player(&mut screen, "Soler", "Joan", "2100");
    assert!(screen.shows("Ese ID ya es de Ruiz, Ana."));
    assert_eq!(file.database().players().unwrap().len(), 1);
}

#[test]
fn changing_the_category_changes_the_ratings() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    screen.click("Cerrar");
    let mut player = file.database().players().unwrap().remove(0);
    player.set_listed_rating(GameCategory::Blitz, player.standard_rating);
    player.blitz_rating.as_mut().unwrap().rating.0 = 1700;
    file.database().save_player(&player).unwrap();

    change_form(
        &mut screen,
        tournament_form::Message::CategoryChosen(GameCategory::Blitz),
    );
    assert!(screen.shows("1700"));
}

#[test]
fn deleting_a_tournament_asks_first_and_keeps_the_players() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    screen.click("Cerrar");

    screen.choose("Archivo", "Borrar torneo...");
    screen.click("Cancelar");
    assert_eq!(file.database().tournaments().unwrap().len(), 1);

    screen.choose("Archivo", "Borrar torneo...");
    screen.click("Aceptar");
    assert_eq!(screen.title(), "Pallas");
    assert!(file.database().tournaments().unwrap().is_empty());
    assert_eq!(file.database().players().unwrap().len(), 1);
}

#[test]
fn an_open_dialog_blocks_the_menus_and_their_shortcuts() {
    let mut screen = Screen::open(Database::open_in_memory().unwrap());
    create_tournament(&mut screen, "Social");
    screen.choose("Jugadores", "Añadir jugador...");
    screen.write(LAST_NAME, "Ruiz");
    screen.send(vec![Message::Menu(menu::Message::Run(
        Command::NewTournament,
    ))]);
    assert!(screen.shows("Añadir jugador"));

    screen.send(vec![Message::Escape]);
    assert!(!screen.shows("Añadir jugador"));
    screen.click("Jugadores");
    screen.send(vec![Message::Escape]);
    assert!(!screen.shows("Añadir jugador..."));
}

/// A tournament with the registration closed and as many players as names.
fn closed_registration(file: &TemporaryFile, names: &[&str], rounds: &str) -> Screen {
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    let rounds = tournament_form::Message::Typed(tournament_form::Input::Rounds, rounds.into());
    change_form(&mut screen, rounds);
    screen.choose("Jugadores", "Añadir jugador...");
    for (index, name) in names.iter().enumerate() {
        add_player(&mut screen, name, "", &(2000 - index * 10).to_string());
    }
    screen.click("Cerrar");
    screen.choose("Torneo", "Cerrar inscripción");
    screen
}

fn start_with_white(screen: &mut Screen) {
    screen.choose("Torneo", "Empezar torneo...");
    screen.click("Blancas");
}

fn publish(screen: &mut Screen) {
    screen.choose("Ronda", "Publicar emparejamiento...");
    screen.click("Aceptar");
}

#[test]
fn plays_a_tournament_from_the_first_round_to_the_standings() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal", "Pons"], "2");
    start_with_white(&mut screen);
    assert!(screen.shows("Ronda 1 de 2. Emparejamiento sin publicar."));

    // Results are not accepted before publishing
    screen.choose("Ronda", "Ganan blancas");
    screen.send(vec![Message::Escape]);
    assert!(!screen.shows("1 - 0"));
    publish(&mut screen);
    assert!(screen.shows("Ronda 1 de 2. Faltan 2 resultados."));

    // The selection goes to the next board after each result
    screen.choose("Ronda", "Ganan blancas");
    screen.choose("Ronda", "Cerrar ronda");
    assert!(screen.shows("Faltan resultados en estas mesas, 2."));
    screen.click("Aceptar");
    screen.choose("Ronda", "Tablas");
    screen.choose("Ronda", "Cerrar ronda");
    assert!(screen.shows("Ronda 1 de 2. Cerrada."));

    screen.choose("Ronda", "Emparejar la ronda siguiente");
    publish(&mut screen);
    screen.choose("Ronda", "Negras no se presentan");
    screen.choose("Ronda", "Ganan negras");
    screen.choose("Ronda", "Cerrar ronda");
    assert!(screen.shows("Clasificación tras la ronda 2"));

    let saved = &file.database().tournaments().unwrap()[0];
    assert_eq!(saved.status(), TournamentStatus::Finished);
    let results: Vec<Vec<Option<GameResult>>> = saved
        .rounds()
        .iter()
        .map(|round| round.pairings.iter().map(|p| p.result).collect())
        .collect();
    let played = |outcome| Some(GameResult::Played(outcome));
    assert_eq!(
        results,
        [
            [played(GameOutcome::WhiteWin), played(GameOutcome::Draw)],
            [
                Some(GameResult::WhiteForfeitWin),
                played(GameOutcome::BlackWin)
            ],
        ]
    );
}

#[test]
fn changing_a_result_of_a_closed_round_asks_first() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal"], "2");
    start_with_white(&mut screen);
    publish(&mut screen);
    screen.choose("Ronda", "Ganan blancas");
    screen.choose("Ronda", "Cerrar ronda");

    screen.choose("Ronda", "Ganan negras");
    screen.click("Cancelar");
    assert!(screen.shows("1 - 0"));
    screen.choose("Ronda", "Ganan negras");
    screen.click("Aceptar");
    assert!(screen.shows("0 - 1"));
}

#[test]
fn a_player_can_miss_the_next_round_or_leave() {
    let file = TemporaryFile::new();
    let names = ["Ruiz", "Soler", "Vidal", "Pons", "Gil", "Mas"];
    let mut screen = closed_registration(&file, &names, "3");
    screen.click("Ruiz");
    screen.choose("Jugadores", "Bye de medio punto en la próxima ronda");
    assert!(screen.shows("Bye en la ronda 1"));
    screen.click("Soler");
    screen.choose("Jugadores", "Ausente en la próxima ronda");
    screen.choose("Jugadores", "Juega la próxima ronda");
    screen.click("Vidal");
    screen.choose("Jugadores", "Ausente en la próxima ronda");
    start_with_white(&mut screen);
    assert!(screen.shows("Bye pedido"));
    assert!(screen.shows("No juega"));

    let byes_and_boards = |file: &TemporaryFile| {
        let round = file.database().tournaments().unwrap()[0].rounds()[0].clone();
        (round.byes.len(), round.pairings.len())
    };
    assert_eq!(byes_and_boards(&file), (2, 2));

    // One more leaves before the round is published
    screen.choose("Ronda", "Deshacer emparejamiento");
    screen.click("Mas");
    screen.choose("Jugadores", "Retirar del torneo");
    assert!(screen.shows("Baja"));
    screen.choose("Ronda", "Emparejar la ronda siguiente");
    assert!(screen.shows("Bye por ser impares"));
    assert_eq!(byes_and_boards(&file), (4, 1));
}

#[test]
fn the_keyboard_moves_the_selection_between_boards() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal", "Pons"], "2");
    start_with_white(&mut screen);
    publish(&mut screen);
    screen.send(vec![Message::SelectNext, Message::SelectNext]);
    screen.choose("Ronda", "Tablas");
    let saved = &file.database().tournaments().unwrap()[0];
    let results = saved.rounds()[0].pairings.iter().map(|p| p.result);
    assert_eq!(
        results.collect::<Vec<_>>(),
        [None, Some(GameResult::Played(GameOutcome::Draw))]
    );
}

#[test]
fn exports_to_excel_and_says_where() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");

    // The dialog belongs to the system, so the test starts when the file has been chosen
    let chosen = file.0.path().join("social 1.2");
    screen.send(vec![Message::ExportFileChosen(
        ExportFormat::Excel,
        Some(chosen),
    )]);
    let saved = file.0.path().join("social 1.2.xlsx");
    assert!(saved.exists());
    assert!(screen.shows(&format!("Se ha guardado {}.", saved.display())));
    screen.click("Aceptar");

    let impossible = file.0.path().join("missing").join("social.xlsx");
    screen.send(vec![Message::ExportFileChosen(
        ExportFormat::Excel,
        Some(impossible.clone()),
    )]);
    assert!(!impossible.exists());
    assert!(!screen.shows(&format!("Se ha guardado {}.", impossible.display())));
}

#[test]
fn imports_the_tournament_of_a_file_and_exports_it() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let import = |path| vec![Message::ImportFileChosen(Some(path))];

    screen.send(import(fixtures.join("tournament_v1.json")));
    screen.click("Aceptar");
    assert!(file.database().tournaments().unwrap().is_empty());

    screen.send(import(fixtures.join("baku_000.trf")));
    screen.click("Aceptar");
    assert_eq!(screen.title(), "Pallas test - Pallas");
    assert!(screen.shows("Clasificación tras la ronda 6"));
    let players = file.database().players().unwrap().len();
    assert_eq!(players, 47);

    let exported = file.0.path().join("copy.trf");
    screen.send(vec![Message::ExportFileChosen(
        ExportFormat::Trf,
        Some(exported.clone()),
    )]);
    screen.click("Aceptar");

    // The players are already known the second time
    screen.send(import(exported));
    assert_eq!(file.database().tournaments().unwrap().len(), 2);
    assert_eq!(file.database().players().unwrap().len(), players);
}

#[test]
fn the_arbiter_changes_a_pairing_before_publishing_it() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal", "Pons"], "2");
    start_with_white(&mut screen);
    let boards = || {
        let tournament = &file.database().tournaments().unwrap()[0];
        let name = |id| tournament.participant(id).unwrap().last_name.clone();
        let round = tournament.rounds().last().unwrap();
        let pairings = round.pairings.iter();
        pairings
            .map(|p| format!("{}-{}", name(p.white), name(p.black)))
            .collect::<Vec<_>>()
    };
    assert_eq!(boards(), ["Ruiz-Vidal", "Pons-Soler"]);

    // The first player is the one with White on the selected board
    screen.choose("Ronda", "Intercambiar jugadores...");
    let soler = file.database().tournaments().unwrap()[0].participants()[1].id;
    screen.send(vec![Message::SwapForm(swap_form::Message::SecondChosen(
        soler,
    ))]);
    screen.click("Aceptar");
    assert_eq!(boards(), ["Soler-Vidal", "Pons-Ruiz"]);
    screen.choose("Ronda", "Cambiar los colores de la mesa");
    assert_eq!(boards(), ["Vidal-Soler", "Pons-Ruiz"]);
    assert!(screen.shows("Ronda 1 de 2. Emparejamiento sin publicar, cambiado a mano."));
    publish(&mut screen);

    // Once it is published there is nothing to change
    screen.choose("Ronda", "Cambiar los colores de la mesa");
    screen.send(vec![Message::Escape]);
    assert_eq!(boards(), ["Vidal-Soler", "Pons-Ruiz"]);
}

#[test]
fn the_arbiter_decides_when_there_is_no_legal_pairing() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal"], "2");
    start_with_white(&mut screen);
    publish(&mut screen);
    screen.choose("Ronda", "Ganan blancas");
    screen.choose("Ronda", "Cerrar ronda");

    // Ruiz and Soler have played each other, and Vidal had the bye
    screen.choose("Ver", "Lista de jugadores");
    let vidal = file.database().tournaments().unwrap()[0].participants()[2].player_id;
    screen.send(vec![Message::Participants(participants::Message::Select(
        vidal,
    ))]);
    screen.choose("Jugadores", "Retirar del torneo");
    screen.choose("Ronda", "Emparejar la ronda siguiente");
    screen.click("Aceptar");
    assert!(screen.shows("Los jugadores de la mesa 1 ya se han enfrentado."));
    screen.click("Aceptar");
    assert!(screen.shows("Ronda 2 de 2. Emparejamiento sin publicar, cambiado a mano."));
}

#[test]
fn the_fide_list_fills_the_form_and_updates_the_players() {
    let file = TemporaryFile::new();
    let list = RatingList::new(file.0.path().join("list.db"));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rating_list.txt");
    let players = list.import(&source).unwrap();
    let mut screen = Screen::open_with_list(file.database(), list);
    create_tournament(&mut screen, "Social");

    screen.choose("Jugadores", "Añadir jugador...");
    screen.write(LAST_NAME, "Núñez");
    screen.write(FIRST_NAME, "L");
    screen.click("Nunez, Luis");
    screen.press_enter(LAST_NAME);
    assert!(screen.shows("Se ha añadido a Nunez, Luis."));

    // This one has an old rating, and no other data
    add_player(&mut screen, "Núñez Peña", "Ana", "1900");
    screen.click("Cerrar");
    let mut ana = file.database().players().unwrap().pop().unwrap();
    assert_eq!(ana.last_name, "Núñez Peña");
    ana.fide_id = Some(99_000_001);
    file.database().save_player(&ana).unwrap();
    screen.send(vec![Message::RatingListImported(Ok(players))]);
    screen.click("Aceptar");

    let tournament = &file.database().tournaments().unwrap()[0];
    let participants = tournament.participants().iter();
    let data: Vec<_> = participants
        .map(|p| {
            (
                p.last_name.as_str(),
                p.rating_at_start.unwrap().0,
                p.k_factor,
            )
        })
        .collect();
    let expected = [("Nunez", 2433, Some(10)), ("Núñez Peña", 2101, Some(20))];
    assert_eq!(data, expected);
    assert!(screen.shows("2101"));
}

#[test]
fn completes_the_report_for_fide() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    change_form(
        &mut screen,
        tournament_form::Message::FideRatedToggled(true),
    );
    screen.choose("Torneo", "Datos para el informe FIDE...");
    screen.write("report-city", "Cadiz");
    screen.write("report-federation", "es");
    screen.click("Aceptar");
    assert!(screen.shows("La federación son tres letras, como ESP."));
    screen.write("report-federation", "p");
    screen.write("report-deputies", "Soler, Luis; Vidal, Eva");
    screen.click("Aceptar");

    let saved = &file.database().tournaments().unwrap()[0];
    assert_eq!(saved.location().city, "Cadiz");
    assert_eq!(saved.report().federation, "ESP");
    assert_eq!(
        saved.report().deputy_arbiters,
        ["Soler, Luis", "Vidal, Eva"]
    );
    // A tournament of one day has all its rounds on that day
    assert_eq!(saved.report().round_dates, [saved.start_date(); 7]);

    let exported = file.0.path().join("social.trf");
    screen.send(vec![Message::ExportFileChosen(
        ExportFormat::Trf,
        Some(exported.clone()),
    )]);
    assert!(screen.shows(&format!(
        "Se ha guardado {}. Para enviarlo a la FIDE falta el árbitro principal, terminar las \
         rondas.",
        exported.display()
    )));
}

#[test]
fn completes_a_player_after_the_start() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    let rounds = tournament_form::Message::Typed(tournament_form::Input::Rounds, "1".to_string());
    change_form(&mut screen, rounds);
    screen.choose("Jugadores", "Añadir jugador...");
    add_player(&mut screen, "Ruiz", "Ana", "1850");
    add_player(&mut screen, "Soler", "Luis", "");
    screen.click("Cerrar");
    screen.choose("Torneo", "Cerrar inscripción");
    screen.choose("Torneo", "Empezar torneo...");
    screen.click("Blancas");
    screen.choose("Ver", "Lista de jugadores");

    let ruiz = file.database().tournaments().unwrap()[0].participants()[0].player_id;
    screen.send(vec![Message::Participants(participants::Message::Edit(
        ruiz,
    ))]);
    assert!(screen.shows("En este torneo ya no cambian el Elo ni el título."));
    // With every explanation at the same time, the buttons are still inside the window
    screen.write("player-federation", "e");
    screen.write("player-fide-id", "x");
    screen.write("player-birth", "18/5");
    screen.click("Aceptar");
    assert!(screen.shows("Escribe la fecha como 31/12/1990, o solo el año."));
    screen.click("Cancelar");

    screen.send(vec![Message::Participants(participants::Message::Edit(
        ruiz,
    ))]);
    screen.write("player-birth", "18/05/1990");
    screen.click("Aceptar");
    let tournament = &file.database().tournaments().unwrap()[0];
    let birth = Date::new(1990, 5, 18).map(Birth::Date);
    assert_eq!(tournament.participants()[0].birth, birth);
    assert_eq!(file.database().players().unwrap()[0].birth, birth);
}

#[test]
fn shows_the_rating_changes() {
    let file = TemporaryFile::new();
    let mut screen = Screen::open(file.database());
    create_tournament(&mut screen, "Social");
    let rounds = tournament_form::Message::Typed(tournament_form::Input::Rounds, "1".to_string());
    change_form(&mut screen, rounds);
    screen.choose("Jugadores", "Añadir jugador...");
    for (last_name, rating) in [("Ruiz", "1900"), ("Soler", "1800"), ("Vidal", "1700")] {
        add_player(&mut screen, last_name, "Joan", rating);
    }
    add_player(&mut screen, "Pons", "Eva", "");
    screen.click("Cerrar");
    screen.choose("Torneo", "Cerrar inscripción");
    start_with_white(&mut screen);
    publish(&mut screen);
    screen.choose("Ronda", "Tablas");
    screen.choose("Ronda", "Tablas");

    screen.choose("Ver", "Variación de Elo");
    // Ruiz against Vidal, 200 points of difference and K 20
    assert!(screen.shows("0,76"));
    assert!(screen.shows("-5,2"));
    assert!(screen.shows("5,2"));
    // Pons drew with Soler and with the two opponents of 1800 that the rules add
    assert!(screen.shows("Elo inicial"));
}

#[test]
fn plays_a_round_robin() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal", "Pons"], "3");
    screen.choose("Torneo", "Reabrir inscripción");
    screen.choose("Torneo", "Datos del torneo...");
    assert!(screen.shows("Rondas"));
    let system = tournament_form::Message::SystemChosen(PairingSystem::RoundRobin);
    screen.send(vec![Message::TournamentForm(system)]);
    assert!(!screen.shows("Rondas"));
    assert!(!screen.shows("Byes por jugador"));
    assert!(!screen.shows("Aceleración Baku"));
    screen.click("Aceptar");
    screen.choose("Torneo", "Cerrar inscripción");

    // Nobody can ask for a bye
    screen.click("Ruiz");
    screen.choose("Jugadores", "Ausente en la próxima ronda");
    screen.send(vec![Message::Escape]);
    screen.choose("Torneo", "Empezar torneo...");
    assert!(!screen.shows("Blancas"));
    screen.click("Por Elo");
    assert!(screen.shows("Ronda 1 de 3. Emparejamiento sin publicar."));

    let saved = &file.database().tournaments().unwrap()[0];
    let names = saved.rounds()[0].pairings.iter().map(|pairing| {
        let name = |id| saved.participant(id).unwrap().last_name.clone();
        (name(pairing.white), name(pairing.black))
    });
    let expected = [("Ruiz", "Pons"), ("Soler", "Vidal")];
    assert!(names.eq(expected.map(|(white, black)| (white.to_string(), black.to_string()))));
}

#[test]
fn draws_the_numbers_of_a_round_robin() {
    let file = TemporaryFile::new();
    let mut screen = closed_registration(&file, &["Ruiz", "Soler", "Vidal", "Pons"], "3");
    screen.choose("Torneo", "Reabrir inscripción");
    let system = tournament_form::Message::SystemChosen(PairingSystem::DoubleRoundRobin);
    change_form(&mut screen, system);
    screen.choose("Torneo", "Cerrar inscripción");
    screen.choose("Torneo", "Empezar torneo...");
    screen.click("Sortear");
    assert!(screen.shows("Ronda 1 de 6. Emparejamiento sin publicar."));

    let saved = &file.database().tournaments().unwrap()[0];
    let numbers = saved.participants().iter().map(|p| p.pairing_number);
    assert!(numbers.eq(1..=4));

    publish(&mut screen);
    screen.choose("Ronda", "Tablas");
    screen.choose("Ronda", "Tablas");
    screen.choose("Ronda", "Cerrar ronda");
    screen.choose("Ver", "Cuadro de la liga");
    assert!(screen.shows("Cuadro de resultados"));
    assert!(screen.shows("X"));
    assert!(screen.shows("½"));
}
