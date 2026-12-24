//! State of the application and what each message does.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};

use iced::keyboard::{self, Key, key::Named};
use iced::widget::{column, container, operation, row, stack, text};
use iced::{Element, Fill, Subscription, Task};

use crate::common::date::Date;
use crate::database::{Database, DatabaseError, RatingList};
use crate::engine::pairing::{PairingError, broken_rules};
use crate::engine::standings::{Standing, standings};
use crate::export::{self, Listing};
use crate::language::{self, Language, tr};
use crate::model::participants::{Participant, ParticipantId, ParticipantStatus};
use crate::model::players::{Player, PlayerId};
use crate::model::rounds::{
    BoardNumber, ByeKind, Color, GameOutcome, GameResult, Round, RoundNumber, RoundStatus,
};
use crate::model::tournaments::{
    RatingConfig, Tournament, TournamentError, TournamentId, TournamentStatus,
};
use crate::trf::{self, ImportedTournament, TrfFile};
use crate::ui::components::{dialog, push_button, scroll_to_row};
use crate::ui::menu::{self, Command, Menu};
use crate::ui::player_form::{self, LAST_NAME_INPUT, PlayerForm};
use crate::ui::report_form::{self, CITY_INPUT, ReportForm};
use crate::ui::swap_form::{self, SwapForm};
use crate::ui::tournament_form::{self, NAME_INPUT, TournamentDetails, TournamentForm};
use crate::ui::{
    labels, listing, manual, participants, round, standings as standings_table, start_form,
    tournament_list,
};

pub struct App {
    database: Database,
    rating_list: RatingList,
    is_importing_list: bool,

    tournaments: Vec<Tournament>,
    selected_tournament: Option<TournamentId>,

    /// The open tournament, None while the list of tournaments is shown
    tournament: Option<Tournament>,
    /// What is shown of the open tournament
    view: View,
    selected_player: Option<PlayerId>,
    selected_board: Option<BoardNumber>,

    open_menu: Option<Menu>,
    form: Option<Form>,
    /// Shown in front of everything else, also of the form
    notice: Option<Notice>,
}

enum View {
    Players,
    Round(RoundNumber),
    /// Calculated when they are shown, because it is a lot of work to do it for each frame
    Standings(Vec<Standing>),
    RatingChanges(Listing),
    Crosstable(Listing),
}

enum Form {
    Start,
    Tournament(TournamentForm),
    Player(PlayerForm),
    Swap(SwapForm),
    Report(ReportForm),
    /// The position of the chapter that is shown
    Manual(usize),
}

/// Text that the user has to accept before going on.
struct Notice {
    text: String,
    /// For a question, what is done when the answer is yes
    question: Option<Question>,
}

#[derive(Clone, Copy)]
enum Question {
    DeleteTournament(TournamentId),
    RemovePlayer(PlayerId),
    PublishRound,
    /// When there is no legal pairing
    PairByHand,
    /// Correction of a round that is already closed
    ChangeResult(RoundNumber, BoardNumber, GameResult),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// The players, the rounds and the standings
    Excel,
    /// Only what is on the screen, to print it
    Pdf,
    /// The file of FIDE, for the federation or for other programs
    Trf,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            ExportFormat::Excel => "xlsx",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Trf => "trf",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Menu(menu::Message),
    TournamentList(tournament_list::Message),
    Participants(participants::Message),
    Round(round::Message),
    StartForm(start_form::Message),
    TournamentForm(tournament_form::Message),
    PlayerForm(player_form::Message),
    SwapForm(swap_form::Message),
    ReportForm(report_form::Message),
    Manual(manual::Message),
    /// None when the dialog to choose the file was cancelled
    ExportFileChosen(ExportFormat, Option<PathBuf>),
    ImportFileChosen(Option<PathBuf>),
    RatingListChosen(Option<PathBuf>),
    /// How many players it has, or why it could not be imported
    RatingListImported(Result<usize, String>),
    NoticeAccepted,
    NoticeCancelled,
    FocusNext,
    FocusPrevious,
    Escape,
    SelectPrevious,
    SelectNext,
}

impl App {
    pub fn new(database: Database, rating_list: RatingList) -> Result<Self, DatabaseError> {
        Ok(App {
            tournaments: database.tournaments()?,
            database,
            rating_list,
            is_importing_list: false,
            selected_tournament: None,
            tournament: None,
            view: View::Players,
            selected_player: None,
            selected_board: None,
            open_menu: None,
            form: None,
            notice: None,
        })
    }

