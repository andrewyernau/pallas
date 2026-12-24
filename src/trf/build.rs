//! Makes the tournament again from what the file says, checking that everything agrees.

use std::collections::{HashMap, HashSet};

use super::parse::{Cell, PlayerLine, TrfFile};
use super::{DOUBLE_ROUND_ROBIN, DUTCH, DUTCH_WITH_BAKU, ROUND_ROBIN, TrfError};
use crate::engine::history::points_after;
use crate::engine::pairing::{board_order, pair_round, virtual_points};
use crate::model::participants::{Participant, ParticipantId, ParticipantStatus};
use crate::model::players::{ListedRating, Player, PlayerId};
use crate::model::rounds::{
    BoardNumber, ByeAssignment, ByeKind, Color, GameOutcome, GameResult, Pairing,
};
use crate::model::tournaments::{
    AccelerationSystem, ByePolicy, Location, PairingSystem, RatingConfig, ReportData, Tournament,
    TournamentConfig, TournamentId,
};

/// The file does not have the coefficient K. This is the one that the form of a new player
/// starts with, and the arbiter can correct it there.
const K_FACTOR_OF_NEW_PLAYERS: u8 = 20;

pub struct ImportedTournament {
    pub tournament: Tournament,
    /// The ones that were not known yet
    pub new_players: Vec<Player>,
}

impl TrfFile {
    /// Without rounds, the registration of the tournament is still open. The new players get the
    /// identifiers from `first_new_player` on.
    pub fn into_tournament(
        mut self,
        id: TournamentId,
        known_players: &[Player],
        first_new_player: PlayerId,
    ) -> Result<ImportedTournament, TrfError> {
        self.check_players()?;
        let config = self.config()?;
        let end_date = self.end_date.unwrap_or(self.start_date);
        let mut tournament = Tournament::new(
            id,
            self.name.clone(),
            Location::default(),
            self.start_date,
            end_date,
            config,
        );

        tournament
            .set_report(
                self.city.clone(),
                ReportData {
                    federation: self.federation.clone(),
                    chief_arbiter: self.chief_arbiter.clone(),
                    deputy_arbiters: self.deputy_arbiters.clone(),
                    round_dates: self.round_dates.clone(),
                },
            )
            .expect("the tournament is not archived");

        let (participants, new_players) = self.participants(known_players, first_new_player);
        tournament.import_participants(participants);
        let accelerated = self.virtual_points.iter().filter(|line| line.points > 0);
        let last_accelerated = accelerated.map(|line| line.last_player).max();
        let paired_rounds = self.paired_rounds();
        if paired_rounds > 0 {
            tournament.import_start(self.initial_color(), last_accelerated.map(participant_id));
            self.check_acceleration(&tournament)?;
            let problems = tournament.validate();
            if !problems.is_empty() {
                return Err(TrfError::Invalid(problems));
            }
        }
        for round in 1..=paired_rounds {
            let (pairings, byes) = self.round(&tournament, round)?;
            let is_finished = pairings.iter().all(|pairing| pairing.result.is_some());
            if round < paired_rounds && !is_finished {
                return Err(TrfError::UnfinishedRound(round));
            }
            tournament.import_round(pairings, byes);
        }
        if tournament.config().pairing_system.is_round_robin() {
            self.find_withdrawals(&mut tournament);
        } else {
            self.request_byes(&mut tournament)?;
        }
        Ok(ImportedTournament {
            tournament,
            new_players,
        })
    }

    fn check_players(&mut self) -> Result<(), TrfError> {
        if self.players.is_empty() {
            return Err(TrfError::NoPlayers);
        }
        self.players.sort_by_key(|player| player.number);
        let mut numbers = HashSet::new();
        let mut fide_ids = HashSet::new();
        for player in &self.players {
            let has_new_number = numbers.insert(player.number);
            let has_new_fide_id = player.fide_id.is_none_or(|id| fide_ids.insert(id));
            if !has_new_number || !has_new_fide_id {
                return Err(TrfError::RepeatedPlayer(player.number));
            }
        }
        Ok(())
    }

