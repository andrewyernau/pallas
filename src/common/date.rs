use std::fmt;

use serde::{Deserialize, Serialize};

/// The field order matters: the derived ordering compares year first, then month...
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Date {
    year: u32, // Only logical date, no need to use BC
    month: u8,
    day: u8,

    hour: u8,
    minute: u8,
    second: u8,
}

impl Date {
    /// A date at 00:00:00. None if the day does not exist (30/02, 31/04...).
    pub fn new(year: u32, month: u8, day: u8) -> Option<Date> {
        if day == 0 || day > days_in_month(year, month) {
            return None;
        }
        Some(Date {
            year,
            month,
            day,
            hour: 0,
            minute: 0,
            second: 0,
        })
    }

    pub fn at(self, hour: u8, minute: u8, second: u8) -> Option<Date> {
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
        Some(Date {
            hour,
            minute,
            second,
            ..self
        })
    }

    /// The day after, at the same time.
    pub fn next_day(self) -> Date {
        let Date {
            year, month, day, ..
        } = self;
        let (year, month, day) = if day < days_in_month(year, month) {
            (year, month, day + 1)
        } else if month < 12 {
            (year, month + 1, 1)
        } else {
            (year + 1, 1, 1)
        };
        Date {
            year,
            month,
            day,
            ..self
        }
    }

    pub fn year(&self) -> u32 {
        self.year
    }

    pub fn month(&self) -> u8 {
        self.month
    }

    pub fn day(&self) -> u8 {
        self.day
    }
}

fn days_in_month(year: u32, month: u8) -> u8 {
    let is_leap_year =
        (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year => 29,
        2 => 28,
        _ => 0,
    }
}

/// 2030/05/18 - 11:30:00
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}/{:02}/{:02} - {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_days_that_do_not_exist() {
        assert!(Date::new(2028, 2, 29).is_some());
        assert!(Date::new(2027, 2, 29).is_none());
        assert!(Date::new(2027, 4, 31).is_none());
        assert!(Date::new(2027, 13, 1).is_none());
        assert!(Date::new(2027, 1, 0).is_none());
    }

    #[test]
    fn goes_to_the_next_day() {
        let next = |year, month, day| Date::new(year, month, day).unwrap().next_day();
        assert_eq!(Some(next(2026, 12, 24)), Date::new(2026, 12, 25));
        assert_eq!(Some(next(2028, 2, 28)), Date::new(2028, 2, 29));
        assert_eq!(Some(next(2027, 4, 30)), Date::new(2027, 5, 1));
        assert_eq!(Some(next(2026, 12, 31)), Date::new(2027, 1, 1));
    }

    #[test]
    fn formats_and_compares() {
        let morning = Date::new(2030, 5, 18).unwrap().at(11, 30, 0).unwrap();
        assert_eq!(morning.to_string(), "2030/05/18 - 11:30:00");
        assert!(morning > Date::new(2030, 5, 18).unwrap());
        assert!(morning < Date::new(2030, 6, 1).unwrap());
    }
}
