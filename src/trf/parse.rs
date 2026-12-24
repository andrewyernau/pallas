//! Reads the lines of the file, without looking yet at whether they agree with each other.

use std::str::FromStr;

use super::TrfError;
use crate::common::date::Date;
use crate::model::players::{Birth, Rating, Sex, Title};
use crate::model::rounds::{ByeKind, Color, RoundNumber};
use crate::model::tie_breaks::TieBreak;
use crate::model::tournaments::{GameCategory, HalfPoints, ScoringSystem, TimeControl};

const MAXIMUM_ROUNDS: usize = 99;

/// What the file says. Older files leave out a lot of it.
#[derive(Debug)]
pub struct TrfFile {
    pub(super) name: String,
    pub(super) city: String,
    pub(super) federation: String,
    pub(super) chief_arbiter: String,
    pub(super) deputy_arbiters: Vec<String>,
    pub(super) round_dates: Vec<Date>,
    pub(super) start_date: Date,
    pub(super) end_date: Option<Date>,
    pub(super) number_of_rounds: Option<u8>,
    pub(super) initial_color: Option<Color>,
    pub(super) scoring: ScoringSystem,
    pub(super) pairing_allocated_bye: Option<HalfPoints>, // None = the same as a win
    pub(super) system: Option<String>,
    pub(super) tie_breaks: Vec<TieBreak>,
    pub(super) time_control: TimeControl,
    pub(super) players: Vec<PlayerLine>,
    pub(super) byes: Vec<ByeLine>,
    pub(super) virtual_points: Vec<VirtualPoints>,
}

#[derive(Debug)]
pub(super) struct PlayerLine {
    pub number: u16,
    pub sex: Option<Sex>,
    pub title: Option<Title>,
    pub last_name: String,
    pub first_name: String,
    pub rating: Option<Rating>,
    pub federation: Option<String>,
    pub fide_id: Option<u32>,
    pub birth: Option<Birth>,
    pub points: Option<HalfPoints>,
    pub rank: Option<usize>,
    pub cells: Vec<Cell>,
}

/// What a player did in a round
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cell {
    Game {
        opponent: u16,
        color: Color,
        /// The character of the file. None = not finished yet
        result: Option<char>,
    },
    Bye(ByeKind),
}

#[derive(Debug)]
pub(super) struct ByeLine {
    pub kind: ByeKind,
    pub round: RoundNumber,
    pub players: Vec<u16>,
}

/// Points for all the players and rounds from the first to the last one
#[derive(Debug)]
pub(super) struct VirtualPoints {
    pub points: HalfPoints,
    pub first_round: usize,
    pub last_round: usize,
    pub first_player: u16,
    pub last_player: u16,
}

impl TrfFile {
    /// The name and the date are for the files that do not have them.
    pub fn parse(content: &[u8], default_name: &str, default_date: Date) -> Result<Self, TrfError> {
        let mut file = TrfFile {
            name: default_name.to_string(),
            city: String::new(),
            federation: String::new(),
            chief_arbiter: String::new(),
            deputy_arbiters: Vec::new(),
            round_dates: Vec::new(),
            start_date: default_date,
            end_date: None,
            number_of_rounds: None,
            initial_color: None,
            scoring: ScoringSystem::CLASSIC,
            pairing_allocated_bye: None,
            system: None,
            tie_breaks: Vec::new(),
            time_control: TimeControl {
                category: GameCategory::Standard,
                base_minutes: 90,
                increment_seconds: 30,
            },
            players: Vec::new(),
            byes: Vec::new(),
            virtual_points: Vec::new(),
        };
        // Lines end with CR, but there are files with LF and with both
        let text = decode(content).replace("\r\n", "\n").replace('\r', "\n");
        for (index, line) in text.lines().enumerate() {
            file.read_line(&Line {
                number: index + 1,
                characters: line.trim_end().chars().collect(),
            })?;
        }
        Ok(file)
    }

