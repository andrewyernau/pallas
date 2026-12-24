//! Exports listings and reads the document with another library.

mod common;

use std::path::Path;

use common::{started_tournament, test_config};
use lopdf::Document;
use pallas::export::{Listing, players, round, standings, write_pdf};
use pallas::model::rounds::{Color, GameOutcome, GameResult};
use pallas::model::tie_breaks::{Cut, Forfeits, TieBreak};
use pallas::model::tournaments::Tournament;

fn export(tournament: &Tournament, listing: &Listing) -> Document {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("listing.pdf");
    // To look at the result, PALLAS_PDF_OUT is a directory where a copy is left
    write_pdf(tournament.name(), listing, &file).unwrap();
    if let Ok(copies) = std::env::var("PALLAS_PDF_OUT") {
        std::fs::copy(
            &file,
            Path::new(&copies).join(format!("{}.pdf", listing.name)),
        )
        .unwrap();
    }
    Document::load(&file).unwrap()
}

fn large_tournament() -> Tournament {
    let ratings: Vec<u16> = (0..101).map(|player| 2600 - 10 * player).collect();
    let mut config = test_config(5);
    config.tie_breaks = vec![
        TieBreak::Buchholz(Cut::Lowest, Forfeits::AsUnplayed),
        TieBreak::Buchholz(Cut::None, Forfeits::AsUnplayed),
        TieBreak::SonnebornBerger(Cut::None, Forfeits::AsUnplayed),
        TieBreak::AverageRatingOpponents(Cut::None),
    ];
    let mut tournament = started_tournament(config, &ratings, Color::White);
    for number in 1..=2 {
        let boards = tournament.pair_next_round().unwrap().pairings.len() as u16;
        tournament.publish_round().unwrap();
        for board in 1..=boards {
            let outcome = match board % 3 {
                0 => GameOutcome::Draw,
                1 => GameOutcome::WhiteWin,
                _ => GameOutcome::BlackWin,
            };
            let result = GameResult::Played(outcome);
            tournament.set_result(number, board, result).unwrap();
        }
        tournament.complete_round().unwrap();
    }
    tournament
}

#[test]
fn every_page_has_the_header_and_nobody_is_missing() {
    let tournament = large_tournament();
    let listings = [
        players(&tournament),
        round(&tournament, &tournament.rounds()[1]),
        standings(&tournament),
    ];
    for listing in &listings {
        let document = export(&tournament, listing);
        let pages: Vec<u32> = document.get_pages().into_keys().collect();
        assert!(pages.len() > 1);
        for &page in &pages {
            let text = document.extract_text(&[page]).unwrap();
            assert!(text.contains(&listing.title), "{text}");
            assert!(text.contains(&listing.columns[0]), "{text}");
            assert!(text.contains(&format!("Página {page} de {}", pages.len())));
        }
        let text = document.extract_text(&pages).unwrap();
        for participant in tournament.participants() {
            assert!(text.contains(&participant.last_name));
        }
    }
}

#[test]
fn a_listing_without_rows_has_one_page() {
    let mut listing = players(&large_tournament());
    listing.rows.clear();
    let document = export(&large_tournament(), &listing);
    assert_eq!(document.get_pages().len(), 1);
}
