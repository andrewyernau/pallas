//! Uses `pallas-cli` as somebody would from a terminal.

use std::path::Path;
use std::process::{Command, Output};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pallas-cli"))
        .args(arguments)
        .output()
        .expect("the program starts")
}

fn text(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("the text is UTF-8")
}

fn path_text(path: &Path) -> &str {
    path.to_str().expect("the path is UTF-8")
}

#[test]
fn checks_the_tournaments_of_other_programs() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let files: Vec<String> = std::fs::read_dir(fixtures)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "trf"))
        .map(|path| path_text(&path).to_string())
        .collect();
    let mut arguments = vec!["check"];
    arguments.extend(files.iter().map(String::as_str));
    let output = run(&arguments);
    assert!(output.status.success(), "{}", text(&output));
}

#[test]
fn generates_the_same_tournaments_again_and_they_are_right() {
    let directory = tempfile::tempdir().unwrap();
    for (output, extra) in [("first", "--seed=7"), ("second", "--seed=7")] {
        let output = directory.path().join(output);
        let result = run(&[
            "generate",
            "--output",
            path_text(&output),
            "--players=31",
            "--rounds=6",
            "--count=2",
            "--baku",
            extra,
        ]);
        assert!(result.status.success());
    }
    let read = |name: &str| std::fs::read_to_string(directory.path().join(name)).unwrap();
    assert_eq!(read("first/7.trf"), read("second/7.trf"));
    assert_ne!(read("first/7.trf"), read("first/8.trf"));

    let file = directory.path().join("first/7.trf");
    let output = run(&["check", path_text(&file)]);
    assert!(output.status.success());
    let expected = "6 rounds with the same pairings, with the same points and ranks";
    assert!(text(&output).contains(expected), "{}", text(&output));

    let output = run(&["standings", path_text(&file), "--tie-breaks", "BH,DE"]);
    let table = text(&output);
    assert!(table.starts_with("Rank\tNumber\tName\tPTS\tBH\tDE\n1\t"));
    assert_eq!(table.lines().count(), 32);
}

#[test]
fn generates_round_robins_with_the_rounds_of_their_players() {
    let directory = tempfile::tempdir().unwrap();
    let arguments = [
        "generate",
        "--output",
        path_text(directory.path()),
        "--players=5",
        "--system=double-round-robin",
        "--withdrawals=10",
    ];
    assert!(run(&arguments).status.success());
    let output = run(&["check", path_text(&directory.path().join("1.trf"))]);
    let expected = "10 rounds with the same pairings, with the same points and ranks";
    assert!(text(&output).contains(expected), "{}", text(&output));

    let mut with_baku = arguments.to_vec();
    with_baku.push("--baku");
    assert!(!run(&with_baku).status.success());
}

/// One round of four players that should be 1-3 and 4-2.
const WRONG_TOURNAMENT: &str = "\
012 Wrong pairing\r\
142 3\r\
152 W\r\
202 TPN\r\
001    1      Player1, Test                     2400                             1.0    1     2 w 1\r\
001    2      Player2, Test                     2300                             0.0    3     1 b 0\r\
001    3      Player3, Test                     2200                             1.0    2     4 w 1\r\
001    4      Player4, Test                     2100                             0.5    4     3 b 0\r";

#[test]
fn explains_every_difference() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("wrong.trf");
    std::fs::write(&file, WRONG_TOURNAMENT).unwrap();
    let output = run(&["check", path_text(&file)]);
    assert_eq!(output.status.code(), Some(1));
    let name = file.display();
    assert_eq!(
        text(&output),
        format!(
            "{name}: round 1 has 1-2 3-4 in the file and 1-3 4-2 calculated\n\
             {name}: player 4 has 0.5 points in the file and 0.0 calculated\n\
             0 of 1 files without differences\n"
        )
    );
}

#[test]
fn says_which_file_cannot_be_checked() {
    let output = run(&["check", "missing.trf"]);
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("cannot read missing.trf"), "{error}");
}