    fn read_line(&mut self, line: &Line) -> Result<(), TrfError> {
        let value = line.after(5);
        match line.field(1, 3).as_str() {
            "001" => self.players.push(player(line)?),
            "012" if !value.is_empty() => self.name = value,
            "022" => self.city = value,
            "032" => self.federation = value,
            "102" => self.chief_arbiter = value,
            "112" if !value.is_empty() => self.deputy_arbiters.push(value),
            // The older files write the dates in many ways, and they are not worth an error
            "042" => self.start_date = date(&value).unwrap_or(self.start_date),
            "052" => self.end_date = date(&value),
            "132" => self.round_dates = round_dates(line),
            "142" | "XXR" => self.number_of_rounds = Some(line.parse(&value)?),
            "152" => self.initial_color = Some(initial_color(&value).ok_or(line.invalid())?),
            // It can have other options of the program that made the file
            "XXC" => {
                let color = value.split_whitespace().find_map(initial_color);
                self.initial_color = color.or(self.initial_color);
            }
            "162" => self.read_scoring(line)?,
            "192" if !value.is_empty() => self.system = Some(value),
            "202" => self.tie_breaks = tie_breaks(&value)?,
            "212" => {
                // It says how the players are sorted, so the points must go first
                let codes = value.strip_prefix("PTS").ok_or(line.invalid())?;
                self.tie_breaks = tie_breaks(codes)?;
            }
            "222" => self.time_control = time_control(&value).ok_or(line.invalid())?,
            "240" => self.byes.push(byes(line)?),
            "250" => self.virtual_points.push(VirtualPoints {
                points: line.points(10)?,
                first_round: line.parse(&line.field(15, 17))?,
                last_round: line.parse(&line.field(19, 21))?,
                first_player: line.parse(&line.field(23, 26))?,
                last_player: line.parse(&line.field(28, 31))?,
            }),
            "XXA" => self.read_points_of_player(line)?,
            "013" | "260" | "299" | "310" | "XXP" | "XXZ" => {
                return Err(TrfError::UnsupportedRecord(line.number));
            }
            _ => {} // comments and data that Pallas does not need
        }
        Ok(())
    }

    fn read_scoring(&mut self, line: &Line) -> Result<(), TrfError> {
        for position in (6..=line.characters.len()).step_by(9) {
            let symbol = line.field(position, position);
            if symbol.is_empty() {
                continue;
            }
            let points = line.points(position + 1)?;
            match symbol.as_str() {
                "W" => self.scoring.win = points,
                "D" => self.scoring.draw = points,
                "L" => self.scoring.loss = points,
                "P" => self.pairing_allocated_bye = Some(points),
                "A" if points == 0 => {}
                "X" => {} // points of a game without result, which here has none yet
                _ => return Err(TrfError::UnsupportedRecord(line.number)),
            }
        }
        Ok(())
    }

    /// The virtual points before 2026, with the player and then the points of each round.
    fn read_points_of_player(&mut self, line: &Line) -> Result<(), TrfError> {
        let player = line.parse(&line.field(5, 8))?;
        for (index, position) in (10..=line.characters.len()).step_by(5).enumerate() {
            self.virtual_points.push(VirtualPoints {
                points: line.points(position)?,
                first_round: index + 1,
                last_round: index + 1,
                first_player: player,
                last_player: player,
            });
        }
        Ok(())
    }
}

struct Line {
    number: usize,
    characters: Vec<char>,
}

impl Line {
    /// The text between two positions, both included and starting at 1 as in the document. It is
    /// empty when the line is shorter.
    fn field(&self, first: usize, last: usize) -> String {
        let last = last.min(self.characters.len());
        let characters = self.characters.get(first - 1..last).unwrap_or(&[]);
        characters.iter().collect::<String>().trim().to_string()
    }

    fn after(&self, first: usize) -> String {
        self.field(first, self.characters.len())
    }

    fn invalid(&self) -> TrfError {
        TrfError::InvalidLine(self.number)
    }

