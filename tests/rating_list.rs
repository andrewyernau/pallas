//! Imports the rating list of FIDE. The players of the fixture are invented, with the columns of
//! the list of December 2026.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};

use common::test_player;
use pallas::common::date::Date;
use pallas::database::{RatingList, RatingListError};
use pallas::model::players::{Birth, Sex, Title};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rating_list.txt")
}

fn imported(directory: &Path) -> RatingList {
    let list = RatingList::new(directory.join("list.db"));
    assert_eq!(list.import(&fixture()).unwrap(), 4);
    list
}

fn names(list: &RatingList, last_name: &str, first_name: &str) -> Vec<String> {
    let players = list.search(last_name, first_name, 10).unwrap().into_iter();
    players
        .map(|player| format!("{}, {}", player.last_name, player.first_name))
        .collect()
}

#[test]
fn reads_every_column() {
    let directory = tempfile::tempdir().unwrap();
    let list = imported(directory.path());
    let numbers = |rating: Option<pallas::model::players::ListedRating>| {
        rating.map(|rating| (rating.rating.0, rating.k_factor))
    };

    let ana = list.player(99_000_001).unwrap().unwrap();
    assert_eq!(ana.last_name, "Nunez Pena");
    assert_eq!(ana.first_name, "Ana Maria");
    assert_eq!(ana.federation, "ESP");
    assert_eq!(ana.title, Some(Title::WomanFideMaster));
    assert_eq!(ana.sex, Some(Sex::Female));
    assert_eq!(ana.birth_year, Some(1994));
    assert_eq!(numbers(ana.standard_rating), Some((2101, 20)));
    assert_eq!(numbers(ana.rapid_rating), Some((2050, 20)));
    assert_eq!(ana.blitz_rating, None);

    let last = list.player(99_000_004).unwrap().unwrap();
    assert_eq!((last.last_name.as_str(), last.title), ("Onlyname", None));
    assert_eq!(numbers(last.blitz_rating), Some((1477, 40)));
    assert_eq!(list.player(1).unwrap(), None);
}

#[test]
fn the_year_of_the_list_does_not_replace_the_whole_date() {
    let directory = tempfile::tempdir().unwrap();
    let list = imported(directory.path());
    let ana = list.player(99_000_001).unwrap().unwrap();

    let mut player = test_player(1, None);
    ana.update(&mut player);
    assert_eq!(player.sex, Some(Sex::Female));
    assert_eq!(player.birth, Some(Birth::Year(1994)));

    let whole_date = Date::new(1994, 5, 18).map(Birth::Date);
    player.birth = whole_date;
    ana.update(&mut player);
    assert_eq!(player.birth, whole_date);
}

#[test]
fn searches_without_accents_nor_capital_letters() {
    let directory = tempfile::tempdir().unwrap();
    let list = imported(directory.path());
    let all = ["Nunez Pena, Ana Maria", "Nunez, Jose", "Nunez, Luis"];
    assert_eq!(names(&list, "núñez", ""), all);
    assert_eq!(names(&list, "NUÑEZ", "l"), ["Nunez, Luis"]);
    assert_eq!(names(&list, "Nunez", "José"), ["Nunez, Jose"]);
    assert!(names(&list, "Serrano", "").is_empty());
    assert!(names(&list, "%", "").is_empty());
}

#[test]
fn imports_the_zip_as_it_is_downloaded() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("players_list.zip");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    archive.start_file("players_list_foa.txt", options).unwrap();
    let text = std::fs::read(fixture()).unwrap();
    archive.write_all(&text).unwrap();
    archive.finish().unwrap();

    let list = RatingList::new(directory.path().join("list.db"));
    assert_eq!(list.import(&file).unwrap(), 4);
}

#[test]
fn a_wrong_file_does_not_replace_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let list = imported(directory.path());
    let wrong = directory.path().join("wrong.txt");

    std::fs::write(&wrong, "ID Number   Name   Fed Sex Tit SRtng\n").unwrap();
    let error = list.import(&wrong).unwrap_err();
    assert!(matches!(error, RatingListError::NotARatingList));

    let damaged = std::fs::read_to_string(fixture()).unwrap();
    std::fs::write(&wrong, damaged.replace("99000003", "9900000X")).unwrap();
    let error = list.import(&wrong).unwrap_err();
    assert!(matches!(error, RatingListError::InvalidLine(4)));

    assert_eq!(names(&list, "Only", "").len(), 1);
    // The second time it replaces the previous one
    assert_eq!(list.import(&fixture()).unwrap(), 4);
}

#[test]
fn without_a_list_there_is_nobody() {
    let list = RatingList::new(PathBuf::from("missing.db"));
    assert!(names(&list, "Nunez", "").is_empty());
    assert_eq!(list.player(99_000_001).unwrap(), None);
}

/// `PALLAS_RATING_LIST=players_list.zip cargo test --release --test rating_list -- --ignored`
#[test]
#[ignore = "needs the real list, downloaded from ratings.fide.com"]
fn imports_the_real_list() {
    let file = std::env::var("PALLAS_RATING_LIST").expect("PALLAS_RATING_LIST is not set");
    let directory = tempfile::tempdir().unwrap();
    let list = RatingList::new(directory.path().join("list.db"));
    let start = std::time::Instant::now();
    let players = list.import(Path::new(&file)).unwrap();
    println!("{players} players in {:?}", start.elapsed());
    assert!(players > 1_000_000);

    for (last_name, first_name) in [("Ga", ""), ("Garcia", "zz"), ("Carlsen", "Mag")] {
        let start = std::time::Instant::now();
        let found = names(&list, last_name, first_name);
        println!(
            "{last_name}, {first_name} in {:?}: {found:?}",
            start.elapsed()
        );
    }
    let carlsen = list.player(1_503_014).unwrap().unwrap();
    assert_eq!(carlsen.last_name, "Carlsen");
    assert_eq!(carlsen.title, Some(Title::Grandmaster));
}
