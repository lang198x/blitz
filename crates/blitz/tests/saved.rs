//! Programs as Blitz Basic 2 saves them. The bytes are made up here, and no real program is
//! stored.

use lang198x_blitz::{Profile, SavedProgram, kinds, parse};
use lang198x_syntax::{DiagnosticKind, TextSize};
use proptest::prelude::*;

/// What is wrong, with its place in the file.
fn problems(bytes: &[u8]) -> Vec<(usize, DiagnosticKind, String)> {
    let program = SavedProgram::new(bytes);
    let found = program.parse().expect("a tree");
    assert_eq!(found.tree().text(), program.text());
    let problems = found.diagnostics().iter().map(|one| {
        let at = program.file_offset(one.range().start());
        let message = one.message().to_owned();
        (at.expect("a place in the file"), one.kind(), message)
    });
    problems.collect()
}

/// Version 2.10 compiled each of these when the names were stored as names, and refused the
/// same text when its editor had made them commands.
#[test]
fn a_stored_name_is_not_a_command() {
    let saved: [&[u8]; 3] = [
        b"date$=\"x\":\x80\x02\0",
        b"#TRUE=1:\x80\x02\0",
        b"\x80\x01 .t\0volume.w\0\x80\x02 \x80\x01\0",
    ];
    for bytes in saved {
        assert_eq!(problems(bytes), [], "{bytes:?}");
        let text = SavedProgram::new(bytes).text().to_owned();
        let typed = parse(&text, Profile::BLITZ_BASIC_2_10).expect("a tree");
        assert!(!typed.diagnostics().is_empty(), "{text}");
    }
}

#[test]
fn a_report_has_its_place_in_the_file() {
    let found = problems(b"a=1\0\x80\x0B a=1 \x80\x21 b=\0");
    let [(at, DiagnosticKind::Invalid, message)] = &found[..] else {
        panic!("{found:?}");
    };
    // The end of the second line, where the value should be.
    assert_eq!((*at, message.as_str()), (16, "a value is missing"));
}

#[test]
fn every_place_in_the_listing_has_a_place_in_the_file() {
    let program = SavedProgram::new(b"\x80\x0B 1\0b");
    assert_eq!(program.text(), "If 1\nb");
    let places = (0..8).map(|at| program.file_offset(TextSize::new(at)));
    let expected = [
        Some(0),
        Some(0),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        None,
    ];
    assert_eq!(places.collect::<Vec<_>>(), expected);
}

#[test]
fn a_command_without_a_name_is_unknown() {
    let found = problems(b"a=1:\x9B\x01 5\0");
    let [(4, DiagnosticKind::Unknown, _)] = &found[..] else {
        panic!("{found:?}");
    };
}

#[test]
fn plain_text_is_split_as_the_editor_does() {
    let program = SavedProgram::new(b"print 1\nEnd\n");
    let tokens = program.tokens();
    assert_eq!(tokens[0].kind(), kinds::WORD);
    assert_eq!(problems(b"print 1\nEnd\n"), []);
}

proptest! {
    #[test]
    fn any_file_has_a_tree(bytes in prop::collection::vec(any::<u8>(), 0..200)) {
        problems(&bytes);
    }

    #[test]
    fn something_like_a_program_has_a_tree(
        parts in prop::collection::vec(
            prop_oneof![
                (0x80_u8..0x82, any::<u8>()).prop_map(|(high, low)| vec![high, low]),
                "[ -~]{1,3}".prop_map(String::into_bytes),
                Just(vec![0]),
            ],
            0..40,
        )
    ) {
        problems(&parts.concat());
    }
}
