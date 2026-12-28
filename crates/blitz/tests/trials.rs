//! Compares the parser with what AmiBlitz 3.15.0 did.
//!
//! `trials.txt` has one program on each line, after what AmiBlitz 3.15.0 did with it.

use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind;

/// The parser does not read `NPrint` yet, so this turns the values that it prints into
/// assignments. The `+` turns off the check of the type of `r`.
fn without_print(program: &str) -> String {
    let mut result = String::new();
    for (at, part) in program.split("NPrint ").enumerate() {
        if at == 0 {
            result.push_str(part);
            continue;
        }
        result.push_str("+r=");
        let (mut depth, mut quoted, mut done) = (0_i32, false, false);
        for letter in part.chars() {
            quoted ^= letter == '"';
            match letter {
                '(' | '{' | '[' if !quoted => depth += 1,
                ')' | '}' | ']' if !quoted => depth -= 1,
                ':' | '\n' => done = true,
                _ => {}
            }
            if letter == ',' && !quoted && !done && depth == 0 {
                result.push_str("\n+r=");
            } else {
                result.push(letter);
            }
        }
    }
    result
}

#[test]
fn the_parser_agrees_with_amiblitz() {
    let mut wrong = Vec::new();
    let mut count = 0;
    for line in include_str!("trials.txt").lines() {
        if line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(3, '|');
        let [Some(result), Some(_), Some(program)] = [parts.next(), parts.next(), parts.next()]
        else {
            panic!("{line}")
        };
        let source = without_print(&program.replace(" / ", "\n"));
        let found = parse(&source, Profile::AMIBLITZ_3_15_0).expect("a tree");
        let invalid = found
            .diagnostics()
            .iter()
            .any(|one| one.kind() == DiagnosticKind::Invalid);
        let expected = match result {
            "accepted" | "missed" => false,
            "refused" => true,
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
