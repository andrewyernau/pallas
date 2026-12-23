//! FIDE (Dutch) system, C.04.3. The [C..] marks are the criteria of article 2.
//!
//! The rules describe a search through every possible pairing of a bracket, keeping the best
//! one. That search is too slow for a real tournament, so the bracket is solved as a maximum
//! weight matching instead. The criteria, and then the order in which the rules generate the
//! candidates, become the weight of each pair, so the best matching is exactly the pairing that
//! the search would have chosen.
//!
//! Players are handled by their position in the ranking (score, then pairing number), so a
//! smaller index always means a higher ranked player.

use std::ops::Range;

use super::PairingError;
use super::card::{Float, PlayerCard, PreferenceStrength};
use super::color::color_of_higher;
use super::matching::{Graph, maximum_weight_matching};
use super::weight::{Weight, WeightBuilder};
use crate::model::rounds::Color;
use crate::model::tournaments::HalfPoints;

pub struct DutchPairing {
    /// (higher ranked, lower ranked)
    pub pairs: Vec<(usize, usize)>,
    pub bye: Option<usize>,
}

/// The cards must be sorted by score and pairing number.
pub fn pair(cards: &[PlayerCard]) -> Result<DutchPairing, PairingError> {
    let legal = legal_pairs(cards);
    let everybody: Vec<usize> = (0..cards.len()).collect();
    let bye_candidates = find_bye_candidates(cards, &legal, &everybody)?;

    let mut result = DutchPairing {
        pairs: Vec::new(),
        bye: None,
    };
    let mut moved_down: Vec<usize> = Vec::new();
    let mut scoregroups = scoregroups(cards).into_iter().peekable();

    while let Some(residents) = scoregroups.next() {
        let first_below = residents.end;
        let next = scoregroups
            .peek()
            .cloned()
            .unwrap_or(first_below..first_below);
        let bracket = Bracket {
            cards,
            legal: legal.clone(),
            bye_candidates: &bye_candidates,
            moved_down: std::mem::take(&mut moved_down),
            residents,
            below: next.end..cards.len(),
            next,
            look_at_everybody: false,
            downfloats_only_the_bye: false,
        };
        let pairs = bracket.solve();
        let is_paired = |player: usize| pairs.iter().any(|&(a, b)| a == player || b == player);
        moved_down = bracket
            .players()
            .filter(|&player| !is_paired(player))
            .collect();
        result.pairs.extend(pairs);
    }

    result.bye = moved_down.pop();
    Ok(result)
}

/// Positions of the players with the same score, from the highest score to the lowest.
fn scoregroups(cards: &[PlayerCard]) -> Vec<Range<usize>> {
    let mut groups = Vec::new();
    let mut start = 0;
    for group in cards.chunk_by(|a, b| a.pairing_score == b.pairing_score) {
        groups.push(start..start + group.len());
        start += group.len();
    }
    groups
}

/// [C1] and [C3]
fn legal_pairs(cards: &[PlayerCard]) -> Vec<Vec<bool>> {
    let can_meet = |a: &PlayerCard, b: &PlayerCard| {
        if a.id == b.id || a.opponents.contains(&b.id) {
            return false;
        }
        let same_absolute_preference = a.has_absolute_preference()
            && b.has_absolute_preference()
            && a.preference == b.preference;
        !same_absolute_preference || a.is_topscorer || b.is_topscorer
    };
    cards
        .iter()
        .map(|a| cards.iter().map(|b| can_meet(a, b)).collect())
        .collect()
}

/// [C2] and [C5]. With an odd number of players, those who can get the bye and have the lowest
/// score that allows everybody else to be paired. Empty if the number is even.
fn find_bye_candidates(
    cards: &[PlayerCard],
    legal: &[Vec<bool>],
    everybody: &[usize],
) -> Result<Vec<usize>, PairingError> {
    if cards.len().is_multiple_of(2) {
        return if can_pair_all(legal, everybody, &[]) {
            Ok(Vec::new())
        } else {
            Err(PairingError::NoLegalPairing)
        };
    }

    let mut scores: Vec<HalfPoints> = cards.iter().map(|card| card.pairing_score).collect();
    scores.dedup();
    for score in scores.into_iter().rev() {
        let candidates: Vec<usize> = everybody
            .iter()
            .copied()
            .filter(|&player| cards[player].can_receive_bye)
            .filter(|&player| cards[player].pairing_score == score)
            .collect();
        if !candidates.is_empty() && can_pair_all(legal, everybody, &candidates) {
            return Ok(candidates);
        }
    }
    Err(PairingError::NoLegalPairing)
}