    pub fn title(&self) -> String {
        match &self.tournament {
            Some(tournament) => format!("{} - Pallas", tournament.name()),
            None => "Pallas".to_string(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match self.handle(message) {
            Ok(task) => task,
            Err(error) => {
                self.show(tr(
                    format!("No se ha podido leer o guardar los datos ({error})."),
                    format!("The data could not be read or saved ({error})."),
                ));
                Task::none()
            }
        }
    }

    fn handle(&mut self, message: Message) -> Result<Task<Message>, DatabaseError> {
        match message {
            Message::Menu(message) => return self.handle_menu(message),

            Message::TournamentList(tournament_list::Message::Select(id)) => {
                self.selected_tournament = Some(id);
            }
            Message::TournamentList(tournament_list::Message::Open(id)) => {
                self.selected_tournament = Some(id);
                return self.run(Command::OpenTournament);
            }
            Message::Participants(participants::Message::Select(id)) => {
                self.selected_player = Some(id);
            }
            Message::Participants(participants::Message::Edit(id)) => {
                self.selected_player = Some(id);
                return self.run(Command::EditPlayer);
            }

            Message::Round(round::Message::Select(board)) => self.selected_board = Some(board),
            Message::SelectPrevious => return Ok(self.move_selection(-1)),
            Message::SelectNext => return Ok(self.move_selection(1)),

            Message::StartForm(message) => {
                let color = match message {
                    start_form::Message::Cancel => {
                        self.form = None;
                        return Ok(Task::none());
                    }
                    start_form::Message::ColorChosen(color) => color,
                    start_form::Message::Draw => draw_color(),
                    start_form::Message::DrawNumbers => return self.draw_numbers_and_start(),
                    // They already have them, and the tables decide the colors
                    start_form::Message::NumbersByRating => Color::White,
                };
                return self.start(color);
            }
            Message::TournamentForm(message) => {
                if let Some(Form::Tournament(form)) = &mut self.form {
                    match form.update(message) {
                        tournament_form::Action::None => {}
                        tournament_form::Action::Cancel => self.form = None,
                        tournament_form::Action::Submit(details) => self.save_details(*details)?,
                    }
                }
            }
            Message::PlayerForm(message) => {
                if let Some(Form::Player(form)) = &mut self.form {
                    match form.update(message) {
                        player_form::Action::None => {}
                        player_form::Action::Cancel => self.form = None,
                        player_form::Action::Add(player) => {
                            self.database.save_player(&player)?;
                            return self.register(&player);
                        }
                        player_form::Action::AddKnown(id) => {
                            if let Some(player) = self.player(id)? {
                                return self.register(&player);
                            }
                        }
                        player_form::Action::Save(player) => {
                            self.database.save_player(&player)?;
                            let is_saved = self.change(|tournament| {
                                if tournament.status() == TournamentStatus::Draft {
                                    tournament.update_registration(&player)
                                } else {
                                    tournament.update_personal_data(&player)
                                }
                            })?;
                            if is_saved {
                                self.form = None;
                            }
                        }
                    }
                }
            }

            Message::SwapForm(message) => {
                if let Some(Form::Swap(form)) = &mut self.form {
                    match form.update(message) {
                        swap_form::Action::None => {}
                        swap_form::Action::Cancel => self.form = None,
                        swap_form::Action::Swap(first, second) => {
                            self.form = None;
                            self.change_draft(|tournament| tournament.swap_players(first, second))?;
                        }
                    }
                }
            }

            Message::ReportForm(message) => {
                if let Some(Form::Report(form)) = &mut self.form {
                    match form.update(message) {
                        report_form::Action::None => {}
                        report_form::Action::Cancel => self.form = None,
                        report_form::Action::Submit { city, report } => {
                            self.form = None;
                            self.change(|tournament| tournament.set_report(city, report))?;
                        }
                    }
                }
            }

            Message::Manual(manual::Message::ChapterChosen(chapter)) => {
                self.form = Some(Form::Manual(chapter));
                return Ok(manual::scroll_to_top());
            }
            Message::Manual(manual::Message::Close) => self.form = None,

            Message::ExportFileChosen(format, Some(file)) => self.export(format, file),
            Message::ImportFileChosen(Some(file)) => return self.import(&file),
            Message::RatingListChosen(Some(file)) => return Ok(self.import_rating_list(file)),
            Message::ExportFileChosen(_, None)
            | Message::ImportFileChosen(None)
            | Message::RatingListChosen(None) => {}
            Message::RatingListImported(result) => self.finish_rating_list(result)?,

            Message::NoticeAccepted => {
                let question = self.notice.take().and_then(|notice| notice.question);
                match question {
                    Some(Question::DeleteTournament(id)) => {
                        self.database.delete_tournament(id)?;
                        self.show_list()?;
                    }
                    Some(Question::RemovePlayer(id)) => self.remove_player(id)?,
                    Some(Question::PublishRound) => {
                        self.change(Tournament::publish_round)?;
                        return Ok(self.show_last_round());
                    }
                    Some(Question::PairByHand) => {
                        self.change_draft(|tournament| {
                            tournament.pair_next_round_by_hand().map(|_| ())
                        })?;
                        return Ok(self.show_last_round());
                    }
                    Some(Question::ChangeResult(round, board, result)) => {
                        return self.set_result(round, board, result);
                    }
                    None => {}
                }
            }
            Message::NoticeCancelled => self.notice = None,

            Message::FocusNext => return Ok(operation::focus_next()),
            Message::FocusPrevious => return Ok(operation::focus_previous()),
            Message::Escape => {
                if self.notice.is_some() {
                    self.notice = None;
                } else if self.open_menu.is_some() {
                    self.open_menu = None;
                } else {
                    self.form = None;
                }
            }
        }
        Ok(Task::none())
    }

    fn handle_menu(&mut self, message: menu::Message) -> Result<Task<Message>, DatabaseError> {
        match message {
            menu::Message::TitlePressed(menu) if self.open_menu == Some(menu) => {
                self.open_menu = None;
            }
            menu::Message::TitlePressed(menu) => self.open_menu = Some(menu),
            // With one menu open, the mouse goes from one to another without clicking
            menu::Message::TitleHovered(menu) => {
                if self.open_menu.is_some() {
                    self.open_menu = Some(menu);
                }
            }
            menu::Message::Close => self.open_menu = None,
            menu::Message::Run(command) => {
                self.open_menu = None;
                return self.run(command);
            }
        }
        Ok(Task::none())
    }

    /// If the command makes sense now. The menus show the others in gray.
    fn is_enabled(&self, command: Command) -> bool {
        // A dialog has to be closed before doing anything else
        if self.form.is_some() || self.notice.is_some() {
            return false;
        }
        if let Command::NewTournament | Command::ImportTrf | Command::ShowManual | Command::Quit =
            command
        {
            return true;
        }
        if command == Command::ImportRatingList {
            return !self.is_importing_list;
        }
        // The one in use is in gray
        if let Command::UseLanguage(language) = command {
            return language != language::current();
        }
        let Some(tournament) = &self.tournament else {
            return matches!(command, Command::OpenTournament | Command::DeleteTournament)
                && self.selected_tournament.is_some();
        };

        let status = tournament.status();
        let is_draft = status == TournamentStatus::Draft;
        let is_ready = status == TournamentStatus::Ready;
        let is_in_progress = status == TournamentStatus::InProgress;
        let last_round = tournament.rounds().last().map(|round| round.status);
        match command {
            Command::NewTournament
            | Command::ImportTrf
            | Command::ImportRatingList
            | Command::UseLanguage(_)
            | Command::ShowManual
            | Command::Quit => true,
            Command::OpenTournament => false,
            Command::CloseTournament | Command::DeleteTournament => true,
            Command::ExportToExcel | Command::ExportToPdf | Command::ExportToTrf => true,

            Command::EditTournament | Command::CloseRegistration => is_draft,
            Command::ReopenRegistration | Command::StartTournament => is_ready,

            Command::EditReport => status != TournamentStatus::Archived,

            Command::AddPlayer => is_draft || (is_in_progress && !self.is_round_robin()),
            Command::EditPlayer => {
                status != TournamentStatus::Archived && self.selected_participant().is_some()
            }
            Command::RemovePlayer => is_draft && self.selected_participant().is_some(),
            Command::GiveHalfPointBye
            | Command::MarkAbsent
            | Command::MarkPresent
            | Command::WithdrawPlayer
            | Command::ReinstatePlayer => self
                .selected_participant()
                .is_some_and(|participant| can_change(tournament, participant, command)),

            Command::PairRound => {
                is_in_progress && matches!(last_round, None | Some(RoundStatus::Completed))
            }
            Command::DiscardRound | Command::PublishRound => {
                last_round == Some(RoundStatus::Paired)
            }
            Command::SwapPlayers | Command::SwapColors => {
                let shown_status = self.shown_round().map(|round| round.status);
                shown_status == Some(RoundStatus::Paired)
                    && self.selected_board.is_some()
                    && !self.is_round_robin()
            }
            Command::CloseRound => matches!(
                last_round,
                Some(RoundStatus::Published | RoundStatus::InProgress)
            ),
            Command::SetResult(_) => {
                let is_published = self
                    .shown_round()
                    .is_some_and(|round| round.status != RoundStatus::Paired);
                is_published
                    && self.selected_board.is_some()
                    && status != TournamentStatus::Archived
            }

            Command::ShowPlayers | Command::ShowStandings | Command::ShowRatingChanges => true,
            Command::ShowRound => last_round.is_some(),
            Command::ShowCrosstable => self.is_round_robin(),
            Command::ShowPreviousRound => self.shown_round().is_some_and(|round| round.number > 1),
            Command::ShowNextRound => self
                .shown_round()
                .is_some_and(|round| usize::from(round.number) < tournament.rounds().len()),
        }
    }

    fn run(&mut self, command: Command) -> Result<Task<Message>, DatabaseError> {
        if !self.is_enabled(command) {
            return Ok(Task::none());
        }
        match command {
            Command::NewTournament => {
                self.form = Some(Form::Tournament(TournamentForm::new(today())));
                return Ok(operation::focus(NAME_INPUT));
            }
            Command::OpenTournament => {
                if let Some(id) = self.selected_tournament {
                    self.tournament = self.database.tournament(id)?;
                    self.selected_player = None;
                    return Ok(self.show_most_useful());
                }
            }
            Command::CloseTournament => self.show_list()?,
            Command::DeleteTournament => {
                if let Some(tournament) = self.current_tournament() {
                    self.notice = Some(Notice {
                        text: tr(
                            format!("¿Borrar el torneo {}?", tournament.name()),
                            format!("Delete the tournament {}?", tournament.name()),
                        ),
                        question: Some(Question::DeleteTournament(tournament.id())),
                    });
                }
            }
            Command::ExportToExcel => {
                if let Some(tournament) = &self.tournament {
                    return Ok(choose_file(ExportFormat::Excel, tournament.name()));
                }
            }
            Command::ExportToPdf => {
                if let (Some(tournament), Some(listing)) = (&self.tournament, self.shown_listing())
                {
                    let name = format!("{} - {}", tournament.name(), listing.name);
                    return Ok(choose_file(ExportFormat::Pdf, &name));
                }
            }
            Command::ExportToTrf => {
                if let Some(tournament) = &self.tournament {
                    return Ok(choose_file(ExportFormat::Trf, tournament.name()));
                }
            }
            Command::ImportTrf => {
                return Ok(choose_file_to_open(
                    tr("Importar un torneo TRF", "Import a TRF tournament"),
                    tr("Torneo en formato FIDE", "Tournament in the FIDE format"),
                    &["trf", "trfx", "txt"],
                    Message::ImportFileChosen,
                ));
            }
            Command::ImportRatingList => {
                return Ok(choose_file_to_open(
                    tr(
                        "Importar la lista de Elo de la FIDE",
                        "Import the FIDE rating list",
                    ),
                    tr("Lista combinada de la FIDE", "FIDE combined list"),
                    &["zip", "txt"],
                    Message::RatingListChosen,
                ));
            }
            Command::Quit => return Ok(iced::exit()),

            Command::EditTournament => {
                if let Some(tournament) = &self.tournament {
                    self.form = Some(Form::Tournament(TournamentForm::edit(tournament)));
                    return Ok(operation::focus(NAME_INPUT));
                }
            }
            Command::CloseRegistration => {
                self.change(Tournament::mark_ready)?;
            }
            Command::ReopenRegistration => {
                self.change(Tournament::back_to_draft)?;
            }

            Command::StartTournament => self.form = Some(Form::Start),

            Command::EditReport => {
                if let Some(tournament) = &self.tournament {
                    self.form = Some(Form::Report(ReportForm::new(tournament)));
                    return Ok(operation::focus(CITY_INPUT));
                }
            }

            Command::AddPlayer => {
                self.view = View::Players;
                return self.open_new_player(String::new());
            }
            Command::EditPlayer => return self.open_selected_player(),
            Command::RemovePlayer => {
                if let Some(participant) = self.selected_participant() {
                    let name = labels::participant_name(participant);
                    self.notice = Some(Notice {
                        text: tr(
                            format!("¿Quitar a {name} del torneo?"),
                            format!("Remove {name} from the tournament?"),
                        ),
                        question: Some(Question::RemovePlayer(participant.player_id)),
                    });
                }
            }
            Command::GiveHalfPointBye
            | Command::MarkAbsent
            | Command::MarkPresent
            | Command::WithdrawPlayer
            | Command::ReinstatePlayer => self.change_participation(command)?,

            Command::PairRound => return self.pair_round(),
            Command::DiscardRound => {
                self.change(Tournament::discard_draft_round)?;
                return Ok(self.show_last_round());
            }
            Command::PublishRound => {
                let warning = self.broken_rules();
                let question = tr(
                    "¿Publicar el emparejamiento? Después ya no se podrá deshacer.",
                    "Publish the pairing? It cannot be undone afterwards.",
                );
                self.notice = Some(Notice {
                    text: format!("{warning} {question}").trim_start().to_string(),
                    question: Some(Question::PublishRound),
                });
            }
            Command::CloseRound => {
                if self.change(Tournament::complete_round)? {
                    return Ok(self.show_most_useful());
                }
            }
            Command::SwapPlayers => {
                if let (Some(tournament), Some(round)) = (&self.tournament, self.shown_round()) {
                    let mut pairings = round.pairings.iter();
                    let selected = pairings.find(|p| Some(p.board) == self.selected_board);
                    self.form = Some(Form::Swap(SwapForm::new(tournament, round, selected)));
                }
            }
            Command::SwapColors => {
                if let Some(board) = self.selected_board {
                    self.change_draft(|tournament| tournament.swap_colors(board))?;
                }
            }
            Command::SetResult(result) => return self.ask_or_set_result(result),

            Command::ShowPlayers => {
                self.view = View::Players;
                return Ok(scroll_to_row(0));
            }
            Command::ShowRound => return Ok(self.show_last_round()),
            Command::ShowStandings => return Ok(self.show_standings()),
            Command::ShowRatingChanges => {
                if let Some(tournament) = &self.tournament {
                    self.view = View::RatingChanges(export::rating_changes(tournament));
                }
                return Ok(scroll_to_row(0));
            }
            Command::ShowCrosstable => {
                if let Some(tournament) = &self.tournament {
                    self.view = View::Crosstable(export::crosstable(tournament));
                }
                return Ok(scroll_to_row(0));
            }
            Command::UseLanguage(language) => self.use_language(language)?,
            Command::ShowManual => self.form = Some(Form::Manual(0)),
            Command::ShowPreviousRound => return Ok(self.show_other_round(-1)),
            Command::ShowNextRound => return Ok(self.show_other_round(1)),
        }
        Ok(Task::none())
    }

    fn use_language(&mut self, language: Language) -> Result<(), DatabaseError> {
        self.database.save_language(language)?;
        language::use_language(language);
        // The listings that are already calculated have texts
        if let Some(tournament) = &self.tournament {
            match &mut self.view {
                View::RatingChanges(listing) => *listing = export::rating_changes(tournament),
                View::Crosstable(listing) => *listing = export::crosstable(tournament),
                View::Players | View::Round(_) | View::Standings(_) => {}
            }
        }
        Ok(())
    }

    fn show(&mut self, text: String) {
        self.notice = Some(Notice {
            text,
            question: None,
        });
    }

    /// The standings once the tournament is over, the last round while it is being played and
    /// the players before that.
    fn show_most_useful(&mut self) -> Task<Message> {
        match self.tournament.as_ref().map(Tournament::status) {
            Some(TournamentStatus::Finished | TournamentStatus::Archived) => self.show_standings(),
            _ => self.show_last_round(),
        }
    }

    fn show_standings(&mut self) -> Task<Message> {
        if let Some(tournament) = &self.tournament {
            let rows = standings(tournament, &tournament.config().tie_breaks);
            self.view = View::Standings(rows);
        }
        scroll_to_row(0)
    }

    /// If there are no rounds yet, it shows the players.
    fn show_last_round(&mut self) -> Task<Message> {
        let rounds = self.tournament.as_ref().map_or(&[][..], Tournament::rounds);
        match rounds.last().map(|round| round.number) {
            Some(number) => self.show_round(number),
            None => {
                self.view = View::Players;
                scroll_to_row(0)
            }
        }
    }

    fn show_other_round(&mut self, step: i8) -> Task<Message> {
        match self.shown_round().map(|round| round.number) {
            Some(number) => self.show_round(number.saturating_add_signed(step)),
            None => Task::none(),
        }
    }

    /// Shows the round with the first board that needs a result selected.
    fn show_round(&mut self, number: RoundNumber) -> Task<Message> {
        self.view = View::Round(number);
        let Some(round) = self.shown_round() else {
            return Task::none();
        };
        let pending = round
            .pairings
            .iter()
            .position(|pairing| pairing.result.is_none())
            .unwrap_or(0);
        self.selected_board = round.pairings.get(pending).map(|pairing| pairing.board);
        scroll_to_row(pending)
    }

    fn is_round_robin(&self) -> bool {
        let tournament = self.tournament.as_ref();
        tournament.is_some_and(|tournament| tournament.config().pairing_system.is_round_robin())
    }

    fn shown_round(&self) -> Option<&Round> {
        let View::Round(number) = self.view else {
            return None;
        };
        let rounds = self.tournament.as_ref()?.rounds();
        rounds.iter().find(|round| round.number == number)
    }

    /// Selects the row above or below, for the arrow keys.
    fn move_selection(&mut self, step: isize) -> Task<Message> {
        if self.form.is_some() || self.notice.is_some() || self.open_menu.is_some() {
            return Task::none();
        }
        let row = match (&self.tournament, &self.view) {
            (None, _) => {
                let ids = self.tournaments.iter().map(Tournament::id).collect();
                select_neighbor(&mut self.selected_tournament, ids, step)
            }
            (Some(tournament), View::Players) => {
                let ids = tournament.participants().iter().map(|p| p.player_id);
                select_neighbor(&mut self.selected_player, ids.collect(), step)
            }
            (Some(_), View::Round(_)) => {
                let pairings = self.shown_round().map_or(&[][..], |round| &round.pairings);
                let boards = pairings.iter().map(|pairing| pairing.board).collect();
                select_neighbor(&mut self.selected_board, boards, step)
            }
            (Some(_), View::Standings(_) | View::RatingChanges(_) | View::Crosstable(_)) => None,
        };
        row.map_or(Task::none(), scroll_to_row)
    }

    fn show_list(&mut self) -> Result<(), DatabaseError> {
        self.selected_tournament = self.tournament.take().map(|tournament| tournament.id());
        self.tournaments = self.database.tournaments()?;
        let is_there = self
            .tournaments
            .iter()
            .any(|tournament| Some(tournament.id()) == self.selected_tournament);
        if !is_there {
            self.selected_tournament = None;
        }
        Ok(())
    }

    /// The open tournament or, in the list, the selected one.
    fn current_tournament(&self) -> Option<&Tournament> {
        self.tournament.as_ref().or_else(|| {
            self.tournaments
                .iter()
                .find(|tournament| Some(tournament.id()) == self.selected_tournament)
        })
    }

    /// Only while the players are shown, to never change someone who is not on the screen.
    fn selected_participant(&self) -> Option<&Participant> {
        if !matches!(self.view, View::Players) {
            return None;
        }
        self.tournament
            .as_ref()?
            .participants()
            .iter()
            .find(|participant| Some(participant.player_id) == self.selected_player)
    }

    fn player(&self, id: PlayerId) -> Result<Option<Player>, DatabaseError> {
        let players = self.database.players()?;
        Ok(players.into_iter().find(|player| player.id == id))
    }

    /// Changes the open tournament and saves it. If anything fails it stays as it was. Returns
    /// false, and explains why, when the tournament does not allow the change.
    fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Tournament) -> Result<T, TournamentError>,
    ) -> Result<bool, DatabaseError> {
        let Some(mut tournament) = self.tournament.clone() else {
            return Ok(false);
        };
        if let Err(error) = change(&mut tournament) {
            self.show(labels::tournament_error(&error));
            return Ok(false);
        }
        self.database.save_tournament(&tournament)?;
        self.tournament = Some(tournament);
        Ok(true)
    }

