//! Everything is stored in one SQLite file, except the rating list of FIDE.
//!
//! The players are rows, because they are searched and shared by all the tournaments. Each
//! tournament is a single JSON document, because it is always loaded and saved as a whole.

mod rating_list;

use std::fmt;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::language::Language;
use crate::model::players::{Birth, ListedRating, Player, PlayerId, Rating, Sex, Title};
use crate::model::tournaments::{Tournament, TournamentId, TournamentStatus};

pub use rating_list::{ListedPlayer, RatingList, RatingListError};

/// Number of the current table layout. Increase it and add a step in `prepare` to change it.
const SCHEMA_VERSION: i64 = 4;

const FIRST_SCHEMA: &str = "
    CREATE TABLE players (
        id INTEGER PRIMARY KEY,
        first_name TEXT NOT NULL,
        last_name TEXT NOT NULL,
        national_id TEXT,
        fide_id INTEGER UNIQUE,
        federation TEXT,
        title TEXT,
        standard_rating INTEGER, standard_k INTEGER,
        rapid_rating INTEGER, rapid_k INTEGER,
        blitz_rating INTEGER, blitz_k INTEGER
    );
    CREATE TABLE tournaments (
        id INTEGER PRIMARY KEY,
        document TEXT NOT NULL
    );
";

#[derive(Debug)]
pub enum DatabaseError {
    Sqlite(rusqlite::Error),
    File(std::io::Error),
    Document(serde_json::Error),
    /// The file was made by a newer version of Pallas
    NewerVersion,
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DatabaseError::Sqlite(error) => error.fmt(f),
            DatabaseError::File(error) => error.fmt(f),
            DatabaseError::Document(error) => error.fmt(f),
            DatabaseError::NewerVersion => {
                write!(f, "the file was made by a newer version of Pallas")
            }
        }
    }
}

impl std::error::Error for DatabaseError {}

impl From<rusqlite::Error> for DatabaseError {
    fn from(error: rusqlite::Error) -> Self {
        DatabaseError::Sqlite(error)
    }
}

impl From<std::io::Error> for DatabaseError {
    fn from(error: std::io::Error) -> Self {
        DatabaseError::File(error)
    }
}

impl From<serde_json::Error> for DatabaseError {
    fn from(error: serde_json::Error) -> Self {
        DatabaseError::Document(error)
    }
}

pub struct Database {
    connection: Connection,
}

