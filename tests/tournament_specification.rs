//! Compares the real `Tournament` with the TLA+ specification in `spec/Tournament.tla`.
//!
//! TLC writes the graph with every state of a small tournament and the steps between them. This
//! test walks through the same tournament with the public API. In each state it tries everything
//! that the arbiter could do, and Pallas must accept and reject the same as the specification.
//!
//! Many paths arrive at the same state and only the first one goes on, so this does not see the
//! differences that the state leaves out, such as the order in which the players registered.
//!
//! `spec/check.sh` makes the graphs and runs this test.

mod common;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use common::{test_config, test_player};
use pallas::common::date::Date;
use pallas::model::participants::{Participant, ParticipantId, ParticipantStatus};
use pallas::model::players::PlayerId;
use pallas::model::rounds::{ByeKind, Color, GameOutcome, GameResult, Round};
use pallas::model::tournaments::*;

/// The only player who asks for byes, like PlayersWithRequests in the models
const PLAYER_WITH_REQUESTS: u32 = 1;

/// The same constants as in the .cfg file with that name
struct Model {
    name: &'static str,
    players: u32,
    rounds: u8,
}

#[test]
#[ignore = "needs the graphs made by spec/check.sh"]
fn three_players_and_two_rounds() {
    compare(&Model {
        name: "ThreePlayers",
        players: 3,
        rounds: 2,
    });
}

#[test]
#[ignore = "needs the graphs made by spec/check.sh"]
fn four_players_and_one_round() {
    compare(&Model {
        name: "OneRound",
        players: 4,
        rounds: 1,
    });
}

fn compare(model: &Model) {
    let directory = std::env::var("PALLAS_TLA_GRAPHS").expect("PALLAS_TLA_GRAPHS is not set");
    let file = Path::new(&directory).join(format!("{}.dot", model.name));
    let graph = Graph::parse(&std::fs::read_to_string(file).unwrap());

    let first = new_tournament(model);
    let mut visited = HashSet::from([state_of(&first, model)]);
    let mut pending = VecDeque::from([first]);
    let mut steps = 0;
    while let Some(tournament) = pending.pop_front() {
        let state = state_of(&tournament, model);
        let mut accepted = HashSet::new();
        for (action, next) in accepted_actions(&tournament, model) {
            let next_state = state_of(&next, model);
            if next_state == state {
                continue; // nothing happened, such as withdrawing somebody who already left
            }
            accepted.insert((action, next_state.clone()));
            if visited.insert(next_state) {
                pending.push_back(next);
            }
        }
        steps += accepted.len();

        // TLC writes a line for each player or round that an action accepts, but only the name of
        // the action. So the same name can be more than once and has to be as many times in both.
        let mut found: Vec<(&str, &str)> = accepted
            .iter()
            .map(|(action, next)| (action.split('(').next().unwrap(), next.as_str()))
            .collect();
        let mut expected = graph.steps_from(&state);
        // The specification allows every legal pairing, and Pallas makes one of them
        for pairing in ["Pair", "PairByHand"] {
            let made = found.iter().find(|(action, _)| *action == pairing);
            if let Some(&made) = made {
                expected.retain(|step| step.0 != pairing || *step == made);
            }
        }
        found.sort();
        expected.sort();
        assert!(
            found == expected,
            "from {state}\nPallas allows {accepted:#?}\nand the specification {expected:#?}"
        );
    }

    let is_archived = |state: &String| state.contains("status=\"Archived\"");
    assert!(visited.iter().any(is_archived));
    println!(
        "{}: {} states and {steps} steps agree with the specification",
        model.name,
        visited.len()
    );
}

fn new_tournament(model: &Model) -> Tournament {
    let mut config = test_config(usize::from(model.rounds));
    config.bye_policy.max_requested_byes = 1;
    Tournament::new(
        TournamentId(1),
        "Test".to_string(),
        Location::default(),
        Date::new(2026, 12, 1).unwrap(),
        Date::new(2026, 12, 9).unwrap(),
        config,
    )
}