    fn pair_round(&mut self) -> Result<Task<Message>, DatabaseError> {
        let mut has_legal_pairing = true;
        let is_paired = self.change(|tournament| {
            let result = tournament.pair_next_round().map(|_| ());
            let no_legal_pairing = TournamentError::Pairing(PairingError::NoLegalPairing);
            has_legal_pairing = result != Err(no_legal_pairing);
            result
        })?;
        if is_paired {
            return Ok(self.show_last_round());
        }
        if !has_legal_pairing {
            self.notice = Some(Notice {
                text: tr(
                    "No hay ningún emparejamiento que cumpla las normas, así que decide el \
                     árbitro principal. ¿Emparejar a los que van seguidos en la clasificación, \
                     para cambiarlos después a mano?",
                    "No pairing complies with the rules, so the chief arbiter decides. Pair \
                     those who are next to each other in the standings, to change them by \
                     hand later?",
                )
                .to_string(),
                question: Some(Question::PairByHand),
            });
        }
        Ok(Task::none())
    }

    /// Changes the pairing that is not published yet, and warns if it breaks any rule.
    fn change_draft(
        &mut self,
        change: impl FnOnce(&mut Tournament) -> Result<(), TournamentError>,
    ) -> Result<(), DatabaseError> {
        if self.change(change)? {
            let warning = self.broken_rules();
            if !warning.is_empty() {
                self.show(warning);
            }
        }
        Ok(())
    }