    fn parse<T: FromStr>(&self, text: &str) -> Result<T, TrfError> {
        text.parse().map_err(|_| self.invalid())
    }

    /// Empty and zero both mean that there is none.
    fn optional_number(&self, first: usize, last: usize) -> Result<Option<u32>, TrfError> {
        let text = self.field(first, last);
        if text.is_empty() {
            return Ok(None);
        }
        let number = self.parse(&text)?;
        Ok((number != 0).then_some(number))
    }

    /// Points written as `11.5`, from that position.
    fn points(&self, first: usize) -> Result<HalfPoints, TrfError> {
        let points: f64 = self.parse(&self.field(first, first + 3))?;
        let half_points = points * 2.0;
        if !(0.0..200.0).contains(&half_points) || half_points.fract() != 0.0 {
            return Err(self.invalid());
        }
        Ok(half_points as HalfPoints)
    }
}

/// The document does not say the encoding. The files of older programs are not in UTF-8.
fn decode(content: &[u8]) -> String {
    match std::str::from_utf8(content) {
        Ok(text) => text.trim_start_matches('\u{feff}').to_string(),
        Err(_) => content.iter().map(|&byte| char::from(byte)).collect(), // Latin-1
    }
}

fn player(line: &Line) -> Result<PlayerLine, TrfError> {
    let name = line.field(15, 47);
    let (last_name, first_name) = name.split_once(',').unwrap_or((&name, ""));
    let rating = line.optional_number(49, 52)?;
    let federation = line.field(54, 56);
    let mut cells = Vec::new();
    for position in (92..=line.characters.len()).step_by(10) {
        cells.push(cell(line, position)?);
    }
    let number = line.parse(&line.field(5, 8))?;
    if number == 0 || cells.len() > MAXIMUM_ROUNDS {
        return Err(line.invalid());
    }
    Ok(PlayerLine {
        number,
        sex: match line.field(10, 10).to_lowercase().as_str() {
            "m" => Some(Sex::Male),
            "w" | "f" => Some(Sex::Female),
            _ => None,
        },
        title: Title::from_abbreviation(&line.field(11, 13).to_uppercase()),
        last_name: last_name.trim().to_string(),
        first_name: first_name.trim().to_string(),
        rating: rating.map(|rating| Rating(rating as u16)), // four digits always fit
        federation: (!federation.is_empty()).then_some(federation),
        fide_id: line.optional_number(58, 68)?,
        birth: Birth::parse(&line.field(70, 79)),
        points: if line.field(81, 84).is_empty() {
            None
        } else {
            Some(line.points(81)?)
        },
        rank: line.optional_number(86, 89)?.map(|rank| rank as usize),
        cells,
    })
}

fn cell(line: &Line, position: usize) -> Result<Cell, TrfError> {
    let opponent = line.optional_number(position, position + 3)?;
    let color = line.field(position + 5, position + 5).to_lowercase();
    let result = line.field(position + 7, position + 7).to_uppercase();
    let Some(opponent) = opponent else {
        return match result.as_str() {
            "U" => Ok(Cell::Bye(ByeKind::PairingAllocated)),
            "H" => Ok(Cell::Bye(ByeKind::HalfPoint)),
            "Z" | "-" | "" => Ok(Cell::Bye(ByeKind::ZeroPoint)),
            _ => Err(TrfError::UnsupportedResult(line.number)),
        };
    };
    let color = match color.as_str() {
        "w" => Color::White,
        "b" => Color::Black,
        _ => return Err(line.invalid()),
    };
    let result = match result.as_str() {
        "" => None,
        "1" => Some('1'),
        "=" => Some('='),
        "0" => Some('0'),
        "+" => Some('+'),
        "-" => Some('-'),
        _ => return Err(TrfError::UnsupportedResult(line.number)),
    };
    Ok(Cell::Game {
        opponent: opponent as u16, // four digits always fit
        color,
        result,
    })
}

