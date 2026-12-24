//! Dialog to add a player to the tournament or to correct their data.

use iced::Element;
use iced::Fill;
use iced::widget::{button, column, container, row, text};

use super::components::{Choice, choice_list, dialog, field, input, push_button};
use super::{labels, theme};
use crate::database::{ListedPlayer, RatingList};
use crate::language::tr;
use crate::model::players::{ListedRating, Player, PlayerId, Rating, Sex, Title};
use crate::model::tournaments::{GameCategory, Tournament, TournamentStatus};

pub const LAST_NAME_INPUT: &str = "player-last-name";

/// Known players offered while the last name is typed
const MAXIMUM_SUGGESTIONS: usize = 3;

/// The most common one, for players below 2400 with at least 30 games
const DEFAULT_K_FACTOR: u8 = 20;

/// The inputs keep the text as it was typed. It is checked when the form is sent.
pub struct PlayerForm {
    /// The player before the changes. It is blank for a new one.
    player: Player,
    is_new: bool,
    /// Rating shown in the form
    category: GameCategory,
    /// Everybody in the database, to offer them without typing their data again
    known_players: Vec<Player>,
    rating_list: RatingList,
    /// Players of the FIDE list that match what is typed
    listed_players: Vec<ListedPlayer>,

    last_name: String,
    first_name: String,
    rating: String,
    k_factor: u8,
    title: Option<Title>,
    federation: String,
    fide_id: String,
    sex: Option<Sex>,
    birth: String,

    errors: Vec<(Input, String)>,
    /// Who has just been added
    notice: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    LastName,
    FirstName,
    Rating,
    Federation,
    FideId,
    Birth,
}

#[derive(Debug, Clone)]
pub enum Message {
    Typed(Input, String),
    KFactorChosen(u8),
    TitleChosen(Option<Title>),
    SexChosen(Option<Sex>),
    AddKnown(PlayerId),
    /// Copy the data of the FIDE list to the form
    Fill(Box<ListedPlayer>),
    Submit,
    Cancel,
}

pub enum Action {
    None,
    Cancel,
    /// Save this new player and add them to the tournament
    Add(Box<Player>),
    AddKnown(PlayerId),
    /// Save the changes of a player that is already in the tournament
    Save(Box<Player>),
}

impl PlayerForm {
    pub fn new(
        id: PlayerId,
        category: GameCategory,
        known_players: Vec<Player>,
        rating_list: RatingList,
        notice: String,
    ) -> Self {
        let blank = Player {
            id,
            first_name: String::new(),
            last_name: String::new(),
            national_id: None,
            sex: None,
            birth: None,
            fide_id: None,
            federation: None,
            title: None,
            standard_rating: None,
            rapid_rating: None,
            blitz_rating: None,
        };
        PlayerForm {
            is_new: true,
            notice,
            ..Self::edit(blank, category, known_players, rating_list)
        }
    }

    pub fn edit(
        player: Player,
        category: GameCategory,
        known_players: Vec<Player>,
        rating_list: RatingList,
    ) -> Self {
        let listed = player.listed_rating(category);
        PlayerForm {
            is_new: false,
            category,
            known_players,
            rating_list,
            listed_players: Vec::new(),
            last_name: player.last_name.clone(),
            first_name: player.first_name.clone(),
            rating: listed.map_or(String::new(), |listed| listed.rating.0.to_string()),
            k_factor: listed.map_or(DEFAULT_K_FACTOR, |listed| listed.k_factor),
            title: player.title,
            federation: player.federation.clone().unwrap_or_default(),
            fide_id: player.fide_id.map_or(String::new(), |id| id.to_string()),
            sex: player.sex,
            birth: player.birth.map_or(String::new(), labels::birth),
            errors: Vec::new(),
            notice: String::new(),
            player,
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Typed(input, value) => {
                self.errors.retain(|(with_error, _)| *with_error != input);
                match input {
                    Input::LastName => self.last_name = value,
                    Input::FirstName => self.first_name = value,
                    Input::Rating => self.rating = value,
                    Input::Federation => self.federation = value.to_uppercase(),
                    Input::FideId => self.fide_id = value,
                    Input::Birth => self.birth = value,
                }
                match input {
                    Input::LastName | Input::FirstName => self.search_by_name(),
                    Input::FideId => self.search_by_fide_id(),
                    Input::Rating | Input::Federation | Input::Birth => {}
                }
            }
            Message::KFactorChosen(k_factor) => self.k_factor = k_factor,
            Message::TitleChosen(title) => self.title = title,
            Message::SexChosen(sex) => self.sex = sex,
            Message::Fill(listed) => self.fill(&listed),
            Message::AddKnown(id) => return Action::AddKnown(id),
            Message::Cancel => return Action::Cancel,
            Message::Submit => match self.read() {
                Ok(player) if self.is_new => return Action::Add(Box::new(player)),
                Ok(player) => return Action::Save(Box::new(player)),
                Err(errors) => self.errors = errors,
            },
        }
        Action::None
    }

