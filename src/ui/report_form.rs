//! Dialog with the data that FIDE needs about the tournament, apart from the results.

use iced::widget::{column, row, text};
use iced::{Element, Fill};

use super::components::{dialog, field, input, push_button, scroll};
use super::labels;
use crate::common::date::Date;
use crate::language::tr;
use crate::model::tournaments::{ReportData, Tournament};

pub const CITY_INPUT: &str = "report-city";

pub struct ReportForm {
    city: String,
    federation: String,
    chief_arbiter: String,
    deputy_arbiters: String,
    /// One for each round, all of them written or all of them empty
    round_dates: Vec<String>,

    /// Below the inputs, it explains the first thing that is wrong
    error: &'static str,
}

#[derive(Debug, Clone)]
pub enum Message {
    City(String),
    Federation(String),
    ChiefArbiter(String),
    DeputyArbiters(String),
    /// The position in the list and the text
    RoundDate(usize, String),
    Submit,
    Cancel,
}

pub enum Action {
    None,
    Cancel,
    Submit { city: String, report: ReportData },
}

impl ReportForm {
    pub fn new(tournament: &Tournament) -> Self {
        let report = tournament.report();
        let rounds = usize::from(tournament.config().number_of_rounds);
        let mut round_dates = if report.round_dates.is_empty() {
            likely_dates(tournament)
        } else {
            report.round_dates.clone()
        }
        .into_iter()
        .map(labels::date)
        .collect::<Vec<_>>();
        round_dates.resize(rounds, String::new());
        ReportForm {
            city: tournament.location().city.clone(),
            federation: report.federation.clone(),
            chief_arbiter: report.chief_arbiter.clone(),
            deputy_arbiters: report.deputy_arbiters.join("; "),
            round_dates,
            error: "",
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::City(value) => self.city = value,
            Message::Federation(value) => self.federation = value.to_uppercase(),
            Message::ChiefArbiter(value) => self.chief_arbiter = value,
            Message::DeputyArbiters(value) => self.deputy_arbiters = value,
            Message::RoundDate(index, value) => self.round_dates[index] = value,
            Message::Cancel => return Action::Cancel,
            Message::Submit => match self.read() {
                Ok(report) => {
                    let city = self.city.trim().to_string();
                    return Action::Submit { city, report };
                }
                Err(error) => self.error = error,
            },
        }
        Action::None
    }

    fn read(&self) -> Result<ReportData, &'static str> {
        let federation = self.federation.trim();
        if !federation.is_empty() && !labels::is_federation(federation) {
            return Err(tr(
                "La federación son tres letras, como ESP.",
                "The federation has three letters, like ENG.",
            ));
        }
        let is_without_dates = self.round_dates.iter().all(|date| date.trim().is_empty());
        let round_dates = if is_without_dates {
            Vec::new()
        } else {
            let dates = self.round_dates.iter().map(|date| labels::read_date(date));
            dates.collect::<Option<Vec<Date>>>().ok_or(tr(
                "Escribe la fecha de todas las rondas, como 31/12/2026.",
                "Write the date of every round, like 31/12/2026.",
            ))?
        };
        let deputies = self.deputy_arbiters.split(';').map(str::trim);
        Ok(ReportData {
            federation: federation.to_string(),
            chief_arbiter: self.chief_arbiter.trim().to_string(),
            deputy_arbiters: deputies
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
            round_dates,
        })
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mut dates = column![].spacing(6);
        for (index, date) in self.round_dates.iter().enumerate() {
            let control = input("report-round-date", date, move |value| {
                Message::RoundDate(index, value)
            });
            let label = text(tr(
                format!("Ronda {}", index + 1),
                format!("Round {}", index + 1),
            ))
            .width(80);
            dates = dates.push(row![label, control.width(110)].align_y(iced::Center));
        }
        let content = column![
            field(
                tr("Ciudad", "City"),
                input(CITY_INPUT, &self.city, Message::City),
                None
            ),
            field(
                tr("Federación", "Federation"),
                input("report-federation", &self.federation, Message::Federation).width(110),
                None
            ),
            field(
                tr("Árbitro principal", "Chief arbiter"),
                input("report-arbiter", &self.chief_arbiter, Message::ChiefArbiter),
                None
            ),
            field(
                tr("Árbitros adjuntos", "Deputy arbiters"),
                input(
                    "report-deputies",
                    &self.deputy_arbiters,
                    Message::DeputyArbiters
                ),
                None
            ),
            field(
                "",
                text(tr(
                    "Si hay varios, sepáralos con punto y coma.",
                    "If there are several, separate them with semicolons."
                )),
                None
            ),
            field(
                tr("Fechas", "Dates"),
                scroll(dates).width(Fill).height(200),
                None
            ),
            text(self.error),
        ]
        .spacing(6);
        let buttons = row![
            push_button(tr("Aceptar", "OK")).on_press(Message::Submit),
            push_button(tr("Cancelar", "Cancel")).on_press(Message::Cancel),
        ]
        .spacing(6);
        dialog(
            tr("Datos para el informe FIDE", "Details for the FIDE report"),
            520.0,
            content,
            buttons,
        )
    }
}

/// When the tournament lasts one day, or one day for each round, there is no doubt.
fn likely_dates(tournament: &Tournament) -> Vec<Date> {
    let rounds = usize::from(tournament.config().number_of_rounds);
    let (start, end) = (tournament.start_date(), tournament.end_date());
    if start == end {
        return vec![start; rounds];
    }
    let days = std::iter::successors(Some(start), |day| Some(day.next_day()));
    let days: Vec<Date> = days.take(rounds).collect();
    if days.last() == Some(&end) {
        days
    } else {
        Vec::new()
    }
}
