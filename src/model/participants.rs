use serde::{Deserialize, Serialize};

use crate::model::players::{Birth, Player, PlayerId, Rating, Sex, Title};
use crate::model::tournaments::GameCategory;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ParticipantId(pub u32);

/// A Player inside one specific tournament.
/// The personal data is a copy taken at registration, so later changes to the Player
/// (new rating, new title...) do not alter the tournament.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Participant {
    pub id: ParticipantId,
    pub player_id: PlayerId,

    pub last_name: String,
    pub first_name: String,
    pub fide_id: Option<u32>,
    pub federation: Option<String>,
    #[serde(default)]
    pub sex: Option<Sex>,
    #[serde(default)]
    pub birth: Option<Birth>,
    pub title: Option<Title>,
    pub rating_at_start: Option<Rating>, // None = unrated
    pub k_factor: Option<u8>,

    /// Tournament Pairing Number (TPN): initial ranking (rating, title, alphabetical).
    /// Starts at 1. It moves while people register and when a late entry joins.
    pub pairing_number: u16,
    pub status: ParticipantStatus,
}

impl Participant {
    /// The tournament assigns the pairing number afterwards.
    pub(crate) fn from_player(id: ParticipantId, player: &Player, category: GameCategory) -> Self {
        // In rapid and blitz the standard rating is used when there is no specific one
        // (Rapid and Blitz Rating Regulations, 7.2.1)
        let listed = player.listed_rating(category).or(player.standard_rating);
        Participant {
            id,
            player_id: player.id,
            last_name: player.last_name.clone(),
            first_name: player.first_name.clone(),
            fide_id: player.fide_id,
            federation: player.federation.clone(),
            sex: player.sex,
            birth: player.birth,
            title: player.title,
            rating_at_start: listed.map(|listed| listed.rating),
            k_factor: listed.map(|listed| listed.k_factor),
            pairing_number: 0,
            status: ParticipantStatus::Active,
        }
    }
}

/// Whole-tournament state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticipantStatus {
    Active,
    Withdrawn,
    Disqualified,
}
