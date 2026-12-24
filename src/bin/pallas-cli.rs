//! Pallas without a window, to check tournaments and to generate random ones.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use pallas::engine::standings::standings;
use pallas::generator::{Settings, generate};
use pallas::model::tie_breaks::TieBreak;
use pallas::model::tournaments::{AccelerationSystem, PairingSystem};
use pallas::trf::{Report, check, write};

/// Checks chess tournaments with the FIDE rules and generates random ones, in TRF26 files
#[derive(Parser)]
#[command(name = "pallas-cli", version)]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Repeat the pairings, the points and the ranks of each file and show what is different
    ///
    /// The ranks are only checked when the file says its tie-breaks. The exit code is 1 when
    /// there is a difference, or a file that cannot be checked.
    Check {
        #[arg(required = true)]
        files: Vec<PathBuf>,
    },
    /// Show the standings of a file with the values of the tie-breaks, separated by tabs
    Standings {
        file: PathBuf,
        /// Codes to use instead of those of the file, for instance BH/C1,BH,SB
        #[arg(long, value_delimiter = ',', value_parser = tie_break)]
        tie_breaks: Vec<TieBreak>,
    },
    /// Play random tournaments and write one file for each
    Generate(GenerateArguments),
}

/// The percentages go from 0 to 100.
#[derive(Args)]
struct GenerateArguments {
    /// Directory for the files, called like the seed of each tournament
    #[arg(long, default_value = ".")]
    output: PathBuf,
    /// How many tournaments
    #[arg(long, default_value_t = 1)]
    count: u64,
    /// Seed of the first tournament. The next ones use the following numbers
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u16).range(2..=9999))]
    players: u16,
    #[arg(long, value_enum, default_value_t = System::Dutch)]
    system: System,
    /// Only for the Dutch system, because the others depend on the number of players
    #[arg(long, default_value_t = 9, value_parser = clap::value_parser!(u8).range(1..=99))]
    rounds: u8,
    #[arg(long, default_value_t = 1400, value_parser = clap::value_parser!(u16).range(1..=3000))]
    lowest_rating: u16,
    #[arg(long, default_value_t = 2400, value_parser = clap::value_parser!(u16).range(1..=3000))]
    highest_rating: u16,
    /// Use the Baku acceleration with the Dutch system
    #[arg(long)]
    baku: bool,
    /// Tie-breaks of the tournament, in order. The usual ones are BH/C1,BH,SB with the Dutch
    /// system and DE,WIN,SB,KS in a round robin
    #[arg(long, value_delimiter = ',', value_parser = tie_break)]
    tie_breaks: Vec<TieBreak>,
    /// Percentage of draws between players with the same rating
    #[arg(long, default_value_t = 30, value_parser = percentage())]
    draws: u8,
    /// Percentage of games where somebody does not show up
    #[arg(long, default_value_t = 2, value_parser = percentage())]
    forfeits: u8,
    /// Percentage of players who ask for a half-point bye in each round
    #[arg(long, default_value_t = 2, value_parser = percentage())]
    half_point_byes: u8,
    /// Percentage of players who announce that they will miss each round
    #[arg(long, default_value_t = 1, value_parser = percentage())]
    absences: u8,
    /// Percentage of players who leave the tournament after each round
    #[arg(long, default_value_t = 1, value_parser = percentage())]
    withdrawals: u8,
}

#[derive(Clone, Copy, ValueEnum)]
enum System {
    Dutch,
    RoundRobin,
    DoubleRoundRobin,
}

fn percentage() -> clap::builder::RangedI64ValueParser<u8> {
    clap::value_parser!(u8).range(0..=100)
}

fn tie_break(code: &str) -> Result<TieBreak, String> {
    TieBreak::from_code(code).ok_or_else(|| "this tie-break does not exist".to_string())
}

