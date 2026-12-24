//! Menu bar at the top of the window.

use iced::widget::{button, column, container, mouse_area, opaque, pin, row, space, text};
use iced::{Element, Fill};

use super::components::horizontal_line;
use super::theme;
use crate::language::{Language, tr};
use crate::model::rounds::{GameOutcome, GameResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    File,
    Tournament,
    Players,
    Round,
    View,
    Help,
}

/// Everything that can be done from the menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    NewTournament,
    OpenTournament,
    CloseTournament,
    DeleteTournament,
    ExportToExcel,
    ExportToPdf,
    ExportToTrf,
    ImportTrf,
    ImportRatingList,
    Quit,

    EditTournament,
    CloseRegistration,
    ReopenRegistration,
    StartTournament,
    EditReport,

    AddPlayer,
    EditPlayer,
    RemovePlayer,
    /// These three are about the next round to be paired
    GiveHalfPointBye,
    MarkAbsent,
    MarkPresent,
    WithdrawPlayer,
    ReinstatePlayer,

    PairRound,
    PublishRound,
    DiscardRound,
    CloseRound,
    /// Changes in a pairing that is not published yet
    SwapPlayers,
    /// Of the selected board
    SwapColors,
    /// For the selected board
    SetResult(GameResult),

    ShowPlayers,
    ShowRound,
    ShowStandings,
    ShowRatingChanges,
    /// Only in a round robin
    ShowCrosstable,
    ShowPreviousRound,
    ShowNextRound,
    UseLanguage(Language),

    ShowManual,
}

#[derive(Debug, Clone, Copy)]
pub enum Message {
    TitlePressed(Menu),
    TitleHovered(Menu),
    Close,
    Run(Command),
}

const MENUS: [Menu; 6] = [
    Menu::File,
    Menu::Tournament,
    Menu::Players,
    Menu::Round,
    Menu::View,
    Menu::Help,
];
const TITLE_WIDTH: f32 = 96.0;
const MENU_WIDTH: f32 = 315.0;

impl Menu {
    fn title(self) -> &'static str {
        match self {
            Menu::File => tr("Archivo", "File"),
            Menu::Tournament => tr("Torneo", "Tournament"),
            Menu::Players => tr("Jugadores", "Players"),
            Menu::Round => tr("Ronda", "Round"),
            Menu::View => tr("Ver", "View"),
            Menu::Help => tr("Ayuda", "Help"),
        }
    }

    /// The commands of the menu, in groups separated by a line.
    fn groups(self) -> &'static [&'static [Command]] {
        match self {
            Menu::File => &[
                &[
                    Command::NewTournament,
                    Command::OpenTournament,
                    Command::CloseTournament,
                ],
                &[Command::ImportTrf, Command::ExportToTrf],
                &[Command::ExportToExcel, Command::ExportToPdf],
                &[Command::ImportRatingList],
                &[Command::DeleteTournament],
                &[Command::Quit],
            ],
            Menu::Tournament => &[
                &[Command::EditTournament],
                &[Command::CloseRegistration, Command::ReopenRegistration],
                &[Command::StartTournament],
                &[Command::EditReport],
            ],
            Menu::Players => &[
                &[
                    Command::AddPlayer,
                    Command::EditPlayer,
                    Command::RemovePlayer,
                ],
                &[
                    Command::GiveHalfPointBye,
                    Command::MarkAbsent,
                    Command::MarkPresent,
                ],
                &[Command::WithdrawPlayer, Command::ReinstatePlayer],
            ],
            Menu::Round => &[
                &[
                    Command::PairRound,
                    Command::DiscardRound,
                    Command::PublishRound,
                    Command::CloseRound,
                ],
                &[Command::SwapPlayers, Command::SwapColors],
                &[
                    Command::SetResult(GameResult::Played(GameOutcome::WhiteWin)),
                    Command::SetResult(GameResult::Played(GameOutcome::Draw)),
                    Command::SetResult(GameResult::Played(GameOutcome::BlackWin)),
                ],
                &[
                    Command::SetResult(GameResult::WhiteForfeitWin),
                    Command::SetResult(GameResult::BlackForfeitWin),
                    Command::SetResult(GameResult::DoubleForfeit),
                ],
            ],
            Menu::View => &[
                &[
                    Command::ShowPlayers,
                    Command::ShowRound,
                    Command::ShowStandings,
                    Command::ShowRatingChanges,
                    Command::ShowCrosstable,
                ],
                &[Command::ShowPreviousRound, Command::ShowNextRound],
                &[
                    Command::UseLanguage(Language::Spanish),
                    Command::UseLanguage(Language::English),
                ],
            ],
            Menu::Help => &[&[Command::ShowManual]],
        }
    }
}