    fn config(&self) -> Result<TournamentConfig, TrfError> {
        let rounds_in_players = self.players.iter().map(|player| player.cells.len()).max();
        let number_of_rounds = self
            .number_of_rounds
            .unwrap_or(rounds_in_players.unwrap_or(0) as u8)
            .max(self.paired_rounds() as u8);
        // The system before 2026 is only valid to look at tournaments that are over
        let is_over = self.paired_rounds() == usize::from(number_of_rounds);
        let mut pairing_system = PairingSystem::FideDutch;
        let is_baku = match self.system.as_deref() {
            Some(ROUND_ROBIN | "BERGER_ROUNDROBIN_G1" | "FIDE_ROUNDROBIN") => {
                pairing_system = PairingSystem::RoundRobin;
                false
            }
            Some(DOUBLE_ROUND_ROBIN) => {
                pairing_system = PairingSystem::DoubleRoundRobin;
                false
            }
            // FIDE_DUTCH_2025 is the name that bbpPairings gives to the system of 2026
            None | Some(DUTCH | "FIDE_DUTCH" | "FIDE_DUTCH_2025") => {
                !self.virtual_points.is_empty()
            }
            Some(DUTCH_WITH_BAKU | "FIDE_DUTCH_BAKU") => true,
            Some("FIDE_DUTCH_2017") if is_over => !self.virtual_points.is_empty(),
            Some("FIDE_DUTCH_2017_BAKU") if is_over => true,
            Some(other) => return Err(TrfError::UnsupportedSystem(other.to_string())),
        };
        let can_be_rated = self
            .players
            .iter()
            .all(|player| player.fide_id.is_some() && player.federation.is_some());
        Ok(TournamentConfig {
            number_of_rounds,
            pairing_system,
            scoring: self.scoring,
            tie_breaks: self.tie_breaks.clone(),
            rating: if can_be_rated {
                RatingConfig::FideRated
            } else {
                RatingConfig::NotRated
            },
            bye_policy: ByePolicy {
                pairing_allocated: self.pairing_allocated_bye.unwrap_or(self.scoring.win),
                half_point: self.scoring.draw,
                max_requested_byes: number_of_rounds, // the file does not have the limit
            },
            time_control: self.time_control,
            acceleration: is_baku.then_some(AccelerationSystem::Baku),
        })
    }

    fn participants(
        &self,
        known_players: &[Player],
        first_new_player: PlayerId,
    ) -> (Vec<Participant>, Vec<Player>) {
        let category = self.time_control.category;
        let mut next_id = first_new_player.0;
        let mut used = HashSet::new();
        let mut participants = Vec::new();
        let mut new_players = Vec::new();
        for line in &self.players {
            let known = known_players
                .iter()
                .find(|player| is_same_player(player, line) && !used.contains(&player.id));
            let player_id = match known {
                Some(player) => player.id,
                None => {
                    let id = PlayerId(next_id);
                    next_id += 1;
                    let mut player = Player {
                        id,
                        first_name: line.first_name.clone(),
                        last_name: line.last_name.clone(),
                        national_id: None,
                        sex: line.sex,
                        birth: line.birth,
                        fide_id: line.fide_id,
                        federation: line.federation.clone(),
                        title: line.title,
                        standard_rating: None,
                        rapid_rating: None,
                        blitz_rating: None,
                    };
                    let listed = line.rating.map(|rating| ListedRating {
                        rating,
                        k_factor: K_FACTOR_OF_NEW_PLAYERS,
                    });
                    player.set_listed_rating(category, listed);
                    new_players.push(player);
                    id
                }
            };
            used.insert(player_id);
            let listed = known.and_then(|player| player.listed_rating(category));
            participants.push(Participant {
                id: participant_id(line.number),
                player_id,
                last_name: line.last_name.clone(),
                first_name: line.first_name.clone(),
                fide_id: line.fide_id,
                federation: line.federation.clone(),
                sex: line.sex,
                birth: line.birth,
                title: line.title,
                rating_at_start: line.rating,
                k_factor: listed.map(|listed| listed.k_factor),
                pairing_number: line.number,
                status: ParticipantStatus::Active,
            });
        }
        (participants, new_players)
    }