fn byes(line: &Line) -> Result<ByeLine, TrfError> {
    let kind = match line.field(5, 5).to_uppercase().as_str() {
        "H" => ByeKind::HalfPoint,
        "Z" => ByeKind::ZeroPoint,
        "F" => return Err(TrfError::UnsupportedResult(line.number)),
        _ => return Err(line.invalid()),
    };
    let players = line.after(11);
    let players = players.split_whitespace().map(|number| line.parse(number));
    Ok(ByeLine {
        kind,
        round: line.parse(&line.field(7, 9))?,
        players: players.collect::<Result<_, _>>()?,
    })
}

fn initial_color(text: &str) -> Option<Color> {
    match text.to_uppercase().as_str() {
        "W" | "WHITE1" => Some(Color::White),
        "B" | "BLACK1" => Some(Color::Black),
        _ => None,
    }
}

fn tie_breaks(codes: &str) -> Result<Vec<TieBreak>, TrfError> {
    let codes = codes.split(',').map(str::trim);
    codes
        .filter(|code| !code.is_empty())
        .map(|code| {
            TieBreak::from_code(code).ok_or_else(|| TrfError::UnsupportedTieBreak(code.to_string()))
        })
        .collect()
}

/// Year, month and day with any separator.
fn date(text: &str) -> Option<Date> {
    let mut numbers = text.split(|character: char| !character.is_ascii_digit());
    let year = numbers.next()?.parse().ok()?;
    let month = numbers.next()?.parse().ok()?;
    let day = numbers.next()?.parse().ok()?;
    if year < 1000 {
        return None; // it does not start with the year
    }
    Date::new(year, month, day)
}

/// They have two digits for the year. All of them are needed, because each one is for a round.
fn round_dates(line: &Line) -> Vec<Date> {
    let positions = (92..=line.characters.len()).step_by(10);
    let dates =
        positions.map(|position| date(&format!("20{}", line.field(position, position + 7))));
    dates.collect::<Option<_>>().unwrap_or_default()
}

/// Pallas has a single period, so the time of all of them is added up. `40/6000+30:900+30` is
/// 6900 seconds and 30 for each move.
fn time_control(text: &str) -> Option<TimeControl> {
    let mut seconds: u64 = 0;
    let mut increment: u16 = 0;
    for period in text.split(':') {
        let time = period.split_once('/').map_or(period, |(_, time)| time);
        let (base, added) = time.split_once('+').unwrap_or((time, "0"));
        let base: u32 = base.trim().parse().ok()?;
        seconds += u64::from(base);
        increment = added.trim().parse().ok()?;
    }
    // The category depends on the time for 60 moves
    let category = match seconds + 60 * u64::from(increment) {
        0..=600 => GameCategory::Blitz,
        601..3600 => GameCategory::Rapid,
        _ => GameCategory::Standard,
    };
    Some(TimeControl {
        category,
        base_minutes: u16::try_from(seconds / 60).ok()?,
        increment_seconds: increment,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_time_controls_of_the_document() {
        let read = |text| {
            let control = time_control(text)?;
            Some((
                control.category,
                control.base_minutes,
                control.increment_seconds,
            ))
        };
        assert_eq!(read("5400+30"), Some((GameCategory::Standard, 90, 30)));
        assert_eq!(
            read("40/6000+30:900+30"),
            Some((GameCategory::Standard, 115, 30))
        );
        assert_eq!(read("600+5"), Some((GameCategory::Rapid, 10, 5)));
        assert_eq!(read("180+2"), Some((GameCategory::Blitz, 3, 2)));
        assert_eq!(read("W300-B240"), None);
    }

    #[test]
    fn reads_dates_that_start_with_the_year() {
        assert_eq!(date("2026/12/24"), Date::new(2026, 12, 24));
        assert_eq!(date("2026.12.24"), Date::new(2026, 12, 24));
        assert_eq!(date("24/12/2026"), None);
        assert_eq!(date(""), None);
    }
}
