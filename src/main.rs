// Without this, Windows opens a console behind the window
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::error::Error;

use directories::ProjectDirs;
use iced::Size;
use pallas::app::App;
use pallas::database::{Database, RatingList};
use pallas::language::{self, Language};
use pallas::ui::theme;

fn main() -> Result<(), Box<dyn Error>> {
    let directories = ProjectDirs::from("", "", "Pallas").ok_or("there is no home directory")?;
    let file = directories.data_dir().join("pallas.db");
    // Checked before opening the window, to stop with a clear message if the file is not valid
    let rating_list = RatingList::new(directories.data_dir().join("fide_list.db"));
    let database = Database::open(&file)?;
    let language = database.language()?.unwrap_or_else(language_of_the_system);
    language::use_language(language);
    App::new(database, rating_list.clone())
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;

    let start = move || {
        let database = Database::open(&file).expect("the file has just been checked");
        App::new(database, rating_list.clone()).expect("the file has just been checked")
    };
    iced::application(start, App::update, App::view)
        .title(App::title)
        .theme(|_: &App| theme::theme())
        .subscription(App::subscription)
        .settings(iced::Settings {
            default_text_size: theme::TEXT_SIZE.into(),
            ..Default::default()
        })
        .window(iced::window::Settings {
            size: Size::new(1000.0, 700.0),
            min_size: Some(Size::new(800.0, 620.0)),
            ..Default::default()
        })
        .run()?;
    Ok(())
}

fn language_of_the_system() -> Language {
    let code = sys_locale::get_locale();
    code.map_or(Language::English, |code| Language::from_code(&code))
}