    /// The rules that the last round does not respect. The calculated pairings always do.
    fn broken_rules(&self) -> String {
        let Some(tournament) = &self.tournament else {
            return String::new();
        };
        match tournament.rounds().last() {
            Some(round) if round.changed_by_hand => {
                labels::broken_rules(tournament, &broken_rules(tournament, round))
            }
            _ => String::new(),
        }
    }

    /// Changes the open tournament, or creates a new one if the form was for that.
    fn save_details(&mut self, details: TournamentDetails) -> Result<(), DatabaseError> {
        let TournamentDetails {
            is_new,
            name,
            location,
            start_date,
            end_date,
            config,
        } = details;
        if is_new {
            let id = self.database.next_tournament_id()?;
            let tournament = Tournament::new(id, name, location, start_date, end_date, config);
            self.database.save_tournament(&tournament)?;
            self.tournament = Some(tournament);
            self.view = View::Players;
            self.selected_player = None;
            self.form = None;
            return Ok(());
        }

        let players = self.database.players()?;
        let is_saved = self.change(|tournament| {
            tournament.set_details(name, location, start_date, end_date)?;
            tournament.set_config(config)?;
            // The category may be another one, and with it the rating of each participant
            for player in &players {
                if tournament
                    .participants()
                    .iter()
                    .any(|p| p.player_id == player.id)
                {
                    tournament.update_registration(player)?;
                }
            }
            Ok(())
        })?;
        if is_saved {
            self.form = None;
        }
        Ok(())
    }

