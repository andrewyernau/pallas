//! Dialog to create a tournament or to change its settings while the registration is open.

use iced::widget::{button, column, container, row, text};
use iced::{Element, Fill};

use super::components::{Choice, check, choice_list, dialog, field, input, push_button, scroll};
use super::{labels, theme};
use crate::common::date::Date;
use crate::language::tr;
use crate::model::tie_breaks::{Cut, Forfeits, TieBreak};
use crate::model::tournaments::{
    AccelerationSystem, ByePolicy, GameCategory, Location, PairingSystem, RatingConfig,
    ScoringSystem, TimeControl, Tournament, TournamentConfig,
};

/// Three points for a win and one for a draw, counted in half points
const FOOTBALL_SCORING: ScoringSystem = ScoringSystem {
    win: 6,
    draw: 2,
    loss: 0,
};

const USUAL_ROUNDS: &str = "7";
const USUAL_BYES: &str = "1";

pub const NAME_INPUT: &str = "tournament-name";

/// The inputs keep the text as it was typed. It is checked when the form is sent.
pub struct TournamentForm {
    is_new: bool,
    /// Kept to preserve the parts of the address that the form does not show
    location: Location,

    name: String,
    city: String,
    place: String,
    start_date: String,
    end_date: String,

    category: GameCategory,
    base_minutes: String,
    increment_seconds: String,
    is_fide_rated: bool,

    system: PairingSystem,
    /// Not used in a round robin, where they depend on the participants
    rounds: String,
    scoring: ScoringSystem,
    is_accelerated: bool,
    half_point_byes: String,
    tie_breaks: Vec<TieBreak>,
    /// Position in the list of the one that the buttons change
    selected_tie_break: Option<usize>,

    errors: Vec<(Input, &'static str)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Name,
    City,
    Place,
    StartDate,
    EndDate,
    BaseMinutes,
    IncrementSeconds,
    Rounds,
    HalfPointByes,
    /// It is not typed, but it can have an error
    Scoring,
}

#[derive(Debug, Clone)]
pub enum Message {
    Typed(Input, String),
    CategoryChosen(GameCategory),
    FideRatedToggled(bool),
    SystemChosen(PairingSystem),
    ScoringChosen(ScoringSystem),
    AccelerationToggled(bool),
    TieBreakAdded(TieBreak),
    TieBreakSelected(usize),
    TieBreakRaised,
    TieBreakRemoved,
    Submit,
    Cancel,
}

pub enum Action {
    None,
    Cancel,
    Submit(Box<TournamentDetails>),
}

/// The content of a form without errors.
pub struct TournamentDetails {
    pub is_new: bool,
    pub name: String,
    pub location: Location,
    pub start_date: Date,
    pub end_date: Date,
    pub config: TournamentConfig,
}

impl TournamentForm {
    pub fn new(today: Date) -> Self {
        TournamentForm {
            is_new: true,
            location: Location::default(),
            name: String::new(),
            city: String::new(),
            place: String::new(),
            start_date: labels::date(today),
            end_date: labels::date(today),
            category: GameCategory::Standard,
            base_minutes: "90".to_string(),
            increment_seconds: "30".to_string(),
            is_fide_rated: false,
            system: PairingSystem::FideDutch,
            rounds: USUAL_ROUNDS.to_string(),
            scoring: ScoringSystem::CLASSIC,
            is_accelerated: false,
            half_point_byes: USUAL_BYES.to_string(),
            tie_breaks: usual_tie_breaks(PairingSystem::FideDutch),
            selected_tie_break: None,
            errors: Vec::new(),
        }
    }

