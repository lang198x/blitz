//! What the splitter makes of short programs.
//!
//! The rules come from reading AmiBlitz 3's source. Trials in AmiBlitz 3.15.0 confirmed
//! those for capital letters, digits next to words, and comments that end early.

use lang198x_blitz::{Profile, kinds, lex};
use lang198x_syntax::SyntaxKind;
use proptest::prelude::*;

const PROFILE: Profile = Profile::AMIBLITZ_3_15_0;

/// The tokens of a program, without its spaces, as `KIND text`.
fn shown(source: &str) -> Vec<String> {
    lex(source, PROFILE)
        .iter()
        .filter(|token| token.kind() != SyntaxKind::WHITESPACE)
        .map(|token| {
            let kind = kinds::name(token.kind()).unwrap_or("?");
            format!("{kind} {}", &source[token.range()])
        })
        .collect()
}

fn words(source: &str) -> Vec<&'static str> {
    lex(source, PROFILE)
        .iter()
        .filter_map(|token| token.word().map(|word| word.name()))
        .collect()
}

#[test]
fn a_program_becomes_words_names_and_symbols() {
    assert_eq!(
        shown("While Joyb(0)=0 : x.w+4 : Wend ; steer\n"),
        [
            "WORD While",
            "WORD Joyb",
            "L_PAREN (",
            "INTEGER 0",
            "R_PAREN )",
            "OPERATOR =",
            "INTEGER 0",
            "COLON :",
            "IDENT x",
            "DOT .",
            "IDENT w",
            "OPERATOR +",
            "INTEGER 4",
            "COLON :",
            "WORD Wend",
            "COMMENT ; steer",
            "NEWLINE \n",
        ]
    );
}

#[test]
fn capital_letters_matter() {
    assert_eq!(words("NPrint a"), ["NPrint"]);
    assert_eq!(words("nprint a : NPRINT a"), [""; 0]);
    // `AND` is the operator. `and` is an instruction of a PowerPC processor.
    let and = PROFILE.word("AND").unwrap();
    assert!(and.is_built_in());
    assert_eq!(and.library(), None);
    assert!(!PROFILE.word("and").unwrap().is_built_in());
}

#[test]
fn a_word_must_be_whole() {
    for name in ["Printer", "Print_2", "Print2", "_Print", "2Print"] {
        assert_eq!(words(name), [""; 0], "{name}");
    }
    assert_eq!(words("(Print)"), ["Print"]);
    // A digit hides the word after it, so spaces matter here.
    assert_eq!(words("a=1LSL 7"), [""; 0]);
    assert_eq!(words("a=1 LSL 7"), ["LSL"]);
}

#[test]
fn some_symbols_say_that_a_name_follows() {
    for source in [
        "#Print", ".Print", "'Print", "@Print", "a\\Print", "$xPrint",
    ] {
        assert_eq!(words(source), [""; 0], "{source}");
    }
    assert_eq!(words("!Print"), ["Print"]);
    assert_eq!(words("?Print"), ["Print"]);
}

#[test]
fn a_dollar_or_a_hash_can_be_part_of_a_word() {
    assert_eq!(
        shown("Left$(a$,1)")[..3],
        ["WORD Left$", "L_PAREN (", "IDENT a$"]
    );
    assert_eq!(shown("Bin#(1)")[0], "WORD Bin#");
    // `Print` is a word, and `Print$` is not.
    assert_eq!(shown("Print$"), ["WORD Print", "DOLLAR $"]);
    assert_eq!(shown("MOVEQ#1,d0")[..2], ["WORD MOVEQ", "HASH #"]);
    assert_eq!(shown("name$bPrint"), ["IDENT name$", "IDENT bPrint"]);
}

#[test]
fn numbers_keep_their_base_point_and_exponent() {
    for (source, expected) in [
        ("$2Aff", "INTEGER $2Aff"),
        ("%1010", "INTEGER %1010"),
        ("1.5", "DECIMAL 1.5"),
        ("1.", "DECIMAL 1."),
        (".5", "DECIMAL .5"),
        ("1e5", "DECIMAL 1e5"),
        ("1.5E-3", "DECIMAL 1.5E-3"),
    ] {
        assert_eq!(shown(source), [expected], "{source}");
    }
    assert_eq!(shown("4.l"), ["INTEGER 4", "DOT .", "IDENT l"]);
    assert_eq!(shown("1..2"), ["INTEGER 1", "DOT .", "DECIMAL .2"]);
    assert_eq!(shown("1end"), ["INTEGER 1", "IDENT end"]);
    assert_eq!(shown("a.5"), ["IDENT a", "DOT .", "INTEGER 5"]);
    assert_eq!(shown("%2"), ["UNKNOWN %", "INTEGER 2"]);
}

