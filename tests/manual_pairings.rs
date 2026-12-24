//! The changes that the arbiter makes by hand, and the rules that they break.

mod common;

use std::path::Path;

use common::{TrfTournament, replay, started_tournament, test_config};
use pallas::engine::pairing::{BrokenRule, broken_rules};
use pallas::model::participants::ParticipantId;
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult, Pairing, Round};
use pallas::model::tournaments::{Tournament, TournamentError};

fn tournament(players: usize) -> Tournament {
    let ratings: Vec<u16> = (0..players).map(|index| 2400 - 50 * index as u16).collect();
    started_tournament(test_config(4), &ratings, Color::White)
}

fn last_round(tournament: &Tournament) -> &Round {
    tournament.rounds().last().unwrap()
}

/// The player with the higher rating wins every game of the last round.
fn finish_round(tournament: &mut Tournament) {
    tournament.publish_round().unwrap();
    let round = last_round(tournament).clone();
    for pairing in &round.pairings {
        let outcome = if pairing.white < pairing.black {
            GameOutcome::WhiteWin
        } else {
            GameOutcome::BlackWin
        };
        tournament
            .set_result(round.number, pairing.board, GameResult::Played(outcome))
            .unwrap();
    }
    tournament.complete_round().unwrap();
}

fn allocated_bye(round: &Round) -> ParticipantId {
    let mut byes = round.byes.iter();
    let bye = byes.find(|bye| bye.kind == ByeKind::PairingAllocated);
    bye.unwrap().participant
}

fn board_of(round: &Round, player: ParticipantId) -> &Pairing {
    let mut pairings = round.pairings.iter();
    pairings
        .find(|p| p.white == player || p.black == player)
        .unwrap()
}

fn warnings(tournament: &Tournament) -> Vec<BrokenRule> {
    broken_rules(tournament, last_round(tournament))
}

#[test]
fn the_calculated_pairings_respect_the_rules() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for name in ["open_124.trf", "open_1465.trf", "baku_001.trf"] {
        let text = std::fs::read_to_string(fixtures.join(name)).unwrap();
        let tournament = replay(&TrfTournament::parse(&text)).unwrap();
        for round in tournament.rounds() {
            assert!(!round.changed_by_hand);
            assert_eq!(broken_rules(&tournament, round), [], "{name}");
        }
    }
}

#[test]
fn each_player_takes_the_place_of_the_other() {
    let mut tournament = tournament(5);
    tournament.pair_next_round().unwrap();
    let before = last_round(&tournament).clone();
    let bye = allocated_bye(&before);
    let white = before.pairings[0].white;

    tournament.swap_players(white, bye).unwrap();
    let after = last_round(&tournament);
    assert_eq!(allocated_bye(after), white);
    assert_eq!(after.pairings[0].white, bye);
    assert_eq!(after.pairings[0].black, before.pairings[0].black);
    assert_eq!(after.pairings[1], before.pairings[1]);
    assert!(after.changed_by_hand);
    assert_eq!(warnings(&tournament), []);

    // Discarding it forgets the changes
    tournament.discard_draft_round().unwrap();
    tournament.pair_next_round().unwrap();
    assert_eq!(last_round(&tournament).pairings, before.pairings);
    assert!(!last_round(&tournament).changed_by_hand);
}

#[test]
fn only_those_who_play_can_be_swapped_and_only_in_a_draft() {
    let mut tournament = tournament(5);
    let absent = ParticipantId(3);
    tournament.request_half_point_bye(absent, 1).unwrap();
    tournament.pair_next_round().unwrap();
    let Pairing { white, black, .. } = last_round(&tournament).pairings[0];
    let not_paired = Err(TournamentError::NotPaired);
    assert_eq!(tournament.swap_players(white, absent), not_paired);
    assert_eq!(tournament.swap_players(white, white), not_paired);
    assert_eq!(
        tournament.swap_colors(9),
        Err(TournamentError::UnknownBoard)
    );
    assert!(!last_round(&tournament).changed_by_hand);

    tournament.publish_round().unwrap();
    assert!(tournament.swap_players(white, black).is_err());
    assert!(tournament.swap_colors(1).is_err());
}

#[test]
fn warns_about_repeated_opponents_and_byes() {
    let mut tournament = tournament(5);
    tournament.pair_next_round().unwrap();
    let first_round = last_round(&tournament).clone();
    finish_round(&mut tournament);
    tournament.pair_next_round().unwrap();
    assert_eq!(warnings(&tournament), []);

    let had_bye = allocated_bye(&first_round);
    let has_bye = allocated_bye(last_round(&tournament));
    tournament.swap_players(had_bye, has_bye).unwrap();
    assert!(warnings(&tournament).contains(&BrokenRule::RepeatedBye(had_bye)));
    tournament.swap_players(had_bye, has_bye).unwrap();

    // Puts together two players who have met, when neither of them has the bye
    let mut met = first_round.pairings.iter();
    let met = met.find(|p| p.white != has_bye && p.black != has_bye);
    let Pairing { white, black, .. } = *met.unwrap();
    let board = board_of(last_round(&tournament), white).clone();
    let rival = if board.white == white {
        board.black
    } else {
        board.white
    };
    tournament.swap_players(rival, black).unwrap();
    let expected = BrokenRule::RepeatedOpponent(board.board);
    assert!(warnings(&tournament).contains(&expected));
}

#[test]
fn warns_about_the_third_game_in_a_row_with_the_same_color() {
    let mut tournament = tournament(8);
    tournament.pair_next_round().unwrap();
    let first_round = last_round(&tournament).clone();
    finish_round(&mut tournament);
    tournament.pair_next_round().unwrap();
    // The colors alternate in the second round, so turning them around repeats the first one
    for board in 1..=4 {
        tournament.swap_colors(board).unwrap();
    }
    let second_round = last_round(&tournament).clone();
    assert_eq!(warnings(&tournament), []);
    finish_round(&mut tournament);

    tournament.pair_next_round().unwrap();
    assert_eq!(warnings(&tournament), []);
    let Pairing { white, black, .. } = last_round(&tournament).pairings[0];
    for round in [&first_round, &second_round] {
        assert_eq!(board_of(round, white).black, white);
        assert_eq!(board_of(round, black).white, black);
    }
    tournament.swap_colors(1).unwrap();
    assert_eq!(
        warnings(&tournament),
        [
            BrokenRule::RepeatedColor(black),
            BrokenRule::RepeatedColor(white)
        ]
    );
}

#[test]
fn pairs_by_hand_when_the_rules_do_not_allow_any_pairing() {
    let mut tournament = tournament(5);
    tournament.pair_next_round().unwrap();
    let Pairing { white, black, .. } = last_round(&tournament).pairings[0];
    finish_round(&mut tournament);
    for participant in tournament.participants().to_vec() {
        if participant.id != white && participant.id != black {
            tournament.withdraw(participant.id).unwrap();
        }
    }
    assert!(matches!(
        tournament.pair_next_round(),
        Err(TournamentError::Pairing(_))
    ));

    tournament.pair_next_round_by_hand().unwrap();
    let round = last_round(&tournament);
    assert!(round.changed_by_hand);
    // The colors still alternate
    assert_eq!(round.pairings[0].white, black);
    assert_eq!(warnings(&tournament), [BrokenRule::RepeatedOpponent(1)]);
}