fn main() -> ExitCode {
    let result = match Arguments::parse().command {
        Command::Check { files } => Ok(check_files(&files)),
        Command::Standings { file, tie_breaks } => show_standings(&file, tie_breaks),
        Command::Generate(arguments) => generate_files(&arguments),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn read_and_check(file: &Path) -> Result<Report, Box<dyn Error>> {
    let content =
        std::fs::read(file).map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    Ok(check(&content).map_err(|error| format!("{}: {error}", file.display()))?)
}

/// Returns whether all of them are right.
fn check_files(files: &[PathBuf]) -> bool {
    let mut correct = 0;
    for file in files {
        let report = match read_and_check(file) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("error: {error}");
                continue;
            }
        };
        let name = file.display();
        for difference in &report.differences {
            println!("{name}: {difference}");
        }
        if report.differences.is_empty() {
            correct += 1;
            let checked = match (report.checked_points, report.checked_ranks) {
                (true, true) => "with the same points and ranks",
                (true, false) => "with the same points, the ranks were not checked",
                _ => "the points and the ranks were not checked",
            };
            let rounds = report.tournament.rounds().len();
            println!("{name}: {rounds} rounds with the same pairings, {checked}");
        }
    }
    println!("{correct} of {} files without differences", files.len());
    correct == files.len()
}

fn show_standings(file: &Path, tie_breaks: Vec<TieBreak>) -> Result<bool, Box<dyn Error>> {
    let tournament = read_and_check(file)?.tournament;
    let tie_breaks = if tie_breaks.is_empty() {
        tournament.config().tie_breaks.clone()
    } else {
        tie_breaks
    };
    let codes = tie_breaks.iter().map(|tie_break| tie_break.code());
    let titles: Vec<String> = codes.collect();
    println!("Rank\tNumber\tName\tPTS\t{}", titles.join("\t"));
    for standing in standings(&tournament, &tie_breaks) {
        let Some(participant) = tournament.participant(standing.participant) else {
            continue;
        };
        print!(
            "{}\t{}\t{}, {}\t{:.1}",
            standing.rank,
            participant.pairing_number,
            participant.last_name,
            participant.first_name,
            f64::from(standing.points) / 2.0
        );
        for value in standing.tie_breaks {
            print!("\t{value:.2}");
        }
        println!();
    }
    Ok(true)
}

/// Returns whether all of them could be played until the end.
fn generate_files(arguments: &GenerateArguments) -> Result<bool, Box<dyn Error>> {
    if arguments.lowest_rating > arguments.highest_rating {
        return Err("the lowest rating is above the highest one".into());
    }
    let (system, usual_tie_breaks) = match arguments.system {
        System::Dutch => (PairingSystem::FideDutch, "BH/C1,BH,SB"),
        System::RoundRobin => (PairingSystem::RoundRobin, "DE,WIN,SB,KS"),
        System::DoubleRoundRobin => (PairingSystem::DoubleRoundRobin, "DE,WIN,SB,KS"),
    };
    if arguments.baku && system.is_round_robin() {
        return Err("a round robin has no acceleration".into());
    }
    let tie_breaks = if arguments.tie_breaks.is_empty() {
        let codes = usual_tie_breaks.split(',');
        codes.filter_map(TieBreak::from_code).collect()
    } else {
        arguments.tie_breaks.clone()
    };
    let settings = Settings {
        players: arguments.players,
        system,
        rounds: arguments.rounds,
        lowest_rating: arguments.lowest_rating,
        highest_rating: arguments.highest_rating,
        acceleration: arguments.baku.then_some(AccelerationSystem::Baku),
        tie_breaks,
        draws: arguments.draws,
        forfeits: arguments.forfeits,
        half_point_byes: arguments.half_point_byes,
        absences: arguments.absences,
        withdrawals: arguments.withdrawals,
    };
    std::fs::create_dir_all(&arguments.output)?;
    let mut generated = 0;
    for number in 0..arguments.count {
        let seed = arguments.seed.wrapping_add(number);
        match generate(&settings, seed) {
            Ok(tournament) => {
                std::fs::write(
                    arguments.output.join(format!("{seed}.trf")),
                    write(&tournament),
                )?;
                generated += 1;
            }
            Err(error) => eprintln!("error: seed {seed}: {error}"),
        }
    }
    println!("{generated} of {} tournaments generated", arguments.count);
    Ok(generated == arguments.count)
}
