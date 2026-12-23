use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone)]
pub struct Player {
    pub id: PlayerId,
    pub first_name: String,
    pub last_name: String,
    pub national_id: Option<String>, // DNI, passport...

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