/// Whether there is a legal pairing for all these players, ignoring how good it is. If their
/// number is odd, one of the candidates is left for the bye.
fn can_pair_all(legal: &[Vec<bool>], players: &[usize], bye_candidates: &[usize]) -> bool {
    let has_bye = !players.len().is_multiple_of(2);
    let bye_node = players.len();
    let mut graph = Graph::new(players.len() + usize::from(has_bye));
    let weight = vec![1];
    for (node, &player) in players.iter().enumerate() {
        for (other_node, &other) in players[..node].iter().enumerate() {
            if legal[player][other] {
                graph.add_pair(node, other_node, &weight);
            }
        }
        if has_bye && bye_candidates.contains(&player) {
            graph.add_pair(node, bye_node, &weight);
        }
    }
    maximum_weight_matching(&graph)
        .iter()
        .all(|mate| mate.is_some())
}

/// Order in which the rules generate the candidates. It decides between pairings that fulfil
/// the criteria equally well.
enum Preference {
    /// Which moved-down players are paired, and with whom (4.4 and 4.2)
    MovedDownFirst,
    /// Fewest and smallest exchanges between the two halves of the remainder (4.3)
    SmallestExchange { remainder: Vec<usize>, pairs: usize },
    /// First transposition of S2 (4.2)
    FirstTransposition { s1: Vec<usize> },
}

struct Bracket<'a> {
    cards: &'a [PlayerCard],
    /// Pairs still possible. It shrinks as the decisions are made.
    legal: Vec<Vec<bool>>,
    bye_candidates: &'a [usize],

    moved_down: Vec<usize>,
    residents: Range<usize>,
    /// Residents of the next bracket, needed for [C8]
    next: Range<usize>,
    /// Everybody after the next bracket
    below: Range<usize>,

    /// Whether the matching includes everybody, to guarantee [C4]
    look_at_everybody: bool,
    /// The only downfloater of this bracket gets the bye, so [C9] applies
    downfloats_only_the_bye: bool,
}

