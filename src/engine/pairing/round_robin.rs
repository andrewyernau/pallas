//! Pairings of a round robin with the Berger tables (C.05, annex 1).

use crate::model::tournaments::PairingSystem;

/// Rounds that a round robin needs. With an odd number of players there is one more, because in
/// each round somebody rests.
pub fn number_of_rounds(players: usize, system: PairingSystem) -> usize {
    if players < 2 {
        return 0;
    }
    rounds_of_cycle(players) * system.cycles()
}

fn rounds_of_cycle(players: usize) -> usize {
    table_size(players) - 1
}

/// The tables are for an even number of players. If it is odd, whoever plays against the last
/// number rests.
fn table_size(players: usize) -> usize {
    players + players % 2
}

/// The pairing numbers of White and Black in each board. The rounds start at 1.
pub fn pairs(players: usize, round: usize, system: PairingSystem) -> Vec<(usize, usize)> {
    let cycle = rounds_of_cycle(players);
    if round > cycle {
        let first_cycle = berger_table(players, round - cycle);
        return first_cycle.into_iter().map(|(w, b)| (b, w)).collect();
    }
    // The last two rounds of the first cycle change places, so that nobody has the same color
    // three times in a row
    let has_second_cycle = system.cycles() == 2;
    let round = if has_second_cycle && cycle > 1 && round == cycle {
        cycle - 1
    } else if has_second_cycle && cycle > 1 && round == cycle - 1 {
        cycle
    } else {
        round
    };
    berger_table(players, round)
}

/// One round of the table. The last number plays against `first`, and the others play in pairs
/// that go away from it on both sides, as if they were sitting in a circle.
fn berger_table(players: usize, round: usize) -> Vec<(usize, usize)> {
    let last = table_size(players);
    let circle = last - 1;
    let is_odd_round = round % 2 == 1;
    let first = if is_odd_round {
        round.div_ceil(2)
    } else {
        (round + 1 + circle) / 2
    };

    let mut pairs = Vec::new();
    let somebody_rests = players < last;
    if !somebody_rests {
        pairs.push(if is_odd_round {
            (first, last)
        } else {
            (last, first)
        });
    }
    for distance in 1..last / 2 {
        let after = (first + distance - 1) % circle + 1;
        let before = (first + circle - distance - 1) % circle + 1;
        pairs.push((after, before));
    }
    pairs
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// The tables of the annex, from 3 or 4 players to 15 or 16.
    #[test]
    fn follows_the_published_tables() {
        let mut players = 0;
        for line in include_str!("../../../tests/fixtures/berger_tables.txt").lines() {
            if let Some(number) = line.strip_prefix("players ") {
                players = number.parse().unwrap();
                continue;
            }
            let (round, published) = line.split_once(' ').unwrap();
            let round = round.parse().unwrap();
            let published: Vec<(usize, usize)> = published
                .split(' ')
                .map(|pair| {
                    let (white, black) = pair.split_once('-').unwrap();
                    (white.parse().unwrap(), black.parse().unwrap())
                })
                .collect();
            let system = PairingSystem::RoundRobin;
            assert_eq!(pairs(players, round, system), published);

            // With one player less, whoever was going to play against the last one rests
            let without_last: Vec<(usize, usize)> = published
                .into_iter()
                .filter(|pair| pair.0 != players && pair.1 != players)
                .collect();
            assert_eq!(pairs(players - 1, round, system), without_last);
        }
        assert_eq!(players, 16);
    }

    #[test]
    fn everybody_meets_everybody_with_balanced_colors() {
        for players in 2..=60 {
            for system in [PairingSystem::RoundRobin, PairingSystem::DoubleRoundRobin] {
                let mut games = HashMap::new();
                let mut colors = vec![String::new(); players + 1];
                for round in 1..=number_of_rounds(players, system) {
                    for (white, black) in pairs(players, round, system) {
                        *games.entry((white, black)).or_insert(0) += 1;
                        colors[white].push('w');
                        colors[black].push('b');
                    }
                }
                for one in 1..=players {
                    for other in one + 1..=players {
                        let count = |pair| games.get(&pair).copied().unwrap_or(0);
                        let (first, second) = (count((one, other)), count((other, one)));
                        match system {
                            PairingSystem::DoubleRoundRobin => assert_eq!((first, second), (1, 1)),
                            _ => assert_eq!(first + second, 1),
                        }
                    }
                }
                for colors in &colors[1..] {
                    let whites = colors.matches('w').count();
                    assert!(whites.abs_diff(colors.len() - whites) <= 1);
                    assert!(!colors.contains("www") && !colors.contains("bbb"));
                }
            }
        }
    }
}
