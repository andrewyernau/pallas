# FIDE endorsement

FIDE has not endorsed Pallas. This document says what an endorsed program needs, what Pallas already does and what is missing, so that the way there is clear.

Only the FIDE Technical Commission can endorse a program. Our tests, the comparison with other programs and the TLA+ specification are evidence that the engine is correct, but they do not replace that decision.

The requirements come from article 7 of [C.02.03](https://handbook.fide.com/chapter/ChessEquipmentWithElectronicComponenets032026), in force since 1 March 2026, and from its annexes about the tournament file (TRF26), the tie-breaks (MTB26) and the codes of the tournament types (ETT26).

## What the program must do

| Requirement | Article | Pallas |
| --- | --- | --- |
| Pair with at least one FIDE Swiss system | 7.1.1 | Done with the Dutch system of 2026 |
| Offer all the FIDE acceleration methods | 7.1.1 | Done with the Baku acceleration |
| Calculate the mandatory tie-breaks | 7.1.1 | Some are missing, see below |
| Import the FIDE rating lists | 7.1.1 | Missing |
| Interface in English | 7.1.3 | Missing, the interface is only in Spanish |
| Full user manual or online help | 7.1.3 | Missing |
| Import and export tournaments in TRF26 and the older versions | 7.1.3 and 7.2.1 | Missing, only the tests read a small part of the format |
| Free checker of pairings and tie-breaks for the command line | 7.1.3 and 7.2.3 | Missing |
| Free generator of random tournaments | 7.1.3 and 7.2.4 | Missing |
| A controlled environment for the tests of the commission | 7.1.3 | Missing |

Changing the pairings by hand is allowed as long as it does not compromise the declared system (7.1.4). Pallas does not offer it yet.

## Tie-breaks

These are the mandatory tie-breaks for individual tournaments that Pallas does not calculate yet.

- Koya (KS), also with a limit (KS/Lx)
- Sonneborn-Berger and progressive scores with the second cut (SB/C2 and PS/C2)
- Average rating of opponents with the second cut and with the medians (ARO/C2, ARO/M1 and ARO/M2)
- Fore Buchholz with its cuts and medians
- Average of opponents' Fore Buchholz (AOB/F)
- The variants that count the forfeits as played games (/P)
- Rating and pairing number in reverse order (RTNG/R and TPN/R)

The annex also has tie-breaks for teams, and Pallas does not support team tournaments.

## Evidence

| What | How it is checked | Where |
| --- | --- | --- |
| Pairings of the Dutch system | Every round of random tournaments must be the same as in bbpPairings 6.0, an independent program | A sample in `cargo test`, and 1,000 tournaments in every pull request with `tests/tools/compare_with_bbp_pairings.sh` |
| Baku acceleration | bbpPairings must accept the tournaments that Pallas pairs | `tests/baku_acceleration.rs`, by hand |
| Tie-breaks | The values must be the same as in TieBreakServer, the reference of the Technical Commission | A sample in `cargo test` |
| Life of the tournament and its rounds | TLC visits every state of a small tournament, and the Rust code must accept and reject the same steps | `spec/check.sh`, in every pull request |
| Rating changes | Only with cases worked out by hand | Unit tests in `src/engine/rating.rs` |

The specification covers the order of the operations and the basic rules, such as not meeting the same opponent twice. It does not cover the criteria of the Dutch system, which are checked against bbpPairings, nor the interface or the database.

The comparison with bbpPairings has one known difference. In accelerated tournaments that program does not round the upper group to an even number, as article 1.2 of C.04.7 asks, so the tests give it the virtual points explicitly.

## What we still have to ask

The public text does not say how much the procedure costs, who can apply or how many differences are accepted in the tests. The commission has to confirm it before we apply. The certificate is valid for a cycle of at least three years (7.3), so the program also has to follow the changes of the rules.