impl Bracket<'_> {
    fn players(&self) -> impl Iterator<Item = usize> {
        self.moved_down
            .iter()
            .copied()
            .chain(self.residents.clone())
    }

    fn contains(&self, player: usize) -> bool {
        self.residents.contains(&player) || self.moved_down.contains(&player)
    }

    /// To comply with [C4] the players of the lower brackets must be able to pair among
    /// themselves. That is nearly always the case, so first the bracket is solved without them
    /// and they are checked afterwards. If the check fails, it is solved again with everybody.
    fn solve(&self) -> Vec<(usize, usize)> {
        let is_bye_candidate = |player: usize| self.bye_candidates.contains(&player);
        let bye_is_far = !self
            .players()
            .chain(self.next.clone())
            .any(is_bye_candidate);

        let mut quick_mates = None;
        if bye_is_far && !self.below.is_empty() {
            let mates = self.with_scope(false).choose_mates();
            // The pairs foreseen for the next bracket must also be possible, because [C8]
            // depends on them
            let rest: Vec<usize> = self
                .players()
                .chain(self.next.clone())
                .filter(|&player| mates[player].is_none())
                .chain(self.below.clone())
                .collect();
            if can_pair_all(&self.legal, &rest, self.bye_candidates) {
                quick_mates = Some(mates);
            }
        }
        let mates = quick_mates.unwrap_or_else(|| self.with_scope(true).choose_mates());

        self.players()
            .filter_map(|player| Some((player, mates[player]?)))
            .filter(|&(player, mate)| player < mate && self.contains(mate))
            .collect()
    }

    fn with_scope(&self, look_at_everybody: bool) -> Self {
        Bracket {
            cards: self.cards,
            legal: self.legal.clone(),
            bye_candidates: self.bye_candidates,
            moved_down: self.moved_down.clone(),
            residents: self.residents.clone(),
            next: self.next.clone(),
            below: self.below.clone(),
            look_at_everybody,
            downfloats_only_the_bye: false,
        }
    }

    /// Decides the pairs of the bracket, each step within what the previous ones left open.
    fn choose_mates(mut self) -> Vec<Option<usize>> {
        let mut mates = self.best_matching(&Preference::MovedDownFirst);
        let downfloaters = self
            .players()
            .filter(|&player| !self.is_paired_inside(&mates, player))
            .count();
        let has_bye_candidate = self.players().any(|p| self.bye_candidates.contains(&p));
        if self.look_at_everybody && downfloaters == 1 && has_bye_candidate {
            self.downfloats_only_the_bye = true;
            mates = self.best_matching(&Preference::MovedDownFirst);
        }

        // The moved-down players keep that opponent, or none in this bracket (limbo)
        let mut remainder: Vec<usize> = self.residents.clone().collect();
        for player in self.moved_down.clone() {
            let opponent = mates[player].filter(|&mate| self.contains(mate));
            for resident in self.residents.clone() {
                self.set_legal(player, resident, opponent == Some(resident));
            }
            remainder.retain(|&resident| opponent != Some(resident));
        }

        let paired_in_remainder = remainder
            .iter()
            .filter(|&&player| self.is_paired_inside(&mates, player))
            .count();
        if paired_in_remainder > 0 {
            let pairs = paired_in_remainder / 2;
            mates = self.best_matching(&Preference::SmallestExchange {
                remainder: remainder.clone(),
                pairs,
            });

            // After the exchange, the higher player of each pair is in S1
            let s1: Vec<usize> = remainder
                .iter()
                .copied()
                .filter(|&player| {
                    self.is_paired_inside(&mates, player)
                        && mates[player].is_some_and(|mate| player < mate)
                })
                .collect();
            for (index, &a) in remainder.iter().enumerate() {
                for &b in &remainder[..index] {
                    if s1.contains(&a) == s1.contains(&b) {
                        self.set_legal(a, b, false);
                    }
                }
            }
            mates = self.best_matching(&Preference::FirstTransposition { s1 });
        }
        mates
    }

    fn set_legal(&mut self, a: usize, b: usize, is_legal: bool) {
        self.legal[a][b] = is_legal;
        self.legal[b][a] = is_legal;
    }

    fn is_paired_inside(&self, mates: &[Option<usize>], player: usize) -> bool {
        mates[player].is_some_and(|mate| self.contains(mate))
    }

    /// Mate of each player, None for the bye or for players left out of the matching.
    fn best_matching(&self, preference: &Preference) -> Vec<Option<usize>> {
        let mut players: Vec<usize> = self.players().chain(self.next.clone()).collect();
        if self.look_at_everybody {
            players.extend(self.below.clone());
        }
        let has_bye = self.look_at_everybody && !self.bye_candidates.is_empty();
        let bye_node = players.len();

        let mut graph = Graph::new(players.len() + usize::from(has_bye));
        for (node, &player) in players.iter().enumerate() {
            for (other_node, &other) in players[..node].iter().enumerate() {
                let (higher, lower) = (player.min(other), player.max(other));
                if self.legal[higher][lower] {
                    let weight = self.pair_weight(higher, lower, preference);
                    graph.add_pair(node, other_node, &weight);
                }
            }
            if has_bye && self.bye_candidates.contains(&player) {
                graph.add_pair(node, bye_node, &self.bye_weight(player, preference));
            }
        }

        let mut mates = vec![None; self.cards.len()];
        for (node, mate) in maximum_weight_matching(&graph).into_iter().enumerate() {
            if node != bye_node && mate != Some(bye_node) {
                mates[players[node]] = mate.map(|mate| players[mate]);
            }
        }
        mates
    }

    fn pair_weight(&self, higher: usize, lower: usize, preference: &Preference) -> Weight {
        let is_inside = self.contains(higher) && self.contains(lower);
        let mut weight = WeightBuilder::default();
        self.push_criteria(&mut weight, higher, Some(lower));
        self.push_preference(
            &mut weight,
            is_inside.then_some((higher, lower)),
            preference,
        );
        weight.build()
    }

    fn bye_weight(&self, player: usize, preference: &Preference) -> Weight {
        let mut weight = WeightBuilder::default();
        self.push_criteria(&mut weight, player, None);
        self.push_preference(&mut weight, None, preference);
        weight.build()
    }

    /// The criteria from [C4] to [C21], the most important first. Without a `lower` player, the
    /// higher one gets the bye.
    fn push_criteria(&self, weight: &mut WeightBuilder, higher: usize, lower: Option<usize>) {
        let players = self.cards.len();
        let is_inside = lower.is_some_and(|lower| self.contains(higher) && self.contains(lower));
        let is_in_next = lower.is_some_and(|lower| {
            self.next.contains(&lower) && (self.contains(higher) || self.next.contains(&higher))
        });
        let score = |player: usize| self.cards[player].pairing_score;

        // Scores of this bracket and the next one, from the highest to the lowest
        let mut scores: Vec<HalfPoints> =
            self.players().chain(self.next.clone()).map(score).collect();
        scores.dedup();
        let players_with = |wanted: HalfPoints| -> i64 {
            i64::from(score(higher) == wanted)
                + i64::from(lower.is_some_and(|lower| score(lower) == wanted))
        };

        // [C4] Everybody can be paired
        weight.push(i64::from(self.look_at_everybody), players);
        // [C6] As many pairs as possible
        weight.push(i64::from(is_inside), players);
        // [C7] The downfloaters have the lowest scores
        for &wanted in &scores {
            weight.push(if is_inside { players_with(wanted) } else { 0 }, players);
        }
        // [C8] The same in the next bracket
        weight.push(i64::from(is_in_next), players);
        for &wanted in &scores {
            weight.push(if is_in_next { players_with(wanted) } else { 0 }, players);
        }
        // [C9] The bye goes to whoever has played the most games
        let unplayed = if lower.is_none() && self.downfloats_only_the_bye {
            self.cards[higher].unplayed_rounds
        } else {
            0
        };
        weight.push(-(unplayed as i64), usize::from(u8::MAX));

        let quality = match lower {
            Some(lower) if is_inside => PairQuality::new(&self.cards[higher], &self.cards[lower]),
            _ => PairQuality::default(),
        };
        // [C10] to [C13]
        weight.push(-quality.wide_color_difference, players);
        weight.push(-quality.third_same_color, players);
        weight.push(-quality.denied_preference, players);
        weight.push(-quality.denied_strong_preference, players);
        // [C14] to [C17]
        weight.push(quality.saved_from_downfloat[0], players);
        weight.push(-quality.repeated_upfloat[0], players);
        weight.push(quality.saved_from_downfloat[1], players);
        weight.push(-quality.repeated_upfloat[1], players);
        // [C18] to [C21]. All the residents have the same score, so the size of the difference
        // only depends on the score of the moved-down player.
        for round in 0..2 {
            for repeated in [
                quality.paired_repeated_downfloat[round],
                -quality.repeated_upfloat[round],
            ] {
                for &wanted in &scores {
                    weight.push(if score(higher) == wanted { repeated } else { 0 }, players);
                }
            }
        }
    }

    /// `pair` is None for the pairs that are not made in this bracket.
    fn push_preference(
        &self,
        weight: &mut WeightBuilder,
        pair: Option<(usize, usize)>,
        preference: &Preference,
    ) {
        match preference {
            Preference::MovedDownFirst => {
                for &player in &self.moved_down {
                    weight.push_wanted(pair.is_some_and(|(higher, _)| higher == player));
                }
                for &player in &self.moved_down {
                    let opponent = pair.filter(|&(higher, _)| higher == player).map(|p| p.1);
                    push_earliest(weight, opponent, &self.residents);
                }
            }
            Preference::SmallestExchange { remainder, pairs } => {
                push_exchange(weight, pair, remainder, *pairs);
            }
            Preference::FirstTransposition { s1 } => {
                for &player in s1 {
                    let opponent = match pair {
                        Some((a, b)) if a == player => Some(b),
                        Some((a, b)) if b == player => Some(a),
                        _ => None,
                    };
                    push_earliest(weight, opponent, &self.residents);
                }
            }
        }
    }
}

