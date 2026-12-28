//! Compares the parser with what AmiBlitz 3.15.0 and Blitz Basic 2.10 did.
//!
//! Each file has one program on each line, after what the original did with it.

use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind;

#[test]
fn the_parser_agrees_with_amiblitz() {
    compare(include_str!("trials.txt"), Profile::AMIBLITZ_3_15_0);
}

#[test]
fn the_parser_agrees_with_blitz_basic_2() {
    compare(include_str!("trials-2.10.txt"), Profile::BLITZ_BASIC_2_10);
}

fn compare(trials: &str, profile: Profile) {
    let mut wrong = Vec::new();
    let mut count = 0;
    for line in trials.lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, '|');
        let [Some(result), Some(_), Some(program)] = [parts.next(), parts.next(), parts.next()]
        else {
            panic!("{line}")
        };
        let source = program.replace(" / ", "\n");
        let found = parse(&source, profile).expect("a tree");
        assert_eq!(found.tree().text(), source);
        let invalid = found
            .diagnostics()
            .iter()
            .any(|one| one.kind() == DiagnosticKind::Invalid);
        let expected = match result {
            "accepted" | "missed" => false,
            "refused" | "strict" => true,
            other => panic!("{other}"),
        };
        if invalid != expected {
            wrong.push(line);
        }
        count += 1;
    }
    assert!(count > 100, "only {count} trials");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