    fn draw_numbers_and_start(&mut self) -> Result<Task<Message>, DatabaseError> {
        self.change(|tournament| {
            let participants = tournament.participants().iter();
            let mut order: Vec<ParticipantId> = participants.map(|p| p.id).collect();
            order.sort_by_cached_key(|_| random_number());
            tournament.set_pairing_order(&order)
        })?;
        self.start(Color::White)
    }

    /// Starts the tournament and pairs the first round. If it cannot be paired, it does not start.
    fn start(&mut self, color: Color) -> Result<Task<Message>, DatabaseError> {
        self.form = None;
        let is_started = self.change(|tournament| {
            tournament.start(color)?;
            tournament.pair_next_round().map(|_| ())
        })?;
        if is_started {
            return Ok(self.show_last_round());
        }
        Ok(Task::none())
    }

    fn ask_or_set_result(&mut self, result: GameResult) -> Result<Task<Message>, DatabaseError> {
        let (Some(round), Some(board)) = (self.shown_round(), self.selected_board) else {
            return Ok(Task::none());
        };
        let number = round.number;
        if round.status != RoundStatus::Completed {
            return self.set_result(number, board, result);
        }
        self.notice = Some(Notice {
            text: tr(
                format!(
                    "La ronda {number} ya está cerrada. ¿Cambiar el resultado de la mesa {board} a {}?",
                    labels::result(result)
                ),
                format!(
                    "Round {number} is already closed. Change the result of board {board} to {}?",
                    labels::result(result)
                ),
            ),
            question: Some(Question::ChangeResult(number, board, result)),
        });
        Ok(Task::none())
    }