/// The higher the opponent is in the list, the more it is worth.
fn push_earliest(weight: &mut WeightBuilder, opponent: Option<usize>, residents: &Range<usize>) {
    let value = opponent.map_or(0, |opponent| residents.end - opponent);
    weight.push(value as i64, residents.len());
}

/// The order of exchanges in article 4.3.2. S1 is originally the first `pairs` players of the
/// remainder, and after the exchange it holds the higher player of each pair.
fn push_exchange(
    weight: &mut WeightBuilder,
    pair: Option<(usize, usize)>,
    remainder: &[usize],
    pairs: usize,
) {
    // Position in the remainder of the player that goes to S1
    let in_s1 = pair.and_then(|(higher, _)| remainder.iter().position(|&p| p == higher));

    // Fewest players exchanged, which are those who come from the original S2
    let comes_from_s2 = in_s1.is_some_and(|position| position >= pairs);
    weight.push(-i64::from(comes_from_s2), remainder.len());
    // Smallest difference between the numbers that go up and those that go down. The numbers
    // that make up the original S1 are always the same, so this is the smallest sum in the new S1
    let sum = in_s1.unwrap_or(0) as i64;
    weight.push(-sum, remainder.len() * remainder.len());
    // The largest number leaves S1
    for position in (0..pairs).rev() {
        weight.push_unwanted(in_s1 == Some(position));
    }
    // The smallest number enters S1
    for position in pairs..remainder.len() {
        weight.push_wanted(in_s1 == Some(position));
    }
}