    /// Without a list, or if it cannot be read, the data is typed as always.
    fn search_by_name(&mut self) {
        if self.last_name.trim().chars().count() < 2 {
            self.listed_players.clear();
            return;
        }
        // Some more, because the ones that are already saved are not offered again
        let limit = 2 * MAXIMUM_SUGGESTIONS;
        let found = self
            .rating_list
            .search(&self.last_name, &self.first_name, limit);
        self.offer(found.unwrap_or_default());
    }

    fn search_by_fide_id(&mut self) {
        let fide_id = self.fide_id.trim().parse().ok();
        let found = fide_id.and_then(|id| self.rating_list.player(id).ok()?);
        self.offer(found.into_iter().collect());
    }

    fn offer(&mut self, mut found: Vec<ListedPlayer>) {
        found.retain(|listed| {
            let mut others = self.known_players.iter();
            !others.any(|known| known.id != self.player.id && known.fide_id == Some(listed.fide_id))
        });
        found.truncate(MAXIMUM_SUGGESTIONS);
        self.listed_players = found;
    }

    fn fill(&mut self, listed: &ListedPlayer) {
        listed.update(&mut self.player);
        let rating = self.player.listed_rating(self.category);
        self.last_name = listed.last_name.clone();
        self.first_name = listed.first_name.clone();
        self.rating = rating.map_or(String::new(), |listed| listed.rating.0.to_string());
        self.k_factor = rating.map_or(DEFAULT_K_FACTOR, |listed| listed.k_factor);
        self.title = listed.title;
        self.federation = listed.federation.clone();
        self.fide_id = listed.fide_id.to_string();
        self.sex = self.player.sex;
        self.birth = self.player.birth.map_or(String::new(), labels::birth);
        self.listed_players.clear();
        self.errors.clear();
    }