#[test]
fn strings_and_comments_hide_words() {
    assert_eq!(
        shown("\"Print ;\" ;Print \"a"),
        ["STRING \"Print ;\"", "COMMENT ;Print \"a"]
    );
    assert_eq!(
        shown("Print \"a\r\nEnd ;b\r\n"),
        [
            "WORD Print",
            "UNTERMINATED_STRING \"a",
            "NEWLINE \r\n",
            "WORD End",
            "COMMENT ;b",
            "NEWLINE \r\n",
        ]
    );
    assert_eq!(shown("\"a"), ["UNTERMINATED_STRING \"a"]);
    assert_eq!(shown(";\n;"), ["COMMENT ;", "NEWLINE \n", "COMMENT ;"]);
}

#[test]
fn pairs_of_symbols_are_one_operator() {
    for pair in ["<<", ">>", "<>", "><", "<=", "=<", ">=", "=>"] {
        let source = format!("a{pair}b");
        assert_eq!(shown(&source)[1], format!("OPERATOR {pair}"));
    }
    assert_eq!(shown("a=-b")[1..3], ["OPERATOR =", "OPERATOR -"]);
}

#[test]
fn every_other_symbol_has_its_kind() {
    assert_eq!(
        shown("!m{`1,`@} ?a [b] 'c ~é\0"),
        [
            "BANG !",
            "IDENT m",
            "L_BRACE {",
            "MACRO_PARAMETER `1",
            "COMMA ,",
            "MACRO_PARAMETER `@",
            "R_BRACE }",
            "QUESTION ?",
            "IDENT a",
            "L_BRACK [",
            "IDENT b",
            "R_BRACK ]",
            "APOSTROPHE '",
            "IDENT c",
            "UNKNOWN ~",
            "UNKNOWN é",
            "UNKNOWN \0",
        ]
    );
    assert_eq!(
        shown("@a\\b"),
        ["AT @", "IDENT a", "BACKSLASH \\", "IDENT b"]
    );
}

#[test]
fn tabs_and_stray_returns_are_space() {
    let kinds: Vec<_> = lex("\t \r\r\n", PROFILE)
        .iter()
        .map(|token| (token.kind(), token.range()))
        .collect();
    assert_eq!(
        kinds,
        [(SyntaxKind::WHITESPACE, 0..3), (SyntaxKind::NEWLINE, 3..5)]
    );
}

#[test]
fn a_word_says_where_it_comes_from() {
    let bank = PROFILE.word("InitBank").unwrap();
    assert_eq!(bank.library(), Some("banklib"));
    assert!(!bank.is_built_in());
    // AmiBlitz 3 does not name the library that this comes from.
    let mask = PROFILE.word("MakeMask").unwrap();
    assert_eq!((mask.is_built_in(), mask.library()), (false, None));
    let new = PROFILE.word("NEWTYPE").unwrap();
    assert_eq!((new.name(), new.number()), ("NEWTYPE", 0x8001));
    assert_eq!(PROFILE.name(), "AmiBlitz 3.15.0");
}

#[test]
fn the_table_is_in_order_and_every_word_can_be_found() {
    let all: Vec<_> = PROFILE.words().collect();
    assert_eq!(all.len(), 4652);
    assert!(all.is_sorted_by(|a, b| a.name() < b.name()));
    assert!(
        all.iter()
            .all(|word| PROFILE.word(word.name()) == Some(*word))
    );
    let numbers: std::collections::BTreeSet<_> = all.iter().map(|word| word.number()).collect();
    assert_eq!(numbers.len(), all.len());
}

#[test]
fn a_kind_that_is_not_ours_has_no_name() {
    assert_eq!(kinds::name(SyntaxKind::language(9999).unwrap()), None);
    assert_eq!(kinds::name(SyntaxKind::ERROR), Some("ERROR"));
}

fn covers(source: &str) {
    let mut end = 0;
    for token in lex(source, PROFILE) {
        assert_eq!(token.range().start, end);
        assert!(token.range().end > end);
        assert!(source.get(token.range()).is_some());
        assert_eq!(token.word().is_some(), token.kind() == kinds::WORD);
        end = token.range().end;
    }
    assert_eq!(end, source.len());
}

proptest! {
    #[test]
    fn no_text_is_lost(source in any::<String>()) {
        covers(&source);
    }

    #[test]
    fn no_text_is_lost_from_something_like_blitz(
        source in "(Print|End|a|_|1|e|[-.$#%`'@!?;:\"\\\\<>=\r\n\t é(){}])*"
    ) {
        covers(&source);
    }
}

#[test]
fn a_comment_can_end_before_its_line() {
    // No word is looked for after a `;`, even when the comment has ended.
    assert_eq!(
        shown("; note :@Next\r\nNext"),
        [
            "COMMENT ; note ",
            "COLON :",
            "AT @",
            "IDENT Next",
            "NEWLINE \r\n",
            "WORD Next"
        ]
    );
}

#[test]
fn two_at_signs_are_one_symbol() {
    assert_eq!(shown("1,@@"), ["INTEGER 1", "COMMA ,", "CONTINUATION @@"]);
}