    /// Saves the result and goes to the next board, to type the results one after another.
    fn set_result(
        &mut self,
        round: RoundNumber,
        board: BoardNumber,
        result: GameResult,
    ) -> Result<Task<Message>, DatabaseError> {
        if self.change(|tournament| tournament.set_result(round, board, result))? {
            return Ok(self.move_selection(1));
        }
        Ok(Task::none())
    }

    /// Whether the selected player plays the next round, or is still in the tournament.
    fn change_participation(&mut self, command: Command) -> Result<(), DatabaseError> {
        let Some(id) = self
            .selected_participant()
            .map(|participant| participant.id)
        else {
            return Ok(());
        };
        self.change(|tournament| {
            let round = tournament
                .next_round()
                .ok_or(TournamentError::NoRoundsLeft)?;
            match command {
                Command::GiveHalfPointBye => tournament.request_half_point_bye(id, round),
                Command::MarkAbsent => tournament.request_zero_point_bye(id, round),
                Command::MarkPresent => tournament.cancel_requested_bye(id, round),
                Command::WithdrawPlayer => tournament.withdraw(id),
                Command::ReinstatePlayer => tournament.reinstate(id),
                _ => Ok(()),
            }
        })?;
        Ok(())
    }

    /// Adds the player and leaves the form ready for the next one.
    fn register(&mut self, player: &Player) -> Result<Task<Message>, DatabaseError> {
        if !self.change(|tournament| tournament.register(player))? {
            return Ok(Task::none());
        }
        self.selected_player = Some(player.id);
        let name = labels::full_name(&player.last_name, &player.first_name);
        self.open_new_player(tr(
            format!("Se ha añadido a {name}."),
            format!("{name} has been added."),
        ))
    }

    fn open_new_player(&mut self, notice: String) -> Result<Task<Message>, DatabaseError> {
        if let Some(tournament) = &self.tournament {
            let form = PlayerForm::new(
                self.database.next_player_id()?,
                tournament.config().time_control.category,
                self.database.players()?,
                self.rating_list.clone(),
                notice,
            );
            self.form = Some(Form::Player(form));
        }
        Ok(operation::focus(LAST_NAME_INPUT))
    }

    fn open_selected_player(&mut self) -> Result<Task<Message>, DatabaseError> {
        let (Some(tournament), Some(id)) = (&self.tournament, self.selected_player) else {
            return Ok(Task::none());
        };
        if let Some(player) = self.player(id)? {
            let category = tournament.config().time_control.category;
            let form = PlayerForm::edit(
                player,
                category,
                self.database.players()?,
                self.rating_list.clone(),
            );
            self.form = Some(Form::Player(form));
        }
        Ok(operation::focus(LAST_NAME_INPUT))
    }

    fn remove_player(&mut self, id: PlayerId) -> Result<(), DatabaseError> {
        self.change(|tournament| {
            let participant = tournament
                .participants()
                .iter()
                .find(|participant| participant.player_id == id)
                .ok_or(TournamentError::UnknownParticipant)?;
            tournament.unregister(participant.id)
        })?;
        self.selected_player = None;
        Ok(())
    }

    fn shown_listing(&self) -> Option<Listing> {
        let tournament = self.tournament.as_ref()?;
        let listing = match (&self.view, self.shown_round()) {
            (View::Standings(_), _) => export::standings(tournament),
            (View::RatingChanges(_), _) => export::rating_changes(tournament),
            (View::Crosstable(_), _) => export::crosstable(tournament),
            (View::Round(_), Some(round)) => export::round(tournament, round),
            _ => export::players(tournament),
        };
        Some(listing)
    }

    fn export(&mut self, format: ExportFormat, mut file: PathBuf) {
        let (Some(tournament), Some(listing)) = (&self.tournament, self.shown_listing()) else {
            return;
        };
        // Not every system adds the extension. The name can have other dots, as in "Open v1.2"
        let extension = format.extension();
        if file.extension().is_none_or(|current| current != extension) {
            file.as_mut_os_string().push(format!(".{extension}"));
        }
        let result = match format {
            ExportFormat::Excel => {
                export::write_excel(tournament, &file).map_err(|error| error.to_string())
            }
            ExportFormat::Pdf => export::write_pdf(tournament.name(), &listing, &file)
                .map_err(|error| error.to_string()),
            ExportFormat::Trf => {
                std::fs::write(&file, trf::write(tournament)).map_err(|error| error.to_string())
            }
        };
        let is_report =
            format == ExportFormat::Trf && tournament.config().rating == RatingConfig::FideRated;
        let missing = if is_report {
            labels::missing_data(&trf::missing_data(tournament))
        } else {
            String::new()
        };
        self.show(match result {
            Ok(()) => tr(
                format!("Se ha guardado {}. {missing}", file.display()),
                format!("{} has been saved. {missing}", file.display()),
            )
            .trim_end()
            .to_string(),
            Err(error) => tr(
                format!("No se ha podido guardar {} ({error}).", file.display()),
                format!("{} could not be saved ({error}).", file.display()),
            ),
        });
    }