    /// Checks every input and returns all the errors at once.
    fn read(&self) -> Result<Player, Vec<(Input, String)>> {
        let mut errors = Vec::new();
        let last_name = self.last_name.trim().to_string();
        if last_name.is_empty() {
            errors.push((
                Input::LastName,
                tr("Escribe los apellidos.", "Write the last name.").to_string(),
            ));
        }

        let rating: Option<u16> = self.rating.trim().parse().ok();
        let is_unrated = self.rating.trim().is_empty();
        if !is_unrated && !rating.is_some_and(|rating| (100..=3500).contains(&rating)) {
            let error = tr(
                "Escribe un Elo entre 100 y 3500, o déjalo vacío.",
                "Write a rating between 100 and 3500, or leave it empty.",
            );
            errors.push((Input::Rating, error.to_string()));
        }

        let federation = self.federation.trim().to_string();
        if !federation.is_empty() && !labels::is_federation(&federation) {
            errors.push((
                Input::Federation,
                tr(
                    "Son tres letras, como ESP.",
                    "It has three letters, like ENG.",
                )
                .to_string(),
            ));
        }

        let fide_id: Option<u32> = self.fide_id.trim().parse().ok().filter(|&id| id > 0);
        if !self.fide_id.trim().is_empty() && fide_id.is_none() {
            errors.push((
                Input::FideId,
                tr(
                    "El ID FIDE solo tiene números.",
                    "The FIDE ID only has digits.",
                )
                .to_string(),
            ));
        }
        let birth = labels::read_birth(&self.birth);
        if !self.birth.trim().is_empty() && birth.is_none() {
            let error = tr(
                "Escribe la fecha como 31/12/1990, o solo el año.",
                "Write the date like 31/12/1990, or only the year.",
            );
            errors.push((Input::Birth, error.to_string()));
        }
        let owner = self.known_players.iter().find(|known| {
            fide_id.is_some() && known.fide_id == fide_id && known.id != self.player.id
        });
        if let Some(owner) = owner {
            let name = labels::full_name(&owner.last_name, &owner.first_name);
            errors.push((
                Input::FideId,
                tr(
                    format!("Ese ID ya es de {name}."),
                    format!("That ID already belongs to {name}."),
                ),
            ));
        }

        if !errors.is_empty() {
            return Err(errors);
        }
        // What the form does not show stays as it was
        let mut player = self.player.clone();
        player.last_name = last_name;
        player.first_name = self.first_name.trim().to_string();
        player.fide_id = fide_id;
        player.federation = (!federation.is_empty()).then_some(federation);
        player.title = self.title;
        player.sex = self.sex;
        player.birth = birth;
        let listed = rating.map(|rating| ListedRating {
            rating: Rating(rating),
            k_factor: self.k_factor,
        });
        player.set_listed_rating(self.category, listed);
        Ok(player)
    }

    /// Known players whose last name starts with the typed text and are not in the tournament.
    fn suggestions(&self, tournament: &Tournament) -> Vec<&Player> {
        let typed = self.last_name.trim().to_lowercase();
        if !self.is_new || typed.chars().count() < 2 {
            return Vec::new();
        }
        let is_registered = |id| tournament.participants().iter().any(|p| p.player_id == id);
        self.known_players
            .iter()
            .filter(|player| player.last_name.to_lowercase().starts_with(&typed))
            .filter(|player| !is_registered(player.id))
            .take(MAXIMUM_SUGGESTIONS)
            .collect()
    }
}

/// View
impl PlayerForm {
    pub fn view(&self, tournament: &Tournament) -> Element<'_, Message> {
        let rating_label = match self.category {
            GameCategory::Standard => tr("Elo clásico", "Standard rating"),
            GameCategory::Rapid => tr("Elo rápido", "Rapid rating"),
            GameCategory::Blitz => tr("Elo relámpago", "Blitz rating"),
        };
        let k_factors = [40, 20, 10].map(|k| Choice::new(k, k.to_string())).to_vec();
        let has_started = tournament.status() != TournamentStatus::Draft;
        let sexes = vec![
            Choice::new(None, tr("Sin indicar", "Not given")),
            Choice::new(Some(Sex::Male), tr("Hombre", "Male")),
            Choice::new(Some(Sex::Female), tr("Mujer", "Female")),
        ];
        let mut titles = vec![Choice::new(None, tr("Sin título", "No title"))];
        titles.extend(Title::ALL.map(|title| Choice::new(Some(title), title.abbreviation())));

        let content = column![
            self.typed(
                tr("Apellidos", "Last name"),
                LAST_NAME_INPUT,
                Input::LastName,
                &self.last_name
            ),
            self.view_suggestions(tournament),
            self.typed(
                tr("Nombre", "First name"),
                "player-first-name",
                Input::FirstName,
                &self.first_name
            ),
            self.view_listed_players(),
            self.typed(rating_label, "player-rating", Input::Rating, &self.rating),
            self.view_standard_rating_note(),
            field(
                "K",
                choice_list(k_factors, Some(&self.k_factor), Message::KFactorChosen).width(110),
                None
            ),
            field(
                tr("Título", "Title"),
                choice_list(titles, Some(&self.title), Message::TitleChosen).width(110),
                None
            ),
            self.typed(
                tr("Federación", "Federation"),
                "player-federation",
                Input::Federation,
                &self.federation
            ),
            self.typed(
                tr("ID FIDE", "FIDE ID"),
                "player-fide-id",
                Input::FideId,
                &self.fide_id
            ),
            field(
                tr("Sexo", "Sex"),
                choice_list(sexes, Some(&self.sex), Message::SexChosen).width(110),
                None
            ),
            self.typed(
                tr("Nacimiento", "Birth"),
                "player-birth",
                Input::Birth,
                &self.birth
            ),
            text(if has_started && !self.is_new {
                tr(
                    "En este torneo ya no cambian el Elo ni el título.",
                    "The rating and the title no longer change here.",
                )
            } else {
                &self.notice
            }),
        ]
        .spacing(6);

