# Contributing to Pallas

Thank you for your interest. Bug reports, corrections from arbiters and code are all welcome.

## Reporting a problem

Open an issue and tell us what you did, what you expected and what happened. When the problem is about a pairing, a tie-break or a rating, quote the article of the [FIDE Handbook](https://handbook.fide.com) that applies and attach the tournament if you can. Remember that issues are public, so remove the personal data of the players first.

## Changing the code

Every change starts from an issue and arrives in its own pull request, so for anything bigger than a small fix please open the issue first and let us agree on the approach. Create a branch from `main`, and explain in the pull request what changes and why in a few sentences.

Before opening it, make sure that these commands finish without errors.

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The code should be easy to read a year from now. Prefer the direct solution, clear names and short functions over clever abstractions, and add a comment only when the reason is not obvious from the code.

## Changing the engine

The code in `src/engine` implements the FIDE rules, and each rule names the article that it comes from. If you touch it, keep those references and add a test for the case that you are fixing.

The tests replay tournaments that other programs have paired. The sample in the repository is small, so changes to the pairings or to the tie-breaks should also be compared with a larger set. Generate the tournaments with [bbpPairings](https://github.com/BieremaBoyzProgramming/bbpPairings), put the TRF files in a directory and run this.

```sh
PALLAS_TRF_DIR=/path/to/files cargo test --release --test dutch_pairings
```

## Changing the life of the tournament

What can be done in each status of the tournament and of its rounds is also written in TLA+, in `spec/Tournament.tla`. When you change one, change the other and run this script, which needs Java.

```sh
spec/check.sh
```

## License

By contributing you agree that your work is distributed under the [MIT license](LICENSE) of the project.
