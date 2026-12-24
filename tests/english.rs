//! The interface in English. It is alone in its file because the language is the same for the
//! whole program, and the other tests expect Spanish.

#[path = "common/screen.rs"]
mod screen;

use pallas::app::Message;
use pallas::database::Database;
use pallas::export::{rating_changes, standings, write_pdf};
use pallas::language::{Language, current};
use pallas::model::tournaments::PairingSystem;
use pallas::ui::menu::{self, Command};
use pallas::ui::tournament_form;
use screen::Screen;

#[test]
fn the_arbiter_chooses_the_language() {
    let directory = tempfile::tempdir().unwrap();
    let database = || Database::open(&directory.path().join("pallas.db")).unwrap();
    assert_eq!(database().language().unwrap(), None);
    let mut screen = Screen::open(database());
    assert!(screen.shows("Archivo"));

    screen.choose("Ver", "English");
    assert_eq!(current(), Language::English);
    assert_eq!(database().language().unwrap(), Some(Language::English));
    assert!(!screen.shows("Archivo"));

    screen.choose("Help", "Pallas manual");
    screen.click("Results");
    let mut manual = include_str!("../docs/manual.md").lines();
    let paragraph = manual.find(|line| line.starts_with("Once the round is published"));
    assert!(screen.shows(paragraph.unwrap()));
    screen.click("Close");

    screen.choose("File", "New tournament...");
    assert!(screen.shows("Minutes per player"));
    screen.write("tournament-name", "Club championship");
    let system = tournament_form::Message::SystemChosen(PairingSystem::RoundRobin);
    screen.send(vec![Message::TournamentForm(system)]);
    screen.click("OK");
    assert_eq!(screen.title(), "Club championship - Pallas");
    screen.choose("Players", "Add player...");
    for (name, rating) in [("Smith", "1900"), ("Jones", "1800")] {
        screen.write("player-last-name", name);
        screen.write("player-rating", rating);
        screen.press_enter("player-rating");
    }
    screen.click("Close");
    screen.choose("Tournament", "Close registration");
    screen.choose("Tournament", "Start tournament...");
    screen.click("By rating");
    screen.choose("Round", "Publish the pairing...");
    screen.click("OK");
    assert!(screen.shows("Round 1 of 1. 1 result is missing."));
    screen.choose("Round", "Draw");
    screen.choose("View", "Rating changes");
    assert!(screen.shows("Expected"));
    assert!(screen.shows("0.64"));

    // What is exported is in the same language
    let tournament = &database().tournaments().unwrap()[0];
    assert_eq!(standings(tournament).title, "Standings after round 1");
    let file = directory.path().join("changes.pdf");
    write_pdf(tournament.name(), &rating_changes(tournament), &file).unwrap();
    let text = lopdf::Document::load(&file).unwrap();
    assert!(text.extract_text(&[1]).unwrap().contains("Page 1 of 1"));

    // The table that is on the screen also changes
    let spanish = Command::UseLanguage(Language::Spanish);
    screen.send(vec![Message::Menu(menu::Message::Run(spanish))]);
    assert!(screen.shows("Esperados"));
    assert!(screen.shows("0,64"));
}