    /// Adds the tournament of the file, with its players, and opens it.
    fn import(&mut self, file: &Path) -> Result<Task<Message>, DatabaseError> {
        let content = match std::fs::read(file) {
            Ok(content) => content,
            Err(error) => {
                self.show(tr(
                    format!("No se ha podido leer {} ({error}).", file.display()),
                    format!("{} could not be read ({error}).", file.display()),
                ));
                return Ok(Task::none());
            }
        };
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let id = self.database.next_tournament_id()?;
        let players = self.database.players()?;
        let next_player = self.database.next_player_id()?;
        let imported = TrfFile::parse(&content, &name, today())
            .and_then(|file| file.into_tournament(id, &players, next_player));
        let ImportedTournament {
            tournament,
            new_players,
        } = match imported {
            Ok(imported) => imported,
            Err(error) => {
                self.show(labels::trf_error(&error));
                return Ok(Task::none());
            }
        };

        self.database.save_import(&tournament, &new_players)?;
        self.tournament = Some(tournament);
        self.selected_player = None;
        if !new_players.is_empty() {
            let players = labels::count(
                new_players.len(),
                tr("jugador nuevo", "new player"),
                tr("jugadores nuevos", "new players"),
            );
            self.show(tr(
                format!(
                    "Se ha importado el torneo con {players}. El archivo no dice el \
                     coeficiente K, así que en su ficha se ha puesto 20."
                ),
                format!(
                    "The tournament has been imported with {players}. The file does not have \
                     the K factor, so it has been set to 20."
                ),
            ));
        }
        Ok(self.show_most_useful())
    }

    /// The list has two million players, so it is read apart to not stop the window.
    fn import_rating_list(&mut self, file: PathBuf) -> Task<Message> {
        self.is_importing_list = true;
        let text = tr(
            "Se está importando la lista de la FIDE. Tarda un poco, pero puedes seguir \
             trabajando.",
            "The FIDE list is being imported. It takes a while, but you can go on working.",
        );
        self.show(text.to_string());
        let rating_list = self.rating_list.clone();
        let import = async move {
            let result = rating_list.import(&file);
            result.map_err(|error| labels::rating_list_error(&error))
        };
        Task::perform(import, Message::RatingListImported)
    }

    /// Puts the new ratings to the saved players, also in the tournaments that are still open
    /// to registrations.
    fn finish_rating_list(&mut self, result: Result<usize, String>) -> Result<(), DatabaseError> {
        self.is_importing_list = false;
        let listed_players = match result {
            Ok(listed_players) => listed_players,
            Err(error) => {
                self.show(error);
                return Ok(());
            }
        };
        let mut updated = Vec::new();
        for mut player in self.database.players()? {
            let listed = player.fide_id.map(|id| self.rating_list.player(id));
            match listed {
                Some(Ok(Some(listed))) => {
                    listed.update(&mut player);
                    updated.push(player);
                }
                Some(Err(error)) => {
                    self.show(labels::rating_list_error(&error));
                    return Ok(());
                }
                Some(Ok(None)) | None => {}
            }
        }
        self.database.update_players(&updated)?;
        let open_tournament = self.tournament.as_ref().map(Tournament::id);
        if let Some(id) = open_tournament {
            self.tournament = self.database.tournament(id)?;
        }
        self.tournaments = self.database.tournaments()?;
        let saved = labels::count(
            updated.len(),
            tr("jugador guardado", "saved player"),
            tr("jugadores guardados", "saved players"),
        );
        self.show(tr(
            format!(
                "La lista tiene {listed_players} jugadores. Se han puesto sus datos a {saved}, \
                 también en los torneos con la inscripción abierta."
            ),
            format!(
                "The list has {listed_players} players. The data of {saved} has been updated, \
                 also in the tournaments with the registration open."
            ),
        ));
        Ok(())
    }

    /// Iced does not move the focus with the Tab key by itself.
    pub fn subscription(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| {
            let keyboard::Event::KeyPressed { key, modifiers, .. } = event else {
                return None;
            };
            let run = |command| Some(Message::Menu(menu::Message::Run(command)));
            let played = |outcome| run(Command::SetResult(GameResult::Played(outcome)));
            match key.as_ref() {
                Key::Named(Named::Tab) if modifiers.shift() => Some(Message::FocusPrevious),
                Key::Named(Named::Tab) => Some(Message::FocusNext),
                Key::Named(Named::Escape) => Some(Message::Escape),
                Key::Named(Named::Insert) => run(Command::AddPlayer),
                Key::Named(Named::Delete) => run(Command::RemovePlayer),
                Key::Named(Named::ArrowUp) => Some(Message::SelectPrevious),
                Key::Named(Named::ArrowDown) => Some(Message::SelectNext),
                Key::Named(Named::PageUp) => run(Command::ShowPreviousRound),
                Key::Named(Named::PageDown) => run(Command::ShowNextRound),
                Key::Named(Named::F1) => run(Command::ShowManual),
                Key::Named(Named::F2) => run(Command::ShowPlayers),
                Key::Named(Named::F3) => run(Command::ShowRound),
                Key::Named(Named::F4) if !modifiers.alt() => run(Command::ShowStandings),
                Key::Named(Named::F5) => run(Command::ShowRatingChanges),
                Key::Named(Named::F6) => run(Command::ShowCrosstable),
                Key::Character("1") => played(GameOutcome::WhiteWin),
                Key::Character("5") => played(GameOutcome::Draw),
                Key::Character("0") => played(GameOutcome::BlackWin),
                Key::Character("n") if modifiers.command() => run(Command::NewTournament),
                _ => None,
            }
        })
    }
}