/// Tries every action of the specification, whether it makes sense now or not. Returns the ones
/// that Pallas accepts, with the name and the parameters of the specification.
fn accepted_actions(tournament: &Tournament, model: &Model) -> Vec<(String, Tournament)> {
    let mut accepted = Vec::new();
    let mut attempt = |name: String, action: &dyn Fn(&mut Tournament) -> Outcome| {
        let mut copy = tournament.clone();
        match action(&mut copy) {
            Ok(()) => accepted.push((name, copy)),
            Err(error) => assert_eq!(
                state_of(&copy, model),
                state_of(tournament, model),
                "{name} fails with {error:?} but changes the tournament"
            ),
        }
    };

    attempt("MarkReady".to_string(), &|t| t.mark_ready());
    attempt("BackToDraft".to_string(), &|t| t.back_to_draft());
    attempt("Start".to_string(), &|t| t.start(Color::White));
    attempt("Archive".to_string(), &|t| t.archive());
    attempt("Pair".to_string(), &|t| t.pair_next_round().map(|_| ()));
    attempt("PairByHand".to_string(), &|t| {
        t.pair_next_round_by_hand().map(|_| ())
    });
    attempt("Discard".to_string(), &|t| t.discard_draft_round());
    attempt("Publish".to_string(), &|t| t.publish_round());
    attempt("Complete".to_string(), &|t| t.complete_round());

    for player in 1..=model.players {
        let rating = 2500 - 100 * player as u16;
        let id = participant_id(tournament, player);
        attempt(format!("Register({player})"), &|t| {
            t.register(&test_player(player, Some(rating))).map(|_| ())
        });
        attempt(format!("Unregister({player})"), &|t| t.unregister(id));
        attempt(format!("Leave({player})"), &|t| t.withdraw(id));
        attempt(format!("Leave({player})"), &|t| t.disqualify(id));
        attempt(format!("Reinstate({player})"), &|t| t.reinstate(id));
        attempt(format!("SwapColors({player})"), &|t| {
            let round = t.rounds().last();
            t.swap_colors(round.map_or(0, |round| board_of(round, id)))
        });
        for other in player + 1..=model.players {
            let other_id = participant_id(tournament, other);
            attempt(format!("SwapPlayers({player},{other})"), &|t| {
                t.swap_players(id, other_id)
            });
        }
        for round in 1..=model.rounds {
            attempt(format!("SetResult({round},{player})"), &|t| {
                set_winner(t, round, id)
            });
        }
    }

    let player = PLAYER_WITH_REQUESTS;
    let id = participant_id(tournament, player);
    for round in 1..=model.rounds {
        attempt(format!("RequestBye({player},{round},\"Half\")"), &|t| {
            t.request_half_point_bye(id, round)
        });
        attempt(format!("RequestBye({player},{round},\"Zero\")"), &|t| {
            t.request_zero_point_bye(id, round)
        });
        attempt(format!("CancelBye({player},{round})"), &|t| {
            t.cancel_requested_bye(id, round)
        });
    }
    accepted
}

type Outcome = Result<(), TournamentError>;

/// An id that does not exist if the player is not registered
fn participant_id(tournament: &Tournament, player: u32) -> ParticipantId {
    find_participant(tournament, player).map_or(ParticipantId(0), |p| p.id)
}

fn find_participant(tournament: &Tournament, player: u32) -> Option<&Participant> {
    tournament
        .participants()
        .iter()
        .find(|p| p.player_id == PlayerId(player))
}

/// A board that does not exist if the player has none
fn board_of(round: &Round, player: ParticipantId) -> u16 {
    let mut pairings = round.pairings.iter();
    let pairing = pairings.find(|p| p.white == player || p.black == player);
    pairing.map_or(0, |pairing| pairing.board)
}

fn set_winner(tournament: &mut Tournament, round: u8, winner: ParticipantId) -> Outcome {
    let pairing = tournament
        .rounds()
        .iter()
        .filter(|r| r.number == round)
        .flat_map(|r| &r.pairings)
        .find(|p| p.white == winner || p.black == winner);
    let (board, outcome) = match pairing {
        Some(pairing) if pairing.white == winner => (pairing.board, GameOutcome::WhiteWin),
        Some(pairing) => (pairing.board, GameOutcome::BlackWin),
        None => (0, GameOutcome::WhiteWin), // that board does not exist
    };
    tournament.set_result(round, board, GameResult::Played(outcome))
}