/// How a pair fulfils the criteria from [C10] to [C21]. The arrays hold the previous round and
/// the one before.
#[derive(Default)]
struct PairQuality {
    wide_color_difference: i64,
    third_same_color: i64,
    denied_preference: i64,
    denied_strong_preference: i64,
    /// Residents who are paired and had a downfloat, so they do not get another one
    saved_from_downfloat: [i64; 2],
    /// Moved-down players who are paired and had a downfloat
    paired_repeated_downfloat: [i64; 2],
    /// The opponent of a moved-down player already had an upfloat
    repeated_upfloat: [i64; 2],
}

impl PairQuality {
    fn new(higher: &PlayerCard, lower: &PlayerCard) -> Self {
        let mut quality = PairQuality::default();

        if higher.is_topscorer || lower.is_topscorer {
            // The initial color only matters for players without games, who cannot break these
            let higher_color = color_of_higher(higher, lower, Color::White);
            for (card, color) in [(higher, higher_color), (lower, higher_color.opposite())] {
                let change = if color == Color::White { 1 } else { -1 };
                if (card.color_difference + change).abs() > 2 {
                    quality.wide_color_difference += 1;
                }
                if card.colors.len() >= 2 && card.colors.ends_with(&[color, color]) {
                    quality.third_same_color += 1;
                }
            }
        }

        if let (Some(a), Some(b)) = (higher.preference, lower.preference)
            && a.color == b.color
        {
            quality.denied_preference = 1;
            // An absolute preference wins over a strong one, so the strong one is denied. Between
            // two absolute ones there is no strong preference to deny.
            let weakest = a.strength.min(b.strength);
            quality.denied_strong_preference = i64::from(weakest == PreferenceStrength::Strong);
        }

        let higher_floats = [higher.last_float, higher.float_two_rounds_ago];
        let lower_floats = [lower.last_float, lower.float_two_rounds_ago];
        let higher_is_moved_down = higher.pairing_score > lower.pairing_score;
        for round in 0..2 {
            let higher_downfloat = i64::from(higher_floats[round] == Float::Down);
            quality.saved_from_downfloat[round] = i64::from(lower_floats[round] == Float::Down);
            if higher_is_moved_down {
                quality.paired_repeated_downfloat[round] = higher_downfloat;
                quality.repeated_upfloat[round] = i64::from(lower_floats[round] == Float::Up);
            } else {
                quality.saved_from_downfloat[round] += higher_downfloat;
            }
        }
        quality
    }
}