    pub fn edit(tournament: &Tournament) -> Self {
        let config = tournament.config();
        TournamentForm {
            is_new: false,
            location: tournament.location().clone(),
            name: tournament.name().to_string(),
            city: tournament.location().city.clone(),
            place: tournament.location().place.clone(),
            start_date: labels::date(tournament.start_date()),
            end_date: labels::date(tournament.end_date()),
            category: config.time_control.category,
            base_minutes: config.time_control.base_minutes.to_string(),
            increment_seconds: config.time_control.increment_seconds.to_string(),
            is_fide_rated: config.rating == RatingConfig::FideRated,
            system: config.pairing_system,
            rounds: if config.pairing_system.is_round_robin() {
                USUAL_ROUNDS.to_string()
            } else {
                config.number_of_rounds.to_string()
            },
            scoring: config.scoring,
            is_accelerated: config.acceleration.is_some(),
            half_point_byes: config.bye_policy.max_requested_byes.to_string(),
            tie_breaks: config.tie_breaks.clone(),
            selected_tie_break: None,
            errors: Vec::new(),
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Typed(input, value) => {
                self.errors.retain(|(with_error, _)| *with_error != input);
                if let Some(text) = self.text_of(input) {
                    *text = value;
                }
            }
            Message::CategoryChosen(category) => {
                self.category = category;
                let (minutes, seconds) = match category {
                    GameCategory::Standard => ("90", "30"),
                    GameCategory::Rapid => ("15", "10"),
                    GameCategory::Blitz => ("3", "2"),
                };
                self.base_minutes = minutes.to_string();
                self.increment_seconds = seconds.to_string();
            }
            Message::FideRatedToggled(is_rated) => self.is_fide_rated = is_rated,
            Message::SystemChosen(system) => {
                if system.is_round_robin() != self.system.is_round_robin() {
                    self.tie_breaks = usual_tie_breaks(system);
                    self.selected_tie_break = None;
                }
                if system.is_round_robin() {
                    // Their inputs are hidden, so nobody could correct them
                    self.rounds = USUAL_ROUNDS.to_string();
                    self.half_point_byes = USUAL_BYES.to_string();
                }
                self.system = system;
                self.errors.clear();
            }
            Message::ScoringChosen(scoring) => {
                self.scoring = scoring;
                self.errors.retain(|(input, _)| *input != Input::Scoring);
            }
            Message::AccelerationToggled(is_accelerated) => {
                self.is_accelerated = is_accelerated;
                self.errors.retain(|(input, _)| *input != Input::Scoring);
            }
            Message::TieBreakAdded(tie_break) => self.tie_breaks.push(tie_break),
            Message::TieBreakSelected(position) => self.selected_tie_break = Some(position),
            Message::TieBreakRaised => {
                if let Some(position) = self.selected_tie_break.filter(|&position| position > 0) {
                    self.tie_breaks.swap(position - 1, position);
                    self.selected_tie_break = Some(position - 1);
                }
            }
            Message::TieBreakRemoved => {
                if let Some(position) = self.selected_tie_break.take() {
                    self.tie_breaks.remove(position);
                }
            }
            Message::Cancel => return Action::Cancel,
            Message::Submit => match self.read() {
                Ok(details) => return Action::Submit(Box::new(details)),
                Err(errors) => self.errors = errors,
            },
        }
        Action::None
    }

    fn text_of(&mut self, input: Input) -> Option<&mut String> {
        match input {
            Input::Name => Some(&mut self.name),
            Input::City => Some(&mut self.city),
            Input::Place => Some(&mut self.place),
            Input::StartDate => Some(&mut self.start_date),
            Input::EndDate => Some(&mut self.end_date),
            Input::BaseMinutes => Some(&mut self.base_minutes),
            Input::IncrementSeconds => Some(&mut self.increment_seconds),
            Input::Rounds => Some(&mut self.rounds),
            Input::HalfPointByes => Some(&mut self.half_point_byes),
            Input::Scoring => None,
        }
    }