    /// The rounds after the last one with boards only have the byes that were asked for.
    fn paired_rounds(&self) -> usize {
        let last_paired = self.players.iter().map(|player| {
            let is_paired = |cell: &Cell| {
                matches!(
                    cell,
                    Cell::Game { .. } | Cell::Bye(ByeKind::PairingAllocated)
                )
            };
            let last = player.cells.iter().rposition(is_paired);
            last.map_or(0, |index| index + 1)
        });
        last_paired.max().unwrap_or(0)
    }

    /// When the file does not say it, it is the color of the first player who had a rival in the
    /// first round.
    fn initial_color(&self) -> Color {
        let first_color = self
            .players
            .iter()
            .find_map(|player| match player.cells[..] {
                [Cell::Game { color, .. }, ..] => Some(color),
                _ => None,
            });
        self.initial_color.or(first_color).unwrap_or(Color::White)
    }

    /// Pallas calculates the virtual points, so the ones of the file have to be the same.
    fn check_acceleration(&self, tournament: &Tournament) -> Result<(), TrfError> {
        if self.virtual_points.is_empty() {
            return Ok(());
        }
        for player in &self.players {
            for round in 1..=usize::from(tournament.config().number_of_rounds) {
                let lines = self.virtual_points.iter().filter(|line| {
                    (line.first_round..=line.last_round).contains(&round)
                        && (line.first_player..=line.last_player).contains(&player.number)
                });
                let points: u32 = lines.map(|line| u32::from(line.points)).sum();
                let expected = virtual_points(tournament, player.number, round);
                if points != u32::from(expected) {
                    return Err(TrfError::UnsupportedAcceleration);
                }
            }
        }
        Ok(())
    }

    /// The tournament has the previous rounds, which are needed to sort the boards.
    fn round(
        &self,
        tournament: &Tournament,
        round: usize,
    ) -> Result<(Vec<Pairing>, Vec<ByeAssignment>), TrfError> {
        let absent = Cell::Bye(ByeKind::ZeroPoint);
        let cell_of = |player: &PlayerLine| *player.cells.get(round - 1).unwrap_or(&absent);
        let cells: HashMap<u16, Cell> = self
            .players
            .iter()
            .map(|player| (player.number, cell_of(player)))
            .collect();

        let mut pairings = Vec::new();
        let mut byes = Vec::new();
        let mut has_allocated_bye = false;
        for player in &self.players {
            let number = player.number;
            let contradiction = TrfError::Contradiction {
                player: number,
                round,
            };
            let (opponent, color, result) = match cells[&number] {
                Cell::Game {
                    opponent,
                    color,
                    result,
                } => (opponent, color, result),
                Cell::Bye(kind) => {
                    if kind == ByeKind::PairingAllocated {
                        if has_allocated_bye {
                            return Err(contradiction);
                        }
                        has_allocated_bye = true;
                    }
                    byes.push(ByeAssignment {
                        participant: participant_id(number),
                        kind,
                    });
                    continue;
                }
            };
            let Some(&Cell::Game {
                opponent: opponent_of_opponent,
                color: opponent_color,
                result: opponent_result,
            }) = cells.get(&opponent)
            else {
                return Err(contradiction);
            };
            if opponent == number
                || opponent_of_opponent != number
                || opponent_color != color.opposite()
            {
                return Err(contradiction);
            }
            if color == Color::White {
                pairings.push(Pairing {
                    board: 0, // known when they are sorted
                    white: participant_id(number),
                    black: participant_id(opponent),
                    result: game_result(result, opponent_result).ok_or(contradiction)?,
                });
            }
        }

        if tournament.config().pairing_system.is_round_robin() {
            self.sort_like_the_tables(tournament, &mut pairings)?;
        } else {
            pairings.sort_by_key(|p| board_order(tournament, p.white, p.black));
        }
        for (index, pairing) in pairings.iter_mut().enumerate() {
            pairing.board = index as BoardNumber + 1;
        }
        Ok((pairings, byes))
    }