        let (title, accept, cancel) = if self.is_new {
            (
                tr("Añadir jugador", "Add player"),
                tr("Añadir", "Add"),
                tr("Cerrar", "Close"),
            )
        } else {
            (
                tr("Modificar jugador", "Edit player"),
                tr("Aceptar", "OK"),
                tr("Cancelar", "Cancel"),
            )
        };
        let buttons = row![
            push_button(accept).on_press(Message::Submit),
            push_button(cancel).on_press(Message::Cancel),
        ]
        .spacing(6);
        dialog(title, 480.0, content, buttons)
    }

    fn view_suggestions(&self, tournament: &Tournament) -> Option<Element<'_, Message>> {
        let suggestions = self.suggestions(tournament);
        if suggestions.is_empty() {
            return None;
        }
        let mut list = column![];
        for player in suggestions {
            let listed = player
                .listed_rating(self.category)
                .or(player.standard_rating);
            let rating = listed.map_or(String::new(), |listed| listed.rating.0.to_string());
            let name = labels::full_name(&player.last_name, &player.first_name);
            let entry = button(row![text(name).width(Fill), text(rating)].spacing(6))
                .width(Fill)
                .padding([3, 6])
                .style(theme::menu_item(false))
                .on_press(Message::AddKnown(player.id));
            list = list.push(entry);
        }
        let list = container(list).padding(1).style(theme::list);
        Some(field(tr("Ya guardados", "Already saved"), list, None))
    }

    fn view_listed_players(&self) -> Option<Element<'_, Message>> {
        if self.listed_players.is_empty() {
            return None;
        }
        let mut list = column![];
        for listed in &self.listed_players {
            let name = labels::full_name(&listed.last_name, &listed.first_name);
            let year = listed.birth_year.map(|year| year.to_string());
            let rating = match self.category {
                GameCategory::Standard => listed.standard_rating,
                GameCategory::Rapid => listed.rapid_rating,
                GameCategory::Blitz => listed.blitz_rating,
            };
            let rating = rating.map(|rating| rating.rating.0.to_string());
            let cells = row![
                text(name).width(Fill),
                text(&listed.federation).width(36),
                text(year.unwrap_or_default()).width(36),
                text(rating.unwrap_or_default()).width(36),
            ]
            .spacing(6);
            let entry = button(cells)
                .width(Fill)
                .padding([3, 6])
                .style(theme::menu_item(false))
                .on_press(Message::Fill(Box::new(listed.clone())));
            list = list.push(entry);
        }
        let list = container(list).padding(1).style(theme::list);
        Some(field(tr("Lista FIDE", "FIDE list"), list, None))
    }

    /// In rapid and blitz the standard rating is used if the player has no other.
    fn view_standard_rating_note(&self) -> Option<Element<'_, Message>> {
        let standard = self.player.standard_rating?;
        let is_used = self.category != GameCategory::Standard && self.rating.trim().is_empty();
        let note = tr(
            format!("Si está vacío se usa el clásico, {}.", standard.rating.0),
            format!("If empty, the standard one is used, {}.", standard.rating.0),
        );
        is_used.then(|| field("", text(note), None))
    }

    fn typed<'a>(
        &'a self,
        label: &'a str,
        id: &'static str,
        which: Input,
        value: &str,
    ) -> Element<'a, Message> {
        let error = self.errors.iter().find(|(input, _)| *input == which);
        let control =
            input(id, value, move |text| Message::Typed(which, text)).on_submit(Message::Submit);
        field(label, control, error.map(|(_, error)| error.as_str()))
    }
}
