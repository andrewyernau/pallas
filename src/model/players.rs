use std::fmt;

use serde::{Deserialize, Serialize};

use crate::common::date::Date;
use crate::model::tournaments::GameCategory;

/// The person, independent of any tournament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlayerId(pub u32);

/// FIDE rating is declared as integer
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Rating(pub u16);

/// A rating as published in a FIDE list. Each category has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedRating {
    pub rating: Rating,
    /// Development coefficient K (40, 20 or 10). FIDE publishes it, because it depends on the
    /// age and on the whole career of the player.
    pub k_factor: u8,
}

/// Listed from highest to lowest, the order FIDE uses for the initial ranking (C.04.2, 2.2.2).
/// The derived ordering makes `Grandmaster` the smallest value, so it sorts first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Title {
    Grandmaster,
    InternationalMaster,
    WomanGrandmaster,
    FideMaster,
    WomanInternationalMaster,
    CandidateMaster,
    WomanFideMaster,
    WomanCandidateMaster,
}

impl Title {
    pub const ALL: [Title; 8] = [
        Title::Grandmaster,
        Title::InternationalMaster,
        Title::WomanGrandmaster,
        Title::FideMaster,
        Title::WomanInternationalMaster,
        Title::CandidateMaster,
        Title::WomanFideMaster,
        Title::WomanCandidateMaster,
    ];

    pub fn abbreviation(self) -> &'static str {
        match self {
            Title::Grandmaster => "GM",
            Title::InternationalMaster => "IM",
            Title::WomanGrandmaster => "WGM",
            Title::FideMaster => "FM",
            Title::WomanInternationalMaster => "WIM",
            Title::CandidateMaster => "CM",
            Title::WomanFideMaster => "WFM",
            Title::WomanCandidateMaster => "WCM",
        }
    }

    pub fn from_abbreviation(abbreviation: &str) -> Option<Title> {
        Title::ALL
            .into_iter()
            .find(|title| title.abbreviation() == abbreviation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex {
    Male,
    Female,
}

/// The rating list only has the year, and the report of a tournament wants the whole date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Birth {
    Year(u16),
    Date(Date),
}

impl Birth {
    /// Reads what `Display` writes.
    pub fn parse(text: &str) -> Option<Birth> {
        let mut numbers = text.split('/');
        let year: u16 = numbers.next()?.parse().ok()?;
        let month = numbers.next()?.parse().ok()?;
        let day = numbers.next()?.parse().ok()?;
        if numbers.next().is_some() || year < 1900 {
            return None;
        }
        if (month, day) == (0, 0) {
            return Some(Birth::Year(year));
        }
        Date::new(year.into(), month, day).map(Birth::Date)
    }
}

/// `1990/05/18`, or `1990/00/00` when only the year is known, as in the files of FIDE.
impl fmt::Display for Birth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Birth::Year(year) => write!(f, "{year:04}/00/00"),
            Birth::Date(date) => {
                let (year, month, day) = (date.year(), date.month(), date.day());
                write!(f, "{year:04}/{month:02}/{day:02}")
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    pub id: PlayerId,
    pub first_name: String,
    pub last_name: String,
    pub national_id: Option<String>, // DNI, passport...
    pub sex: Option<Sex>,
    pub birth: Option<Birth>,

    // Mandatory only for FIDE rated tournaments -> checked when going Draft -> Ready
    pub fide_id: Option<u32>,
    pub federation: Option<String>, // FIDE 3-letter code: ESP, FRA...
    pub title: Option<Title>,

    // Current ratings
    pub standard_rating: Option<ListedRating>,
    pub rapid_rating: Option<ListedRating>,
    pub blitz_rating: Option<ListedRating>,
}

impl Player {
    /// The rating published for that category, None if the player does not have one.
    pub fn listed_rating(&self, category: GameCategory) -> Option<ListedRating> {
        match category {
            GameCategory::Standard => self.standard_rating,
            GameCategory::Rapid => self.rapid_rating,
            GameCategory::Blitz => self.blitz_rating,
        }
    }

    pub fn set_listed_rating(&mut self, category: GameCategory, listed: Option<ListedRating>) {
        match category {
            GameCategory::Standard => self.standard_rating = listed,
            GameCategory::Rapid => self.rapid_rating = listed,
            GameCategory::Blitz => self.blitz_rating = listed,
        }
    }
}