/// View
impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let content = match &self.tournament {
            Some(tournament) => self.view_tournament(tournament),
            None => tournament_list::view(&self.tournaments, self.selected_tournament)
                .map(Message::TournamentList),
        };
        let menu = self
            .open_menu
            .map(|menu| menu::view_open(menu, |command| self.is_enabled(command)))
            .map(|menu| menu.map(Message::Menu));
        let window = column![
            menu::view_bar(self.open_menu).map(Message::Menu),
            stack![container(content).padding(6).width(Fill).height(Fill), menu],
        ];

        let form = match (&self.form, &self.tournament) {
            (Some(Form::Tournament(form)), _) => Some(form.view().map(Message::TournamentForm)),
            (Some(Form::Player(form)), Some(tournament)) => {
                Some(form.view(tournament).map(Message::PlayerForm))
            }
            (Some(Form::Report(form)), _) => Some(form.view().map(Message::ReportForm)),
            (Some(Form::Swap(form)), _) => Some(form.view().map(Message::SwapForm)),
            (Some(Form::Manual(chapter)), _) => Some(manual::view(*chapter).map(Message::Manual)),
            (Some(Form::Start), _) => {
                let is_round_robin = self.is_round_robin();
                Some(start_form::view(is_round_robin).map(Message::StartForm))
            }
            _ => None,
        };
        stack![window, form, self.notice.as_ref().map(view_notice)].into()
    }

    fn view_tournament<'a>(&'a self, tournament: &'a Tournament) -> Element<'a, Message> {
        match (&self.view, self.shown_round()) {
            (View::Standings(rows), _) => standings_table::view(tournament, rows),
            (View::RatingChanges(listing), _) => {
                listing::view(listing, labels::initial_rating_note())
            }
            (View::Crosstable(listing), _) => listing::view(listing, labels::crosstable_note()),
            (View::Round(_), Some(round)) => {
                round::view(tournament, round, self.selected_board).map(Message::Round)
            }
            _ => participants::view(tournament, self.selected_player).map(Message::Participants),
        }
    }
}

/// If the command about the next round or the withdrawal makes sense for the participant.
fn can_change(tournament: &Tournament, participant: &Participant, command: Command) -> bool {
    let is_about_byes = matches!(
        command,
        Command::GiveHalfPointBye | Command::MarkAbsent | Command::MarkPresent
    );
    if is_about_byes && tournament.config().pairing_system.is_round_robin() {
        return false;
    }
    let is_active = participant.status == ParticipantStatus::Active;
    let requested = tournament
        .next_round()
        .map(|round| tournament.requested_bye(participant.id, round));
    let is_in_progress = tournament.status() == TournamentStatus::InProgress;
    match command {
        Command::GiveHalfPointBye => {
            is_active && requested.is_some_and(|kind| kind != Some(ByeKind::HalfPoint))
        }
        Command::MarkAbsent => {
            is_active && requested.is_some_and(|kind| kind != Some(ByeKind::ZeroPoint))
        }
        Command::MarkPresent => is_active && requested.flatten().is_some(),
        Command::WithdrawPlayer => is_in_progress && is_active && requested.is_some(),
        Command::ReinstatePlayer => is_in_progress && !is_active && requested.is_some(),
        _ => false,
    }
}

/// Selects the item that is `step` places after the selected one, or the first one if there is
/// none. Returns its position.
fn select_neighbor<T: Copy + PartialEq>(
    selected: &mut Option<T>,
    items: Vec<T>,
    step: isize,
) -> Option<usize> {
    let current = items.iter().position(|&item| Some(item) == *selected);
    let last = items.len().checked_sub(1)?;
    let position = match current {
        Some(position) => position.saturating_add_signed(step).min(last),
        None => 0,
    };
    *selected = Some(items[position]);
    Some(position)
}

/// Opens the dialog of the system to choose where to save.
fn choose_file(format: ExportFormat, name: &str) -> Task<Message> {
    let (title, kind) = match format {
        ExportFormat::Excel => (
            tr("Exportar a Excel", "Export to Excel"),
            tr("Libro de Excel", "Excel workbook"),
        ),
        ExportFormat::Pdf => (
            tr("Exportar a PDF", "Export to PDF"),
            tr("Documento PDF", "PDF document"),
        ),
        ExportFormat::Trf => (
            tr("Exportar a TRF", "Export to TRF"),
            tr("Torneo en formato FIDE", "Tournament in the FIDE format"),
        ),
    };
    let extension = format.extension();
    // These characters are not valid in the name of a file on Windows
    let name = name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(kind, &[extension])
        .set_file_name(format!("{name}.{extension}"))
        .save_file();
    Task::perform(dialog, move |file| {
        Message::ExportFileChosen(format, file.map(|file| file.path().to_path_buf()))
    })
}

fn choose_file_to_open(
    title: &str,
    kind: &str,
    extensions: &[&str],
    message: fn(Option<PathBuf>) -> Message,
) -> Task<Message> {
    let dialog = rfd::AsyncFileDialog::new()
        .set_title(title)
        .add_filter(kind, extensions)
        .add_filter(tr("Todos los archivos", "All the files"), &["*"])
        .pick_file();
    Task::perform(dialog, move |file| {
        message(file.map(|file| file.path().to_path_buf()))
    })
}

/// Drawing of lots. The standard library starts each hasher with random keys.
fn draw_color() -> Color {
    if random_number().is_multiple_of(2) {
        Color::White
    } else {
        Color::Black
    }
}

/// The standard library makes a different random hasher each time.
fn random_number() -> u64 {
    RandomState::new().build_hasher().finish()
}

fn view_notice(notice: &Notice) -> Element<'_, Message> {
    let accept = push_button(tr("Aceptar", "OK")).on_press(Message::NoticeAccepted);
    let cancel = notice
        .question
        .map(|_| push_button(tr("Cancelar", "Cancel")).on_press(Message::NoticeCancelled));
    dialog(
        "Pallas",
        420.0,
        text(&notice.text),
        row![accept, cancel].spacing(6),
    )
}

fn today() -> Date {
    let now = jiff::ZonedDateTime::now();
    Date::new(now.year() as u32, now.month() as u8, now.day() as u8)
        .expect("the date of the system exists")
}
