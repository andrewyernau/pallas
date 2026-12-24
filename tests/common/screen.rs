//! Uses the application without a window, by the texts that a person would see.

use std::path::PathBuf;

use iced::keyboard::key;
use iced::widget::Id;
use iced::{Settings, Size};
use iced_test::Simulator;
use pallas::app::{App, Message};
use pallas::database::{Database, RatingList};
use pallas::ui::theme;

pub struct Screen {
    app: App,
}

impl Screen {
    /// Without a FIDE rating list.
    pub fn open(database: Database) -> Self {
        Self::open_with_list(database, RatingList::new(PathBuf::new()))
    }

    pub fn open_with_list(database: Database, rating_list: RatingList) -> Self {
        let app = App::new(database, rating_list).expect("the database can be read");
        Screen { app }
    }

    fn simulator(&self) -> Simulator<'_, Message> {
        let settings = Settings {
            default_text_size: theme::TEXT_SIZE.into(),
            ..Settings::default()
        };
        // The minimum size of the window
        Simulator::with_size(settings, Size::new(800.0, 620.0), self.app.view())
    }

    pub fn title(&self) -> String {
        self.app.title()
    }

    pub fn shows(&self, text: &str) -> bool {
        self.simulator().find(text).is_ok()
    }

    /// Opens the menu and clicks on one of its entries.
    pub fn choose(&mut self, menu: &str, entry: &str) {
        self.click(menu);
        self.click(entry);
    }

    pub fn click(&mut self, text: &str) {
        let mut simulator = self.simulator();
        simulator
            .click(text)
            .unwrap_or_else(|error| panic!("cannot click {text:?}: {error}"));
        let messages: Vec<Message> = simulator.into_messages().collect();
        self.send(messages);
    }

    /// Adds the text at the end of the input.
    pub fn write(&mut self, input: &'static str, text: &str) {
        // The view is made again after each letter, as it happens in the window
        for letter in text.chars() {
            let mut simulator = self.simulator();
            simulator
                .click(Id::new(input))
                .expect("the input is on the screen");
            simulator.tap_key(key::Named::End);
            simulator.typewrite(&letter.to_string());
            let messages: Vec<Message> = simulator.into_messages().collect();
            assert!(!messages.is_empty(), "{input} does not accept {letter:?}");
            self.send(messages);
        }
    }

    pub fn press_enter(&mut self, input: &'static str) {
        let mut simulator = self.simulator();
        simulator
            .click(Id::new(input))
            .expect("the input is on the screen");
        simulator.tap_key(key::Named::Enter);
        let messages: Vec<Message> = simulator.into_messages().collect();
        self.send(messages);
    }

    pub fn send(&mut self, messages: Vec<Message>) {
        for message in messages {
            // The tasks only move the focus, and there is no window here
            let _ = self.app.update(message);
        }
    }
}
