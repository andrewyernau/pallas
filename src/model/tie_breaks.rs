//! The mandatory tie-breaks for individual tournaments (C.07, article 5, and the MTB26 annex).

use serde::{Deserialize, Serialize};

/// They are saved with their FIDE code, for instance `BH/C1/P`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub enum TieBreak {
    Buchholz(Cut, Forfeits),
    ForeBuchholz(Cut, Forfeits),
    AverageOpponentsBuchholz,
    AverageOpponentsForeBuchholz,
    SonnebornBerger(Cut, Forfeits),
    /// Only the opponents with half of the points or more count. The limit moves up or down by
    /// this number of half points.
    Koya(i8),
    DirectEncounter(Forfeits),
    /// Forfeit wins and byes included
    NumberOfWins,
    /// Only over the board
    GamesWon,
    GamesWithBlack,
    GamesWonWithBlack,
    ProgressiveScores(Cut),
    RoundsElectedToPlay,
    StandardPoints,
    PairingNumber(Order),
    AverageRatingOpponents(Cut),
    TournamentPerformance,
    PerfectPerformance,
    AveragePerformanceOpponents,
    AveragePerfectPerformanceOpponents,
    Rating(Order),
}

/// The values left out of a tie-break (article 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    None,
    /// Without the lowest value, or the first round in the progressive scores
    Lowest,
    LowestTwo,
    /// Without the lowest and the highest
    Median,
    /// Without the two lowest and the two highest
    MedianTwo,
}

/// What a forfeited game is for the tie-breaks (16.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forfeits {
    AsUnplayed,
    /// As a game against the scheduled opponent
    AsPlayed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The highest rating or the lowest pairing number goes first
    Usual,
    Reversed,
}

const LARGEST_KOYA_LIMIT: i8 = 4;

impl TieBreak {
    /// Every one, in the order in which they are offered.
    pub fn all() -> Vec<TieBreak> {
        const CUTS: [Cut; 5] = [
            Cut::None,
            Cut::Lowest,
            Cut::LowestTwo,
            Cut::Median,
            Cut::MedianTwo,
        ];
        const LOWEST_CUTS: [Cut; 3] = [Cut::None, Cut::Lowest, Cut::LowestTwo];
        let both = [Forfeits::AsUnplayed, Forfeits::AsPlayed];

        let mut all = Vec::new();
        for forfeits in both {
            all.extend(CUTS.map(|cut| TieBreak::Buchholz(cut, forfeits)));
        }
        for forfeits in both {
            all.extend(CUTS.map(|cut| TieBreak::ForeBuchholz(cut, forfeits)));
        }
        all.push(TieBreak::AverageOpponentsBuchholz);
        all.push(TieBreak::AverageOpponentsForeBuchholz);
        for forfeits in both {
            all.extend(LOWEST_CUTS.map(|cut| TieBreak::SonnebornBerger(cut, forfeits)));
        }
        all.extend((-LARGEST_KOYA_LIMIT..=LARGEST_KOYA_LIMIT).map(TieBreak::Koya));
        all.extend(both.map(TieBreak::DirectEncounter));
        all.extend([
            TieBreak::NumberOfWins,
            TieBreak::GamesWon,
            TieBreak::GamesWithBlack,
            TieBreak::GamesWonWithBlack,
        ]);
        all.extend(LOWEST_CUTS.map(TieBreak::ProgressiveScores));
        all.extend([
            TieBreak::RoundsElectedToPlay,
            TieBreak::StandardPoints,
            TieBreak::PairingNumber(Order::Usual),
            TieBreak::PairingNumber(Order::Reversed),
        ]);
        all.extend(CUTS.map(TieBreak::AverageRatingOpponents));
        all.extend([
            TieBreak::TournamentPerformance,
            TieBreak::PerfectPerformance,
            TieBreak::AveragePerformanceOpponents,
            TieBreak::AveragePerfectPerformanceOpponents,
            TieBreak::Rating(Order::Usual),
            TieBreak::Rating(Order::Reversed),
        ]);
        all
    }

    /// The ones that come from Buchholz must not be used in a round robin (C.07, 8).
    pub fn is_valid_in_round_robin(self) -> bool {
        !matches!(
            self,
            TieBreak::Buchholz(..)
                | TieBreak::ForeBuchholz(..)
                | TieBreak::AverageOpponentsBuchholz
                | TieBreak::AverageOpponentsForeBuchholz
        )
    }