/// The variables of the specification, written in the same way as TLC but without spaces.
fn state_of(tournament: &Tournament, model: &Model) -> String {
    let text = |value: &str| format!("\"{value}\"");
    let mut participants = Vec::new();
    for player in 1..=model.players {
        let status = match find_participant(tournament, player).map(|p| p.status) {
            None => "None",
            Some(ParticipantStatus::Active) => "Active",
            Some(ParticipantStatus::Withdrawn | ParticipantStatus::Disqualified) => "Left",
        };
        participants.push(text(status));
    }

    let mut requests = Vec::new();
    let mut rounds = Vec::new();
    let mut opponents = Vec::new();
    let mut byes = Vec::new();
    let mut changed = Vec::new();
    let mut results = Vec::new();
    for number in 1..=model.rounds {
        let round = tournament.rounds().iter().find(|r| r.number == number);
        rounds.push(match round {
            Some(round) => text(&format!("{:?}", round.status)),
            None => text("None"),
        });

        let is_changed = round.is_some_and(|round| round.changed_by_hand);
        changed.push(is_changed.to_string().to_uppercase());

        let mut round_requests = Vec::new();
        let mut round_opponents = Vec::new();
        let mut round_byes = Vec::new();
        let mut round_results = Vec::new();
        for player in 1..=model.players {
            let id = participant_id(tournament, player);
            let request = tournament.requested_bye(id, number);
            round_requests.push(text(bye_name(request)));

            let bye = round.and_then(|r| r.byes.iter().find(|b| b.participant == id));
            round_byes.push(text(bye_name(bye.map(|b| b.kind))));

            let pairing =
                round.and_then(|r| r.pairings.iter().find(|p| p.white == id || p.black == id));
            let (opponent, result) = match pairing {
                None => (0, "None"),
                Some(pairing) => {
                    let is_white = pairing.white == id;
                    let opponent = if is_white {
                        pairing.black
                    } else {
                        pairing.white
                    };
                    let result = match pairing.result {
                        None => "None",
                        Some(GameResult::Played(GameOutcome::WhiteWin)) if is_white => "Win",
                        Some(GameResult::Played(GameOutcome::BlackWin)) if !is_white => "Win",
                        Some(_) => "Loss",
                    };
                    (
                        tournament.participant(opponent).unwrap().player_id.0,
                        result,
                    )
                }
            };
            round_opponents.push(opponent.to_string());
            round_results.push(text(result));
        }
        requests.push(tuple(&round_requests));
        opponents.push(tuple(&round_opponents));
        byes.push(tuple(&round_byes));
        results.push(tuple(&round_results));
    }

    // In alphabetical order, like Graph::parse leaves them
    [
        format!("byes={}", tuple(&byes)),
        format!("changed={}", tuple(&changed)),
        format!("opponents={}", tuple(&opponents)),
        format!("participants={}", tuple(&participants)),
        format!("requests={}", tuple(&requests)),
        format!("results={}", tuple(&results)),
        format!("rounds={}", tuple(&rounds)),
        format!("status=\"{:?}\"", tournament.status()),
    ]
    .join("\n")
}

fn bye_name(kind: Option<ByeKind>) -> &'static str {
    match kind {
        None => "None",
        Some(ByeKind::PairingAllocated) => "Allocated",
        Some(ByeKind::HalfPoint) => "Half",
        Some(ByeKind::ZeroPoint) => "Zero",
    }
}

fn tuple(values: &[String]) -> String {
    format!("<<{}>>", values.join(","))
}

/// The graph that TLC writes in the DOT format, with one state or one step per line.
#[derive(Default)]
struct Graph {
    states: HashMap<String, String>, // the variables of each node
    nodes: HashMap<String, String>,  // the node with those variables
    steps: HashMap<String, Vec<(String, String)>>, // action and next node
}

impl Graph {
    fn parse(dot: &str) -> Self {
        let mut graph = Graph::default();
        for line in dot.lines() {
            let Some((node, rest)) = line.split_once(" [label=\"") else {
                continue;
            };
            // The text is the first thing, so the quotes that are not escaped close it
            let label = rest.replace("\\\"", "'");
            let label = label.split('"').next().unwrap().replace('\'', "\"");
            if let Some((from, to)) = node.split_once(" -> ") {
                let steps = graph.steps.entry(from.to_string()).or_default();
                steps.push((label, to.to_string()));
            } else {
                let state = normalize(&label);
                graph.nodes.insert(state.clone(), node.to_string());
                graph.states.insert(node.to_string(), state);
            }
        }
        graph
    }

    /// The steps that change something, with the state where they arrive.
    fn steps_from(&self, state: &str) -> Vec<(&str, &str)> {
        let node = self
            .nodes
            .get(state)
            .unwrap_or_else(|| panic!("the specification cannot reach {state}"));
        let Some(steps) = self.steps.get(node) else {
            return Vec::new();
        };
        steps
            .iter()
            .filter(|(_, next)| next != node)
            .map(|(action, next)| (action.as_str(), self.states[next].as_str()))
            .collect()
    }
}

/// TLC writes `/\\ status = "Draft"\n/\\ rounds = ...`, with the escapes of DOT.
fn normalize(label: &str) -> String {
    let plain = label.replace("\\n", "").replace(' ', "");
    let mut variables: Vec<&str> = plain.split("/\\\\").filter(|v| !v.is_empty()).collect();
    variables.sort();
    variables.join("\n")
}