impl Command {
    fn label(self) -> &'static str {
        match self {
            Command::NewTournament => tr("Nuevo torneo...", "New tournament..."),
            Command::OpenTournament => tr("Abrir torneo", "Open tournament"),
            Command::CloseTournament => tr("Cerrar torneo", "Close tournament"),
            Command::DeleteTournament => tr("Borrar torneo...", "Delete tournament..."),
            Command::ExportToExcel => {
                tr("Exportar todo a Excel...", "Export everything to Excel...")
            }
            Command::ExportToPdf => {
                tr("Exportar esta lista a PDF...", "Export this list to PDF...")
            }
            Command::ImportTrf => tr("Importar un torneo TRF...", "Import a TRF tournament..."),
            Command::ImportRatingList => tr(
                "Importar la lista de Elo de la FIDE...",
                "Import the FIDE rating list...",
            ),
            Command::ExportToTrf => tr(
                "Exportar el torneo a TRF...",
                "Export the tournament to TRF...",
            ),
            Command::Quit => tr("Salir", "Quit"),
            Command::EditTournament => tr("Datos del torneo...", "Tournament details..."),
            Command::CloseRegistration => tr("Cerrar inscripción", "Close registration"),
            Command::ReopenRegistration => tr("Reabrir inscripción", "Reopen registration"),
            Command::EditReport => tr(
                "Datos para el informe FIDE...",
                "Details for the FIDE report...",
            ),
            Command::AddPlayer => tr("Añadir jugador...", "Add player..."),
            Command::EditPlayer => tr("Modificar jugador...", "Edit player..."),
            Command::RemovePlayer => tr("Quitar jugador...", "Remove player..."),
            Command::StartTournament => tr("Empezar torneo...", "Start tournament..."),
            Command::GiveHalfPointBye => tr(
                "Bye de medio punto en la próxima ronda",
                "Half-point bye in the next round",
            ),
            Command::MarkAbsent => tr("Ausente en la próxima ronda", "Absent in the next round"),
            Command::MarkPresent => tr("Juega la próxima ronda", "Plays the next round"),
            Command::WithdrawPlayer => tr("Retirar del torneo", "Withdraw from the tournament"),
            Command::ReinstatePlayer => tr("Reincorporar al torneo", "Return to the tournament"),
            Command::PairRound => tr("Emparejar la ronda siguiente", "Pair the next round"),
            Command::DiscardRound => tr("Deshacer emparejamiento", "Undo the pairing"),
            Command::PublishRound => tr("Publicar emparejamiento...", "Publish the pairing..."),
            Command::CloseRound => tr("Cerrar ronda", "Close round"),
            Command::SwapPlayers => tr("Intercambiar jugadores...", "Swap players..."),
            Command::SwapColors => tr(
                "Cambiar los colores de la mesa",
                "Swap the colors of the board",
            ),
            Command::SetResult(result) => match result {
                GameResult::Played(GameOutcome::WhiteWin) => tr("Ganan blancas", "White wins"),
                GameResult::Played(GameOutcome::Draw) => tr("Tablas", "Draw"),
                GameResult::Played(GameOutcome::BlackWin) => tr("Ganan negras", "Black wins"),
                GameResult::WhiteForfeitWin => {
                    tr("Negras no se presentan", "Black does not show up")
                }
                GameResult::BlackForfeitWin => {
                    tr("Blancas no se presentan", "White does not show up")
                }
                GameResult::DoubleForfeit => tr("No se presenta ninguno", "Nobody shows up"),
            },
            Command::ShowPlayers => tr("Lista de jugadores", "List of players"),
            Command::ShowRound => tr("Última ronda", "Last round"),
            Command::ShowStandings => tr("Clasificación", "Standings"),
            Command::ShowRatingChanges => tr("Variación de Elo", "Rating changes"),
            Command::ShowCrosstable => tr("Cuadro de la liga", "Crosstable"),
            Command::ShowPreviousRound => tr("Ronda anterior", "Previous round"),
            Command::ShowNextRound => tr("Ronda posterior", "Following round"),
            // Each one in its own language, for whoever does not understand the other
            Command::UseLanguage(Language::Spanish) => "Español",
            Command::UseLanguage(Language::English) => "English",
            Command::ShowManual => tr("Manual de Pallas", "Pallas manual"),
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Command::NewTournament => "Ctrl+N",
            Command::AddPlayer => "Ins",
            Command::RemovePlayer => tr("Supr", "Del"),
            Command::SetResult(GameResult::Played(GameOutcome::WhiteWin)) => "1",
            Command::SetResult(GameResult::Played(GameOutcome::Draw)) => "5",
            Command::SetResult(GameResult::Played(GameOutcome::BlackWin)) => "0",
            Command::ShowPlayers => "F2",
            Command::ShowRound => "F3",
            Command::ShowStandings => "F4",
            Command::ShowRatingChanges => "F5",
            Command::ShowCrosstable => "F6",
            Command::ShowManual => "F1",
            Command::ShowPreviousRound => tr("Re Pág", "Page Up"),
            Command::ShowNextRound => tr("Av Pág", "Page Down"),
            _ => "",
        }
    }
}

pub fn view_bar<'a>(open: Option<Menu>) -> Element<'a, Message> {
    let mut titles = row![];
    for menu in MENUS {
        let title = button(text(menu.title()))
            .width(TITLE_WIDTH)
            .padding([4, 10])
            .style(theme::menu_item(open == Some(menu)))
            .on_press(Message::TitlePressed(menu));
        titles = titles.push(mouse_area(title).on_enter(Message::TitleHovered(menu)));
    }
    column![titles, horizontal_line()].into()
}

/// The open menu, to be placed over the content that is below the bar. A click anywhere else
/// closes it.
pub fn view_open<'a>(menu: Menu, is_enabled: impl Fn(Command) -> bool) -> Element<'a, Message> {
    let mut entries = column![];
    for (index, group) in menu.groups().iter().enumerate() {
        if index > 0 {
            entries = entries.push(container(horizontal_line()).padding([3, 0]));
        }
        for &command in *group {
            let content = row![text(command.label()).width(Fill), text(command.shortcut())];
            let entry = button(content)
                .width(Fill)
                .padding([4, 10])
                .style(theme::menu_item(false))
                .on_press_maybe(is_enabled(command).then_some(Message::Run(command)));
            entries = entries.push(entry);
        }
    }

    let position = MENUS.iter().position(|&other| other == menu).unwrap_or(0);
    let list = container(entries)
        .width(MENU_WIDTH)
        .padding(3)
        .style(theme::raised);
    let outside = mouse_area(space::horizontal().height(Fill)).on_press(Message::Close);
    iced::widget::stack![
        opaque(outside),
        pin(opaque(list)).x(position as f32 * TITLE_WIDTH)
    ]
    .into()
}