    /// The code that FIDE uses in the tournament files.
    pub fn code(self) -> String {
        match self {
            TieBreak::Buchholz(cut, forfeits) => format!("BH{}{}", cut.code(), forfeits.code()),
            TieBreak::ForeBuchholz(cut, forfeits) => format!("FB{}{}", cut.code(), forfeits.code()),
            TieBreak::AverageOpponentsBuchholz => "AOB".to_string(),
            TieBreak::AverageOpponentsForeBuchholz => "AOB/F".to_string(),
            TieBreak::SonnebornBerger(cut, forfeits) => {
                format!("SB{}{}", cut.code(), forfeits.code())
            }
            TieBreak::Koya(0) => "KS".to_string(),
            TieBreak::Koya(limit) => format!("KS/L{limit:+}"),
            TieBreak::DirectEncounter(forfeits) => format!("DE{}", forfeits.code()),
            TieBreak::NumberOfWins => "WIN".to_string(),
            TieBreak::GamesWon => "WON".to_string(),
            TieBreak::GamesWithBlack => "BPG".to_string(),
            TieBreak::GamesWonWithBlack => "BWG".to_string(),
            TieBreak::ProgressiveScores(cut) => format!("PS{}", cut.code()),
            TieBreak::RoundsElectedToPlay => "REP".to_string(),
            TieBreak::StandardPoints => "STD".to_string(),
            TieBreak::PairingNumber(order) => format!("TPN{}", order.code()),
            TieBreak::AverageRatingOpponents(cut) => format!("ARO{}", cut.code()),
            TieBreak::TournamentPerformance => "TPR".to_string(),
            TieBreak::PerfectPerformance => "PTP".to_string(),
            TieBreak::AveragePerformanceOpponents => "APRO".to_string(),
            TieBreak::AveragePerfectPerformanceOpponents => "APPO".to_string(),
            TieBreak::Rating(order) => format!("RTNG{}", order.code()),
        }
    }

    pub fn from_code(code: &str) -> Option<TieBreak> {
        TieBreak::all()
            .into_iter()
            .find(|tie_break| tie_break.code().eq_ignore_ascii_case(code))
    }

    /// These must not be used when there are unrated players (C.07, article 10)
    pub fn needs_ratings(self) -> bool {
        matches!(
            self,
            TieBreak::AverageRatingOpponents(_)
                | TieBreak::TournamentPerformance
                | TieBreak::PerfectPerformance
                | TieBreak::AveragePerformanceOpponents
                | TieBreak::AveragePerfectPerformanceOpponents
                | TieBreak::Rating(_)
        )
    }
}

impl Cut {
    fn code(self) -> &'static str {
        match self {
            Cut::None => "",
            Cut::Lowest => "/C1",
            Cut::LowestTwo => "/C2",
            Cut::Median => "/M1",
            Cut::MedianTwo => "/M2",
        }
    }

    pub fn lowest(self) -> usize {
        match self {
            Cut::None => 0,
            Cut::Lowest | Cut::Median => 1,
            Cut::LowestTwo | Cut::MedianTwo => 2,
        }
    }

    pub fn highest(self) -> usize {
        match self {
            Cut::None | Cut::Lowest | Cut::LowestTwo => 0,
            Cut::Median => 1,
            Cut::MedianTwo => 2,
        }
    }
}

impl Forfeits {
    fn code(self) -> &'static str {
        match self {
            Forfeits::AsUnplayed => "",
            Forfeits::AsPlayed => "/P",
        }
    }
}

impl Order {
    fn code(self) -> &'static str {
        match self {
            Order::Usual => "",
            Order::Reversed => "/R",
        }
    }
}

impl From<TieBreak> for String {
    fn from(tie_break: TieBreak) -> String {
        tie_break.code()
    }
}

impl TryFrom<String> for TieBreak {
    type Error = String;

    fn try_from(code: String) -> Result<Self, Self::Error> {
        TieBreak::from_code(&code).ok_or_else(|| format!("unknown tie-break {code}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The individual codes of the MTB26 annex. KS/Lx stands for any limit.
    #[test]
    fn has_every_mandatory_code() {
        let mandatory = "DE DE/P BPG BWG REP STD SB SB/C1 SB/C2 SB/P SB/C1/P SB/C2/P ARO ARO/C1 \
             ARO/C2 ARO/M1 ARO/M2 TPR PTP APRO APPO RTNG RTNG/R WIN WON PS PS/C1 PS/C2 TPN TPN/R \
             BH BH/C1 BH/C2 BH/M1 BH/M2 BH/P BH/C1/P BH/C2/P BH/M1/P BH/M2/P FB FB/C1 FB/C2 FB/M1 \
             FB/M2 FB/P FB/C1/P FB/C2/P FB/M1/P FB/M2/P AOB AOB/F KS KS/L+1 KS/L-1";
        for code in mandatory.split_whitespace() {
            assert_eq!(TieBreak::from_code(code).unwrap().code(), code);
        }
        assert_eq!(TieBreak::from_code("BH/C9"), None);
    }
}