    /// Checks every input and returns all the errors at once.
    fn read(&self) -> Result<TournamentDetails, Vec<(Input, &'static str)>> {
        let mut errors = Vec::new();

        let name = self.name.trim().to_string();
        if name.is_empty() {
            errors.push((
                Input::Name,
                tr(
                    "Escribe el nombre del torneo.",
                    "Write the name of the tournament.",
                ),
            ));
        }

        let date_error = tr(
            "Escribe la fecha como 31/12/2026.",
            "Write the date like 31/12/2026.",
        );
        let start_date = labels::read_date(&self.start_date);
        let end_date = labels::read_date(&self.end_date);
        if start_date.is_none() {
            errors.push((Input::StartDate, date_error));
        }
        if end_date.is_none() {
            errors.push((Input::EndDate, date_error));
        }
        if let (Some(start), Some(end)) = (start_date, end_date)
            && end < start
        {
            errors.push((
                Input::EndDate,
                tr("Termina antes de empezar.", "It ends before it starts."),
            ));
        }

        let rounds = parse_in_range(&self.rounds, 1, 30);
        if rounds.is_none() {
            errors.push((
                Input::Rounds,
                tr(
                    "Escribe un número del 1 al 30.",
                    "Write a number from 1 to 30.",
                ),
            ));
        }
        let base_minutes = parse_in_range(&self.base_minutes, 1, 600);
        if base_minutes.is_none() {
            errors.push((
                Input::BaseMinutes,
                tr(
                    "Escribe un número del 1 al 600.",
                    "Write a number from 1 to 600.",
                ),
            ));
        }
        let increment_seconds = parse_in_range(&self.increment_seconds, 0, 180);
        if increment_seconds.is_none() {
            errors.push((
                Input::IncrementSeconds,
                tr(
                    "Escribe un número del 0 al 180.",
                    "Write a number from 0 to 180.",
                ),
            ));
        }
        let half_point_byes = parse_in_range(&self.half_point_byes, 0, 30);
        if half_point_byes.is_none() {
            errors.push((
                Input::HalfPointByes,
                tr(
                    "Escribe un número del 0 al 30.",
                    "Write a number from 0 to 30.",
                ),
            ));
        }
        let is_accelerated = self.is_accelerated && !self.system.is_round_robin();
        if is_accelerated && self.scoring != ScoringSystem::CLASSIC {
            errors.push((
                Input::Scoring,
                tr(
                    "La aceleración Baku necesita la puntuación clásica.",
                    "The Baku acceleration needs the classic scoring.",
                ),
            ));
        }

        let (
            Some(start_date),
            Some(end_date),
            Some(rounds),
            Some(base_minutes),
            Some(increment_seconds),
            Some(half_point_byes),
            true,
        ) = (
            start_date,
            end_date,
            rounds,
            base_minutes,
            increment_seconds,
            half_point_byes,
            errors.is_empty(),
        )
        else {
            return Err(errors);
        };

        let mut location = self.location.clone();
        location.city = self.city.trim().to_string();
        location.place = self.place.trim().to_string();
        Ok(TournamentDetails {
            is_new: self.is_new,
            name,
            location,
            start_date,
            end_date,
            config: TournamentConfig {
                number_of_rounds: rounds as u8,
                pairing_system: self.system,
                scoring: self.scoring,
                tie_breaks: self.tie_breaks.clone(),
                rating: if self.is_fide_rated {
                    RatingConfig::FideRated
                } else {
                    RatingConfig::NotRated
                },
                bye_policy: ByePolicy {
                    pairing_allocated: self.scoring.win,
                    half_point: self.scoring.draw,
                    max_requested_byes: half_point_byes as u8,
                },
                time_control: TimeControl {
                    category: self.category,
                    base_minutes,
                    increment_seconds,
                },
                acceleration: is_accelerated.then_some(AccelerationSystem::Baku),
            },
        })
    }
}

fn usual_tie_breaks(system: PairingSystem) -> Vec<TieBreak> {
    if system.is_round_robin() {
        return vec![
            TieBreak::DirectEncounter(Forfeits::AsUnplayed),
            TieBreak::NumberOfWins,
            TieBreak::SonnebornBerger(Cut::None, Forfeits::AsUnplayed),
            TieBreak::Koya(0),
        ];
    }
    vec![
        TieBreak::Buchholz(Cut::Lowest, Forfeits::AsUnplayed),
        TieBreak::Buchholz(Cut::None, Forfeits::AsUnplayed),
        TieBreak::DirectEncounter(Forfeits::AsUnplayed),
        TieBreak::NumberOfWins,
    ]
}

fn parse_in_range(text: &str, lowest: u16, highest: u16) -> Option<u16> {
    text.trim()
        .parse()
        .ok()
        .filter(|number| (lowest..=highest).contains(number))
}

/// View
impl TournamentForm {
    pub fn view(&self) -> Element<'_, Message> {
        let general = column![
            self.typed(tr("Nombre", "Name"), NAME_INPUT, Input::Name, &self.name),
            self.typed(
                tr("Ciudad", "City"),
                "tournament-city",
                Input::City,
                &self.city
            ),
            self.typed(
                tr("Local de juego", "Venue"),
                "tournament-place",
                Input::Place,
                &self.place
            ),
            self.typed(
                tr("Empieza", "Starts"),
                "tournament-start",
                Input::StartDate,
                &self.start_date
            ),
            self.typed(
                tr("Termina", "Ends"),
                "tournament-end",
                Input::EndDate,
                &self.end_date
            ),
            field(tr("Ritmo", "Time control"), self.view_categories(), None),
            self.typed(
                tr("Minutos por jugador", "Minutes per player"),
                "tournament-minutes",
                Input::BaseMinutes,
                &self.base_minutes
            ),
            self.typed(
                tr("Segundos por jugada", "Seconds per move"),
                "tournament-increment",
                Input::IncrementSeconds,
                &self.increment_seconds
            ),
        ]
        .spacing(6);
        // The tables decide the rounds of a round robin, and everybody plays all of them
        let is_swiss = !self.system.is_round_robin();
        let rounds = is_swiss.then(|| {
            self.typed(
                tr("Rondas", "Rounds"),
                "tournament-rounds",
                Input::Rounds,
                &self.rounds,
            )
        });
        let byes = is_swiss.then(|| {
            self.typed(
                tr("Byes por jugador", "Byes per player"),
                "tournament-byes",
                Input::HalfPointByes,
                &self.half_point_byes,
            )
        });
        let acceleration = is_swiss.then(|| {
            check(
                tr("Aceleración Baku", "Baku acceleration"),
                self.is_accelerated,
                Message::AccelerationToggled,
            )
        });
        let system = column![
            field(tr("Sistema", "System"), self.view_systems(), None),
            rounds,
            field(
                tr("Puntuación", "Scoring"),
                self.view_scorings(),
                self.error(Input::Scoring)
            ),
            byes,
            // Below the label, because the names are long
            text(tr("Desempates", "Tie-breaks")),
            self.view_tie_breaks(),
            acceleration,
            check(
                tr("Válido para Elo FIDE", "FIDE rated"),
                self.is_fide_rated,
                Message::FideRatedToggled
            ),
        ]
        .spacing(6);
        let content = row![general, system].spacing(20);