impl Database {
    /// Opens the file, or creates it the first time.
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory)?;
        }
        Self::prepare(Connection::open(path)?)
    }

    pub fn open_in_memory() -> Result<Self, DatabaseError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(connection: Connection) -> Result<Self, DatabaseError> {
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(DatabaseError::NewerVersion);
        }
        if version < 1 {
            connection.execute_batch(&format!(
                "BEGIN; {FIRST_SCHEMA} PRAGMA user_version = 1; COMMIT;"
            ))?;
        }
        let mut database = Database { connection };
        if version < 2 {
            database.save_tie_breaks_as_codes()?;
        }
        if version < 3 {
            database.connection.execute_batch(
                "BEGIN;
                 ALTER TABLE players ADD COLUMN sex TEXT;
                 ALTER TABLE players ADD COLUMN birth TEXT;
                 PRAGMA user_version = 3;
                 COMMIT;",
            )?;
        }
        if version < 4 {
            database.connection.execute_batch(
                "BEGIN;
                 CREATE TABLE settings (name TEXT PRIMARY KEY, value TEXT NOT NULL);
                 PRAGMA user_version = 4;
                 COMMIT;",
            )?;
        }
        Ok(database)
    }

    /// Step to version 2. The tie-breaks had names of our own before.
    fn save_tie_breaks_as_codes(&mut self) -> Result<(), DatabaseError> {
        let transaction = self.connection.transaction()?;
        let documents: Vec<(u32, String)> = transaction
            .prepare("SELECT id, document FROM tournaments")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (id, text) in documents {
            let mut document: serde_json::Value = serde_json::from_str(&text)?;
            if let Some(tie_breaks) = document["config"]["tie_breaks"].as_array_mut() {
                for tie_break in tie_breaks {
                    let code = tie_break.as_str().and_then(code_of_old_name);
                    if let Some(code) = code {
                        *tie_break = code.into();
                    }
                }
            }
            transaction.execute(
                "UPDATE tournaments SET document = ?2 WHERE id = ?1",
                params![id, document.to_string()],
            )?;
        }
        transaction.pragma_update(None, "user_version", 2)?;
        transaction.commit()?;
        Ok(())
    }

    /// None if nobody has chosen it yet.
    pub fn language(&self) -> Result<Option<Language>, DatabaseError> {
        let sql = "SELECT value FROM settings WHERE name = 'language'";
        let code: Option<String> = self
            .connection
            .query_row(sql, [], |row| row.get(0))
            .optional()?;
        Ok(code.map(|code| Language::from_code(&code)))
    }

    pub fn save_language(&self, language: Language) -> Result<(), DatabaseError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO settings (name, value) VALUES ('language', ?1)",
            [language.code()],
        )?;
        Ok(())
    }

    pub fn next_player_id(&self) -> Result<PlayerId, DatabaseError> {
        let sql = "SELECT COALESCE(MAX(id), 0) + 1 FROM players";
        Ok(PlayerId(
            self.connection.query_row(sql, [], |row| row.get(0))?,
        ))
    }

    /// Inserts the player, or replaces the one with the same id.
    pub fn save_player(&self, player: &Player) -> Result<(), DatabaseError> {
        let rating = |listed: Option<ListedRating>| listed.map(|listed| listed.rating.0);
        let k_factor = |listed: Option<ListedRating>| listed.map(|listed| listed.k_factor);
        self.connection.execute(
            "INSERT INTO players VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15)
             ON CONFLICT (id) DO UPDATE SET
                first_name = ?2, last_name = ?3, national_id = ?4, fide_id = ?5,
                federation = ?6, title = ?7, standard_rating = ?8, standard_k = ?9,
                rapid_rating = ?10, rapid_k = ?11, blitz_rating = ?12, blitz_k = ?13,
                sex = ?14, birth = ?15",
            params![
                player.id.0,
                player.first_name,
                player.last_name,
                player.national_id,
                player.fide_id,
                player.federation,
                player.title.map(Title::abbreviation),
                rating(player.standard_rating),
                k_factor(player.standard_rating),
                rating(player.rapid_rating),
                k_factor(player.rapid_rating),
                rating(player.blitz_rating),
                k_factor(player.blitz_rating),
                player.sex.map(sex_name),
                player.birth.map(|birth| birth.to_string()),
            ],
        )?;
        Ok(())
    }

    /// Every known player, in alphabetical order.
    pub fn players(&self) -> Result<Vec<Player>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare("SELECT * FROM players ORDER BY last_name, first_name, id")?;
        let players = statement
            .query_map([], read_player)?
            .collect::<Result<_, _>>()?;
        Ok(players)
    }

    pub fn next_tournament_id(&self) -> Result<TournamentId, DatabaseError> {
        let sql = "SELECT COALESCE(MAX(id), 0) + 1 FROM tournaments";
        Ok(TournamentId(
            self.connection.query_row(sql, [], |row| row.get(0))?,
        ))
    }

    /// Inserts the tournament, or replaces the one with the same id.
    pub fn save_tournament(&self, tournament: &Tournament) -> Result<(), DatabaseError> {
        self.connection.execute(
            "INSERT INTO tournaments VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET document = ?2",
            params![tournament.id().0, serde_json::to_string(tournament)?],
        )?;
        Ok(())
    }

    /// Saves the players and corrects their registration in the tournaments that still allow it.
    pub fn update_players(&self, players: &[Player]) -> Result<(), DatabaseError> {
        let transaction = self.connection.unchecked_transaction()?;
        for player in players {
            self.save_player(player)?;
        }
        for mut tournament in self.tournaments()? {
            if tournament.status() != TournamentStatus::Draft {
                continue;
            }
            for player in players {
                // It fails for those who are not in the tournament, and there is nothing to do
                let _ = tournament.update_registration(player);
            }
            self.save_tournament(&tournament)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Saves a tournament made with another program and the players that came with it, all or
    /// nothing.
    pub fn save_import(
        &self,
        tournament: &Tournament,
        players: &[Player],
    ) -> Result<(), DatabaseError> {
        let transaction = self.connection.unchecked_transaction()?;
        for player in players {
            self.save_player(player)?;
        }
        self.save_tournament(tournament)?;
        transaction.commit()?;
        Ok(())
    }

    pub fn tournament(&self, id: TournamentId) -> Result<Option<Tournament>, DatabaseError> {
        let document: Option<String> = self
            .connection
            .query_row(
                "SELECT document FROM tournaments WHERE id = ?1",
                [id.0],
                |row| row.get(0),
            )
            .optional()?;
        match document {
            Some(document) => Ok(Some(serde_json::from_str(&document)?)),
            None => Ok(None),
        }
    }

    /// Every tournament, the most recent first.
    pub fn tournaments(&self) -> Result<Vec<Tournament>, DatabaseError> {
        let mut statement = self
            .connection
            .prepare("SELECT document FROM tournaments")?;
        let mut tournaments: Vec<Tournament> = Vec::new();
        for document in statement.query_map([], |row| row.get::<_, String>(0))? {
            tournaments.push(serde_json::from_str(&document?)?);
        }
        tournaments.sort_by_key(|t| std::cmp::Reverse((t.start_date(), t.id().0)));
        Ok(tournaments)
    }

    pub fn delete_tournament(&self, id: TournamentId) -> Result<(), DatabaseError> {
        self.connection
            .execute("DELETE FROM tournaments WHERE id = ?1", [id.0])?;
        Ok(())
    }
}

/// How version 1 saved the tie-breaks
fn code_of_old_name(name: &str) -> Option<&'static str> {
    let code = match name {
        "Buchholz" => "BH",
        "BuchholzCut1" => "BH/C1",
        "BuchholzCut2" => "BH/C2",
        "BuchholzMedian1" => "BH/M1",
        "BuchholzMedian2" => "BH/M2",
        "ForeBuchholz" => "FB",
        "AverageOpponentsBuchholz" => "AOB",
        "SonnebornBerger" => "SB",
        "SonnebornBergerCut1" => "SB/C1",
        "DirectEncounter" => "DE",
        "NumberOfWins" => "WIN",
        "GamesWon" => "WON",
        "GamesWithBlack" => "BPG",
        "GamesWonWithBlack" => "BWG",
        "ProgressiveScores" => "PS",
        "ProgressiveScoresCut1" => "PS/C1",
        "RoundsElectedToPlay" => "REP",
        "StandardPoints" => "STD",
        "PairingNumber" => "TPN",
        "AverageRatingOpponents" => "ARO",
        "AverageRatingOpponentsCut1" => "ARO/C1",
        "TournamentPerformance" => "TPR",
        "PerfectPerformance" => "PTP",
        "AveragePerformanceOpponents" => "APRO",
        "AveragePerfectPerformanceOpponents" => "APPO",
        "Rating" => "RTNG",
        _ => return None,
    };
    Some(code)
}

