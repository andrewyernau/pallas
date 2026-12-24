//! The rating list that FIDE publishes every month, with about two million players.
//!
//! It has its own SQLite file, apart from the tournaments, because it is large and it can always
//! be downloaded again. Importing a list replaces the previous one.

use std::fmt;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use zip::ZipArchive;

use crate::model::players::{Birth, ListedRating, Player, Rating, Sex, Title};

const SCHEMA: &str = "
    PRAGMA journal_mode = OFF;
    PRAGMA synchronous = OFF;
    CREATE TABLE players (
        fide_id INTEGER PRIMARY KEY,
        name TEXT NOT NULL COLLATE NOCASE,
        federation TEXT NOT NULL,
        sex TEXT NOT NULL,
        title TEXT NOT NULL,
        birth_year INTEGER NOT NULL,
        standard_rating INTEGER NOT NULL, standard_k INTEGER NOT NULL,
        rapid_rating INTEGER NOT NULL, rapid_k INTEGER NOT NULL,
        blitz_rating INTEGER NOT NULL, blitz_k INTEGER NOT NULL
    );
    BEGIN;
";

/// A player as FIDE has them in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedPlayer {
    pub fide_id: u32,
    pub last_name: String,
    pub first_name: String,
    pub federation: String,
    pub sex: Option<Sex>,
    pub title: Option<Title>,
    pub birth_year: Option<u16>,
    pub standard_rating: Option<ListedRating>,
    pub rapid_rating: Option<ListedRating>,
    pub blitz_rating: Option<ListedRating>,
}

impl ListedPlayer {
    /// Everything but the name, which the arbiter may have written better, with accents. A
    /// rating that is not in the list stays, because it can come from a national federation.
    pub fn update(&self, player: &mut Player) {
        player.fide_id = Some(self.fide_id);
        player.federation = Some(self.federation.clone());
        player.title = self.title;
        player.sex = self.sex.or(player.sex);
        // The whole date is better than the year
        player.birth = player.birth.or(self.birth_year.map(Birth::Year));
        player.standard_rating = self.standard_rating.or(player.standard_rating);
        player.rapid_rating = self.rapid_rating.or(player.rapid_rating);
        player.blitz_rating = self.blitz_rating.or(player.blitz_rating);
    }
}

#[derive(Debug)]
pub enum RatingListError {
    File(std::io::Error),
    Zip(zip::result::ZipError),
    Sqlite(rusqlite::Error),
    /// The file is not the combined list of FIDE in text
    NotARatingList,
    InvalidLine(usize),
}

impl fmt::Display for RatingListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RatingListError::File(error) => error.fmt(f),
            RatingListError::Zip(error) => error.fmt(f),
            RatingListError::Sqlite(error) => error.fmt(f),
            RatingListError::NotARatingList => write!(f, "it is not a FIDE rating list"),
            RatingListError::InvalidLine(line) => write!(f, "line {line} is not valid"),
        }
    }
}

impl std::error::Error for RatingListError {}

impl From<std::io::Error> for RatingListError {
    fn from(error: std::io::Error) -> Self {
        RatingListError::File(error)
    }
}

impl From<zip::result::ZipError> for RatingListError {
    fn from(error: zip::result::ZipError) -> Self {
        RatingListError::Zip(error)
    }
}

impl From<rusqlite::Error> for RatingListError {
    fn from(error: rusqlite::Error) -> Self {
        RatingListError::Sqlite(error)
    }
}

/// The list that is imported now, if there is one. The file is only open while it is used, so
/// that it can be replaced.
#[derive(Debug, Clone)]
pub struct RatingList {
    file: PathBuf,
}

impl RatingList {
    pub fn new(file: PathBuf) -> Self {
        RatingList { file }
    }

    /// Reads the file downloaded from FIDE, compressed or not, and returns how many players it
    /// has. If something fails, the previous list stays.
    pub fn import(&self, source: &Path) -> Result<usize, RatingListError> {
        let mut file = File::open(source)?;
        let mut signature = Vec::new();
        file.by_ref().take(2).read_to_end(&mut signature)?;
        file.rewind()?;

        let unfinished = self.file.with_extension("unfinished");
        if unfinished.exists() {
            std::fs::remove_file(&unfinished)?;
        }
        let players = if signature == b"PK" {
            let mut archive = ZipArchive::new(file)?;
            write_list(&unfinished, BufReader::new(archive.by_index(0)?))?
        } else {
            write_list(&unfinished, BufReader::new(file))?
        };
        std::fs::rename(&unfinished, &self.file)?;
        Ok(players)
    }

    /// The first players whose last name starts with the text and, if there is also a first
    /// name, those who have it. The capital letters and the accents do not matter.
    pub fn search(
        &self,
        last_name: &str,
        first_name: &str,
        limit: usize,
    ) -> Result<Vec<ListedPlayer>, RatingListError> {
        let Some(connection) = self.open()? else {
            return Ok(Vec::new());
        };
        let start = without_accents(last_name.trim());
        let first_name = without_accents(first_name.trim());
        // Any text goes before a tilde, because the list only has ASCII letters
        let mut statement = connection.prepare(
            "SELECT * FROM players
             WHERE name >= ?1 AND name < ?1 || '~' AND (?2 = '' OR instr(lower(name), ?2) > 0)
             ORDER BY name LIMIT ?3",
        )?;
        let first_name = match first_name.as_str() {
            "" => String::new(),
            name => format!(", {}", name.to_lowercase()),
        };
        let players = statement
            .query_map(params![start, first_name, limit as i64], read_player)?
            .collect::<Result<_, _>>()?;
        Ok(players)
    }