        let title = if self.is_new {
            tr("Nuevo torneo", "New tournament")
        } else {
            tr("Datos del torneo", "Tournament details")
        };
        let buttons = row![
            push_button(tr("Aceptar", "OK")).on_press(Message::Submit),
            push_button(tr("Cancelar", "Cancel")).on_press(Message::Cancel),
        ]
        .spacing(6);
        dialog(title, 780.0, content, buttons)
    }

    fn view_categories(&self) -> Element<'_, Message> {
        let categories = [
            GameCategory::Standard,
            GameCategory::Rapid,
            GameCategory::Blitz,
        ]
        .map(|category| Choice::new(category, labels::category(category)))
        .to_vec();
        choice_list(categories, Some(&self.category), Message::CategoryChosen)
            .width(Fill)
            .into()
    }

    fn view_systems(&self) -> Element<'_, Message> {
        let systems = vec![
            Choice::new(
                PairingSystem::FideDutch,
                tr("Suizo FIDE (holandés)", "FIDE Swiss (Dutch)"),
            ),
            Choice::new(
                PairingSystem::RoundRobin,
                tr("Liga a una vuelta", "Round robin"),
            ),
            Choice::new(
                PairingSystem::DoubleRoundRobin,
                tr("Liga a doble vuelta", "Double round robin"),
            ),
        ];
        choice_list(systems, Some(&self.system), Message::SystemChosen)
            .width(Fill)
            .into()
    }

    fn view_scorings(&self) -> Element<'_, Message> {
        let scorings = vec![
            Choice::new(ScoringSystem::CLASSIC, tr("1, ½ y 0", "1, ½ and 0")),
            Choice::new(FOOTBALL_SCORING, tr("3, 1 y 0", "3, 1 and 0")),
        ];
        choice_list(scorings, Some(&self.scoring), Message::ScoringChosen)
            .width(Fill)
            .into()
    }

    /// The list in order of application, with the controls that change it below.
    fn view_tie_breaks(&self) -> Element<'_, Message> {
        let mut list = column![];
        for (position, &tie_break) in self.tie_breaks.iter().enumerate() {
            let is_selected = self.selected_tie_break == Some(position);
            let name = format!("{}. {}", position + 1, labels::tie_break(tie_break));
            list = list.push(
                button(text(name))
                    .width(Fill)
                    .padding([2, 6])
                    .style(theme::menu_item(is_selected))
                    .on_press(Message::TieBreakSelected(position)),
            );
        }
        let list = container(scroll(list))
            .width(Fill)
            .height(96)
            .padding(1)
            .style(theme::list);

        let can_raise = self.selected_tie_break.is_some_and(|position| position > 0);
        let can_remove = self.selected_tie_break.is_some();
        let buttons = row![
            push_button(tr("Subir", "Move up"))
                .on_press_maybe(can_raise.then_some(Message::TieBreakRaised)),
            push_button(tr("Quitar", "Remove"))
                .on_press_maybe(can_remove.then_some(Message::TieBreakRemoved)),
        ]
        .spacing(6);

        let available: Vec<Choice<TieBreak>> = TieBreak::all()
            .into_iter()
            .filter(|tie_break| !self.tie_breaks.contains(tie_break))
            .filter(|t| !self.system.is_round_robin() || t.is_valid_in_round_robin())
            .map(|tie_break| Choice::new(tie_break, labels::tie_break(tie_break)))
            .collect();
        // Nothing is ever selected, choosing one adds it to the list above
        let add = choice_list(available, None, Message::TieBreakAdded)
            .placeholder(tr("Añadir desempate", "Add a tie-break"))
            .width(Fill);
        column![list, buttons, add].spacing(6).into()
    }

    fn error(&self, input: Input) -> Option<&'static str> {
        self.errors
            .iter()
            .find(|(with_error, _)| *with_error == input)
            .map(|(_, text)| *text)
    }

    fn typed<'a>(
        &'a self,
        label: &'a str,
        id: &'static str,
        which: Input,
        value: &str,
    ) -> Element<'a, Message> {
        let control =
            input(id, value, move |text| Message::Typed(which, text)).on_submit(Message::Submit);
        field(label, control, self.error(which))
    }
}