fn sex_name(sex: Sex) -> &'static str {
    match sex {
        Sex::Male => "male",
        Sex::Female => "female",
    }
}

fn read_player(row: &Row) -> rusqlite::Result<Player> {
    let listed_rating = |rating_column: &str, k_column: &str| -> rusqlite::Result<_> {
        let rating: Option<u16> = row.get(rating_column)?;
        let k_factor: Option<u8> = row.get(k_column)?;
        Ok(rating.zip(k_factor).map(|(rating, k_factor)| ListedRating {
            rating: Rating(rating),
            k_factor,
        }))
    };
    let title: Option<String> = row.get("title")?;
    let sex: Option<String> = row.get("sex")?;
    let birth: Option<String> = row.get("birth")?;
    Ok(Player {
        id: PlayerId(row.get("id")?),
        first_name: row.get("first_name")?,
        last_name: row.get("last_name")?,
        national_id: row.get("national_id")?,
        sex: [Sex::Male, Sex::Female]
            .into_iter()
            .find(|&option| sex.as_deref() == Some(sex_name(option))),
        birth: birth.as_deref().and_then(Birth::parse),
        fide_id: row.get("fide_id")?,
        federation: row.get("federation")?,
        title: title.as_deref().and_then(Title::from_abbreviation),
        standard_rating: listed_rating("standard_rating", "standard_k")?,
        rapid_rating: listed_rating("rapid_rating", "rapid_k")?,
        blitz_rating: listed_rating("blitz_rating", "blitz_k")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_a_file_of_version_1() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("pallas.db");
        let connection = Connection::open(&file).unwrap();
        connection.execute_batch(FIRST_SCHEMA).unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        connection
            .execute(
                "INSERT INTO tournaments VALUES (1, ?1)",
                [include_str!("../../tests/fixtures/tournament_v1.json")],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO players (id, first_name, last_name) VALUES (1, 'Ana', 'Ruiz')",
                [],
            )
            .unwrap();
        drop(connection);

        // The second time there is nothing left to change
        for _ in 0..2 {
            let database = Database::open(&file).unwrap();
            let tournament = &database.tournaments().unwrap()[0];
            let codes: Vec<String> = tournament
                .config()
                .tie_breaks
                .iter()
                .map(|tie_break| tie_break.code())
                .collect();
            assert_eq!(codes, ["BH/C1", "BH", "DE", "WIN"]);

            let player = &database.players().unwrap()[0];
            assert_eq!(player.last_name, "Ruiz");
            assert_eq!((player.sex, player.birth), (None, None));
        }
    }
}
