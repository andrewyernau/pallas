# Pallas

Pallas is a desktop application to run chess tournaments with the FIDE rules. It is meant for arbiters who want something simple, with ordinary menus and one window, that works without an internet connection.

With the current version you can create a Swiss tournament or a round robin, register the players, pair each round, write down the results and follow the standings. Before you publish a round of a Swiss tournament you can swap players or turn around the colors of a board, and Pallas warns you if that breaks a rule. The listings can be exported to Excel and to PDF, and the whole tournament can be exported to TRF26, the file of FIDE, or imported from it to go on with a tournament of another program. Every tournament is saved on your computer as you work. The [user manual](docs/manual.md) explains it step by step, and it is also in the Help menu, in English and in [Spanish](docs/manual.es.md).

Pallas is young and FIDE has not endorsed it. Until it does, check with your federation before using it in a rated tournament. The document about the [FIDE endorsement](docs/fide-endorsement.md) explains what is done and what is missing.

## The rules it follows

The rounds are paired with the FIDE (Dutch) system in force since February 2026 (C.04.3), with the Baku acceleration as an option (C.04.7). Round robins, single or double, follow the Berger tables (C.05), and the numbers of the players can be drawn by lots or follow the rating. The standings can use all the individual tie-breaks of C.07, and there are listings with the rating changes of B.02 and with the crosstable of a round robin. A tournament file from before 2026 can also be imported.

The exported file has what FIDE asks for in the report of a rated tournament, with the arbiters, the date of each round, and the sex and the date of birth of the players. When something is missing, Pallas tells you after exporting it.

The interface and the listings are in Spanish or in English. Pallas starts with the language of your system, and you can change it in the View menu. Team tournaments are still to be done, and you can follow them in the [issues](https://github.com/andrewyernau/pallas/issues).

## Installing it

Download the file for your system from the [latest version](https://github.com/andrewyernau/pallas/releases/latest), extract it and open `pallas`. There is nothing to install.

The program is not signed yet, so Windows and macOS warn the first time that you open it. On Windows choose "More info" and "Run anyway". On macOS allow it in the privacy and security settings.

## The FIDE rating list

Download `players_list.zip` from the [FIDE page of rating lists](https://ratings.fide.com/download_lists.phtml) and choose it in "Import the FIDE rating list...", in the File menu. It takes a few seconds and you do not have to extract it.

From then on, when you add a player, Pallas offers those of the list while you type the last name or the FIDE ID, and fills in the federation, the title, the ratings and the K factor. When you import the list of another month, the players that you had saved with their FIDE ID get the new ratings, also in the tournaments with the registration still open.

## Checking and generating tournaments

The download also has `pallas-cli`, a program for the terminal. It pairs again every round of a TRF26 file, calculates the points and the ranks, and shows what is different. It can also play random tournaments with the number of players, the rounds and the results that you choose.

```sh
pallas-cli check tournament.trf
pallas-cli standings tournament.trf --tie-breaks BH/C1,BH,SB
pallas-cli generate --players 80 --rounds 9 --baku --count 10 --output tournaments
pallas-cli generate --system round-robin --players 10 --output tournaments
```

Every option is explained in `pallas-cli generate --help`.

## Building it

You need a recent stable version of [Rust](https://rustup.rs) and a C compiler, because SQLite is compiled with the application.

```sh
git clone https://github.com/andrewyernau/pallas
cd pallas
cargo run --release
```

The players and the tournaments are kept in a single file called `pallas.db`. On Linux it is in `~/.local/share/pallas`, on Windows in `%APPDATA%\Pallas\data` and on macOS in `~/Library/Application Support/Pallas`. Copy that file to make a backup. The rating list is in `fide_list.db`, next to it, and you can download it again at any moment.

## How it is checked

Pallas does not only trust its own tests. The pairings are compared with those of [bbpPairings](https://github.com/BieremaBoyzProgramming/bbpPairings), an independent program that implements the same rules, and the tie-breaks with the values of TieBreakServer, the reference of the FIDE Technical Commission. A sample of those tournaments is in `tests/fixtures` and runs with `cargo test`, and each change is also compared with bbpPairings in a thousand random tournaments.

What the arbiter can do at each moment, from the draft of the tournament to the archive, is specified in TLA+ in [spec/Tournament.tla](spec/Tournament.tla). TLC visits every state of a small tournament to look for a case that breaks the rules, and a test walks through the same states with the Rust code to confirm that it does what the specification says.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you start. If Pallas pairs a round in a way that you think is wrong, please open an issue with the tournament and the article of the handbook that it breaks.

## License

Pallas is distributed under the [MIT license](LICENSE).
