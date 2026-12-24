# FIDE endorsement

FIDE has not endorsed Pallas. This document says what an endorsed program needs, what Pallas already does and what is missing, so that the way there is clear.

Only the FIDE Technical Commission can endorse a program. Our tests, the comparison with other programs and the TLA+ specification are evidence that the engine is correct, but they do not replace that decision.

The requirements come from article 7 of [C.02.03](https://handbook.fide.com/chapter/ChessEquipmentWithElectronicComponenets032026), in force since 1 March 2026, and from its annexes about the tournament file (TRF26), the tie-breaks (MTB26) and the codes of the tournament types (ETT26).

## What the program must do

| Requirement | Article | Pallas |
| --- | --- | --- |
| Pair with at least one FIDE Swiss system | 7.1.1 | Done with the Dutch system of 2026 |
| Offer all the FIDE acceleration methods | 7.1.1 | Done with the Baku acceleration |
| Calculate the mandatory tie-breaks | 7.1.1 | Done for individual tournaments, see below |
| Import the FIDE rating lists | 7.1.1 | Done with the combined list in text |
| Interface in English | 7.1.3 | Done, the arbiter can choose English or Spanish |
| Full user manual or online help | 7.1.3 | Done, in the Help menu and in [docs/manual.md](manual.md) |
| Import and export tournaments in TRF26 and the older versions | 7.1.3 and 7.2.1 | Done for individual tournaments, see below |
| Free checker of pairings and tie-breaks for the command line | 7.1.3 and 7.2.3 | Done with `pallas-cli check` and `pallas-cli standings` |
| Free generator of random tournaments | 7.1.3 and 7.2.4 | Done with `pallas-cli generate` |
| A controlled environment for the tests of the commission | 7.1.3 | Missing |

Changing the pairings by hand is allowed as long as it does not compromise the declared system (7.1.4). In Pallas the arbiter can do it until the round is published. The round is marked as changed, there is a warning for each basic rule that it breaks, and `pallas-cli check` shows every difference with the calculated pairing.

## Tie-breaks

Pallas calculates every tie-break that the annex lists for individual tournaments, with the same codes. The limit of Koya (KS/Lx) can be moved up to four half points in each direction.

In a round robin the forfeits count like any other game, as article 15.2 of C.07 says, and the tie-breaks that come from Buchholz are not accepted (article 8). When somebody leaves before playing half of their games, the results stay in the table and are rated, but they do not count in the standings (C.05, 6.6).

The annex also has tie-breaks for teams, and Pallas does not support team tournaments.

## Tournament file

Pallas writes TRF26 and also reads the older files, with their XXR, XXC and XXA lines. When a file has something that Pallas cannot respect, such as teams, prohibited pairings, full-point byes or another pairing system, it is rejected with an explanation instead of being imported with changes.

A round robin is exported as `BERGER_ROUNDROBIN` or `FIDE_DOUBLEROUNDROBIN`. The file cannot say that somebody left before playing half of their games, so Pallas finds it out from the points when it imports one. A round robin that is not over has to follow the Berger tables to be imported.

The file has the data that a report for rating needs, which are the arbiters, the federation, the date of each round, and the sex and the date of birth of the players. The arbiter can complete them until the tournament is archived, and the application says what is missing when it exports a tournament that is rated by FIDE. No report made with Pallas has been sent to FIDE yet.

## Checker and generator

The checker repeats the pairings, the points and the ranks of a file with the same engine as the application. A TRF26 file does not have the values of the tie-breaks, only the ranks that come from them, so `pallas-cli standings` shows the values to compare them with another program.

The regulations leave the details of both tools to the TEC Manual of the commission, which we have not found published.

## Evidence

| What | How it is checked | Where |
| --- | --- | --- |
| Pairings of the Dutch system | Every round of random tournaments must be the same as in bbpPairings 6.0, an independent program | A sample in `cargo test`, and 1,000 tournaments in every pull request with `tests/tools/compare_with_bbp_pairings.sh` |
| Baku acceleration | bbpPairings must accept the random tournaments that Pallas generates, with and without it | 1,000 tournaments in every pull request with the same script |
| Tie-breaks | The values must be the same as in TieBreakServer, the reference of the Technical Commission | A sample in `cargo test`. The 55 codes were also compared by hand in 800 tournaments, without differences |
| Round robins | The pairings must be those of the Berger tables of C.05, and everybody must meet everybody with balanced colors from 2 to 60 players. The tie-breaks must be the same as in TieBreakServer | `tests/round_robin.rs` and unit tests in `src/engine/pairing/round_robin.rs`. 24 codes were also compared by hand in 400 tournaments without withdrawals, without differences |
| Tournament file | A tournament that is exported and imported again must have the same rounds, boards and standings, and bbpPairings must accept the file | `tests/trf.rs`, with a sample in `cargo test` and 1,000 tournaments in every pull request. bbpPairings also accepted by hand 5,024 exported tournaments, and TieBreakServer read 200 of them with the same tie-breaks |
| Life of the tournament and its rounds | TLC visits every state of a small tournament, and the Rust code must accept and reject the same steps | `spec/check.sh`, in every pull request |
| Rating changes | The calculations that FIDE published for 533 standard games of 55 players. The first rating of an unrated player, rapid and blitz, and players rated 2650 or more only have cases worked out by hand | `tests/rating_changes.rs` and unit tests in `src/engine/rating.rs` |

The specification only describes Swiss tournaments. It covers the order of the operations and the basic rules, such as not meeting the same opponent twice. It does not cover the criteria of the Dutch system, which are checked against bbpPairings, nor the interface or the database.

The comparison with bbpPairings has one known difference. In accelerated tournaments that program does not round the upper group to an even number, as article 1.2 of C.04.7 asks, so the files give it the virtual points explicitly. It also has other codes for the systems of 2026, so the line 192 is removed before giving it the files.

## What we still have to ask

The public text does not say how much the procedure costs, who can apply or how many differences are accepted in the tests. The commission has to confirm it before we apply. The certificate is valid for a cycle of at least three years (7.3), so the program also has to follow the changes of the rules.
