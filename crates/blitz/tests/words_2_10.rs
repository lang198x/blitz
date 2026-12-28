//! What Blitz Basic 2.10's own editor makes of a line, compared with ours.
//!
//! We loaded each line of `words-2.10.tsv` into the original editor as text, and had it
//! save them. The second column is what it saved, with each word between `«` and `»`.
//! The first lines are cases that we chose, and the rest were made at random.

use lang198x_blitz::{Profile, Word, kinds, lex, parse};
use lang198x_syntax::{DiagnosticKind, SyntaxKind};
use proptest::prelude::*;

const PROFILE: Profile = Profile::BLITZ_BASIC_2_10;

/// Where each word starts, and its name, from a line with marks.
fn marked(line: &str) -> Vec<(usize, &str)> {
    let mut at = 0;
    let mut words = Vec::new();
    for part in line.split('«') {
        let (word, rest) = part.split_once('»').unwrap_or(("", part));
        if !word.is_empty() {
            words.push((at, word));
        }
        at += word.len() + rest.len();
    }
    words
}

fn words(line: &str) -> Vec<(usize, &'static str)> {
    lex(line, PROFILE)
        .iter()
        .filter_map(|token| Some((token.range().start, token.word()?.name())))
        .collect()
}

#[test]
fn the_original_editor_finds_the_same_words() {
    let (mut found, mut hidden) = (0, 0);
    for line in include_str!("words-2.10.tsv").lines() {
        let (source, saved) = line.split_once('\t').unwrap();
        let tokens = lex(source, PROFILE);
        // After a `$` the editor can miss the start of a string or a comment, and find
        // words inside it. We leave those out.
        let is_hidden = |at: usize| {
            let token = tokens.iter().find(|token| token.range().contains(&at));
            token.is_some_and(|token| {
                [
                    kinds::STRING,
                    kinds::UNTERMINATED_STRING,
                    SyntaxKind::COMMENT,
                ]
                .contains(&token.kind())
            })
        };
        let (inside, expected): (Vec<_>, Vec<_>) = marked(saved)
            .into_iter()
            .partition(|word| is_hidden(word.0));
        assert_eq!(words(source), expected, "{source}");
        found += expected.len();
        hidden += inside.len();
    }
    assert_eq!((found, hidden), (1350, 20));
}

#[test]
fn capital_letters_do_not_matter() {
    for name in ["Print", "print", "PRINT"] {
        assert_eq!(PROFILE.word(name).map(Word::name), Some("Print"));
    }
    assert_eq!(PROFILE.word("Prin"), None);
    assert_eq!(PROFILE.word(""), None);
    // Both are in the table, and the editor uses the first.
    assert_eq!(PROFILE.word("STOP").map(Word::name), Some("Stop"));
}

#[test]
fn a_digit_does_not_hide_a_word() {
    assert_eq!(words("a=1LSL10"), [(3, "LSL")]);
    // The character after a number in hexadecimal is skipped.
    assert_eq!(words("$12Next"), [(4, "EXT")]);
}

#[test]
fn a_comment_goes_on_to_the_end_of_its_line() {
    let kinds: Vec<_> = lex(";a:@b\r\nPrint", PROFILE)
        .iter()
        .map(|token| (token.kind(), token.range()))
        .collect();
    assert_eq!(
        kinds,
        [
            (SyntaxKind::COMMENT, 0..5),
            (SyntaxKind::NEWLINE, 5..7),
            (kinds::WORD, 7..12)
        ]
    );
}

#[test]
fn the_profile_lists_its_words() {
    assert_eq!(PROFILE.name(), "Blitz Basic 2.10");
    assert_eq!(PROFILE.words().count(), 1821);
    assert!(PROFILE.words().is_sorted_by_key(Word::name));
    let word = PROFILE.word("nprint").unwrap();
    assert_eq!((word.name(), word.library()), ("NPrint", None));
    assert_eq!(PROFILE.command("NPrint"), None);
    assert_eq!(PROFILE.commands().count(), 0);
}

#[test]
fn the_grammar_is_reported_as_not_read() {
    let source = "If a=1\n  Print 1\n";
    let found = parse(source, PROFILE).unwrap();
    assert_eq!(found.tree().text(), source);
    let [problem] = found.diagnostics() else {
        panic!("{:?}", found.diagnostics());
    };
    assert_eq!(problem.kind(), DiagnosticKind::Unsupported);
    assert_eq!(
        problem.message(),
        "the grammar of Blitz Basic 2.10 is not read yet"
    );
    assert!(parse("", PROFILE).unwrap().diagnostics().is_empty());
}

proptest! {
    #[test]
    fn no_text_is_lost(source in "(Print|LSL|Even4|[a-f$\"`;.:@é0-9\\n\\r ]){0,20}") {
        let mut end = 0;
        for token in lex(&source, PROFILE) {
            prop_assert_eq!(token.range().start, end);
            prop_assert!(!token.range().is_empty());
            end = token.range().end;
        }
        prop_assert_eq!(end, source.len());
        let found = parse(&source, PROFILE).unwrap();
        prop_assert_eq!(found.tree().text(), source);
    }
}