    /// A tournament with other pairings is only valid to look at when it is over, because the
    /// next rounds would repeat opponents.
    fn sort_like_the_tables(
        &self,
        tournament: &Tournament,
        pairings: &mut [Pairing],
    ) -> Result<(), TrfError> {
        let round = tournament.rounds().len() + 1;
        let number_of_rounds = usize::from(tournament.config().number_of_rounds);
        let everybody: Vec<ParticipantId> =
            tournament.participants().iter().map(|p| p.id).collect();
        let in_tables = pair_round(tournament, &everybody).map_or(Vec::new(), |p| p.pairings);
        let position = |pairing: &Pairing| {
            let mut boards = in_tables.iter();
            boards.position(|board| board.white == pairing.white && board.black == pairing.black)
        };

        let is_same_round =
            pairings.len() == in_tables.len() && pairings.iter().all(|p| position(p).is_some());
        let is_over = self.paired_rounds() == number_of_rounds;
        if round > number_of_rounds || (!is_same_round && !is_over) {
            return Err(TrfError::NotInBergerTables(round));
        }
        pairings.sort_by_key(position);
        Ok(())
    }

    /// The file does not say who left a round robin. When it was before half of the games, their
    /// results do not count, and the points of the file show it.
    fn find_withdrawals(&self, tournament: &mut Tournament) {
        let agrees = |tournament: &Tournament| {
            self.players.iter().all(|player| {
                let points = points_after(tournament, participant_id(player.number), usize::MAX);
                player.points.is_none_or(|in_file| in_file == points)
            })
        };
        if agrees(tournament) {
            return;
        }
        let lost_last_game_by_forfeit = |player: &&PlayerLine| {
            let games = player.cells.iter().rev();
            let mut results = games.filter_map(|cell| match cell {
                Cell::Game { result, .. } => Some(*result),
                Cell::Bye(_) => None,
            });
            results.next() == Some(Some('-'))
        };
        let withdrawn: Vec<ParticipantId> = self
            .players
            .iter()
            .filter(lost_last_game_by_forfeit)
            .map(|player| participant_id(player.number))
            .filter(|&id| !tournament.has_played_half(id))
            .collect();
        let mut without_them = tournament.clone();
        without_them.import_withdrawals(&withdrawn);
        if agrees(&without_them) {
            *tournament = without_them;
        }
    }

    /// The byes of the rounds that are not paired yet come in their own lines or, in the older
    /// files, in the cells of the players.
    fn request_byes(&self, tournament: &mut Tournament) -> Result<(), TrfError> {
        let next_round = self.paired_rounds() + 1;
        let mut requests = Vec::new();
        for player in &self.players {
            for (index, cell) in player.cells.iter().enumerate().skip(next_round - 1) {
                if let Cell::Bye(kind) = *cell {
                    requests.push((player.number, index as u8 + 1, kind));
                }
            }
        }
        for line in &self.byes {
            if usize::from(line.round) >= next_round {
                for &player in &line.players {
                    requests.push((player, line.round, line.kind));
                }
            }
        }
        for (player, round, kind) in requests {
            let participant = participant_id(player);
            let result = match kind {
                ByeKind::HalfPoint => tournament.request_half_point_bye(participant, round),
                _ => tournament.request_zero_point_bye(participant, round),
            };
            result.map_err(|_| TrfError::Contradiction {
                player,
                round: usize::from(round),
            })?;
        }
        Ok(())
    }
}

fn participant_id(number: u16) -> ParticipantId {
    ParticipantId(number.into())
}

/// By the FIDE identifier or, when neither has one, by the name.
fn is_same_player(player: &Player, line: &PlayerLine) -> bool {
    if player.fide_id.is_some() || line.fide_id.is_some() {
        return player.fide_id == line.fide_id;
    }
    player.last_name == line.last_name && player.first_name == line.first_name
}

/// The outer `None` means that the results cannot go together, and the inner one that the game
/// has not finished.
fn game_result(white: Option<char>, black: Option<char>) -> Option<Option<GameResult>> {
    let (Some(white), Some(black)) = (white, black) else {
        return (white == black).then_some(None);
    };
    let result = match (white, black) {
        ('1', '0') => GameResult::Played(GameOutcome::WhiteWin),
        ('=', '=') => GameResult::Played(GameOutcome::Draw),
        ('0', '1') => GameResult::Played(GameOutcome::BlackWin),
        ('+', '-') => GameResult::WhiteForfeitWin,
        ('-', '+') => GameResult::BlackForfeitWin,
        ('-', '-') => GameResult::DoubleForfeit,
        _ => return None,
    };
    Some(Some(result))
}