    pub fn player(&self, fide_id: u32) -> Result<Option<ListedPlayer>, RatingListError> {
        let Some(connection) = self.open()? else {
            return Ok(None);
        };
        let sql = "SELECT * FROM players WHERE fide_id = ?1";
        Ok(connection
            .query_row(sql, [fide_id], read_player)
            .optional()?)
    }

    fn open(&self) -> Result<Option<Connection>, RatingListError> {
        if !self.file.exists() {
            return Ok(None);
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY;
        Ok(Some(Connection::open_with_flags(&self.file, flags)?))
    }
}

fn write_list(file: &Path, mut text: impl BufRead) -> Result<usize, RatingListError> {
    let mut line = Vec::new();
    text.read_until(b'\n', &mut line)?;
    let columns = Columns::find(&String::from_utf8_lossy(&line))?;

    let connection = Connection::open(file)?;
    connection.execute_batch(SCHEMA)?;
    let mut insert = connection.prepare("INSERT INTO players VALUES (?,?,?,?,?,?,?,?,?,?,?,?)")?;
    let mut players = 0;
    loop {
        line.clear();
        if text.read_until(b'\n', &mut line)? == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&line);
        if line.trim().is_empty() {
            continue;
        }
        let number = players + 2; // the first line has the titles
        let player = columns
            .read(&line)
            .ok_or(RatingListError::InvalidLine(number))?;
        let [standard, rapid, blitz] = player.ratings;
        insert.execute(params![
            player.fide_id,
            player.name,
            player.federation,
            player.sex,
            player.title,
            player.birth_year,
            standard.0,
            standard.1,
            rapid.0,
            rapid.1,
            blitz.0,
            blitz.1,
        ])?;
        players += 1;
    }
    if players == 0 {
        return Err(RatingListError::NotARatingList);
    }
    connection.execute_batch("CREATE INDEX players_by_name ON players (name); COMMIT;")?;
    Ok(players)
}

/// Where each column starts. The titles of the first line say it.
struct Columns {
    name: usize,
    federation: usize,
    sex: usize,
    title: usize,
    woman_title: usize,
    ratings: usize,
}

/// A line of the file. The ratings go with their K, and zero means that there is none.
struct ListLine<'a> {
    fide_id: u32,
    name: &'a str,
    federation: &'a str,
    sex: &'a str,
    title: &'a str,
    birth_year: u16,
    ratings: [(u16, u8); 3],
}

impl Columns {
    fn find(titles: &str) -> Result<Self, RatingListError> {
        let find = |title| titles.find(title).ok_or(RatingListError::NotARatingList);
        // The lists of a single category do not have these columns
        find("RRtng")?;
        find("BRtng")?;
        Ok(Columns {
            name: find("Name")?,
            federation: find("Fed")?,
            sex: find("Sex")?,
            title: find("Tit")?,
            woman_title: find("WTit")?,
            ratings: find("SRtng")?,
        })
    }

    fn read<'a>(&self, line: &'a str) -> Option<ListLine<'a>> {
        let text = |start, end| line.get(start..end).map(str::trim);
        // Rating, games and K of each category, and then the year of birth. Some lines are moved
        // one place because of a long title, so these are not read by their position
        let numbers: Vec<&str> = line.get(self.ratings..)?.split_whitespace().collect();
        let rating = |first: usize| {
            let rating = numbers.get(first)?.parse().ok()?;
            let k_factor = numbers.get(first + 2)?.parse().ok()?;
            Some((rating, k_factor))
        };
        Some(ListLine {
            fide_id: text(0, self.name)?.parse().ok()?,
            name: text(self.name, self.federation)?,
            federation: text(self.federation, self.sex)?,
            sex: text(self.sex, self.title)?,
            title: text(self.title, self.woman_title)?,
            birth_year: numbers.get(9)?.parse().ok()?,
            ratings: [rating(0)?, rating(3)?, rating(6)?],
        })
    }
}

fn read_player(row: &Row) -> rusqlite::Result<ListedPlayer> {
    let rating = |rating: &str, k_factor: &str| -> rusqlite::Result<Option<ListedRating>> {
        let listed = ListedRating {
            rating: Rating(row.get(rating)?),
            k_factor: row.get(k_factor)?,
        };
        Ok((listed.rating.0 > 0).then_some(listed))
    };
    let name: String = row.get("name")?;
    let (last_name, first_name) = name.split_once(',').unwrap_or((&name, ""));
    let title: String = row.get("title")?;
    let sex: String = row.get("sex")?;
    let birth_year: u16 = row.get("birth_year")?;
    Ok(ListedPlayer {
        fide_id: row.get("fide_id")?,
        last_name: last_name.trim().to_string(),
        first_name: first_name.trim().to_string(),
        federation: row.get("federation")?,
        sex: match sex.as_str() {
            "M" => Some(Sex::Male),
            "F" => Some(Sex::Female),
            _ => None,
        },
        title: Title::from_abbreviation(&title),
        birth_year: (birth_year > 0).then_some(birth_year),
        standard_rating: rating("standard_rating", "standard_k")?,
        rapid_rating: rating("rapid_rating", "rapid_k")?,
        blitz_rating: rating("blitz_rating", "blitz_k")?,
    })
}

/// The list writes `Nunez` for Núñez.
fn without_accents(text: &str) -> String {
    text.nfd().filter(|&c| !is_combining_mark(c)).collect()
}
