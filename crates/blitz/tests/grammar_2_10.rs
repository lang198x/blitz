//! What the grammar of Blitz Basic 2.10 does differently from AmiBlitz 3's.
//!
//! `trials-2.10.txt` has the evidence for each rule.

use lang198x_blitz::{Profile, ValueType, parse};
use lang198x_syntax::DiagnosticKind;
use proptest::prelude::*;

const PROFILE: Profile = Profile::BLITZ_BASIC_2_10;

fn problems(source: &str) -> Vec<(DiagnosticKind, String)> {
    let found = parse(source, PROFILE).expect("a tree");
    assert_eq!(found.tree().text(), source);
    let problems = found.diagnostics().iter();
    problems
        .map(|one| (one.kind(), one.message().to_owned()))
        .collect()
}

fn refuses(source: &str, message: &str) {
    let expected = vec![(DiagnosticKind::Invalid, message.to_owned())];
    assert_eq!(problems(source), expected, "{source}");
    let amiblitz = parse(source, Profile::AMIBLITZ_3_15_0).expect("a tree");
    assert!(amiblitz.diagnostics().is_empty(), "{source}");
}

#[test]
fn some_forms_are_only_in_amiblitz() {
    for (source, message) in [
        ("a=(.w)5", "Blitz Basic 2 cannot change the type of a value"),
        ("a=@#b", "Blitz Basic 2 cannot ask for a constant like this"),
        (
            "a=@\"A\"",
            "Blitz Basic 2 cannot turn a string into a number",
        ),
        ("+a=5", "a statement cannot start with + in Blitz Basic 2"),
        (".a?", "a name cannot hold a ? in Blitz Basic 2"),
        ("a=_b", "a value cannot start with _ in Blitz Basic 2"),
        (
            "a=1<<2",
            "an operator or the end of the statement is missing",
        ),
        ("10:", "a label cannot be a number in Blitz Basic 2"),
        ("USEPATH a:\\\\x=5", "Blitz Basic 2 has only one path"),
        (
            "#a=1:Data.w #a",
            "Data cannot use constants in Blitz Basic 2",
        ),
        ("SHARED a", "this can only be in a Statement or a Function"),
    ] {
        refuses(source, message);
    }
}

#[test]
fn a_call_needs_every_value() {
    let needs_more = "this call needs more values";
    refuses("Statement s{a.w,@b.w}\nEnd Statement\ns{1}", needs_more);
    refuses(
        "Statement s{a.w,b.w,c.w,d.w,e.w,f.w,g.w}\nEnd Statement",
        "a procedure cannot take more than 6 values in Blitz Basic 2",
    );
    refuses(
        "Function f{}\nEnd Function\nf{}",
        "Blitz Basic 2 needs a use for the value of a Function",
    );
}

#[test]
fn capital_letters_do_not_matter() {
    let source = "if a=1 then nprint 5\nFOR i=1 to 3\nnext\nrunerrson\n";
    assert_eq!(problems(source), []);
}

#[test]
fn spaces_in_a_number_are_ignored() {
    for source in [
        "a=$ff ff", "a=$ ff", "a=% 101", "a=1 . 5", "a=1. 5", "a=1e 3",
    ] {
        assert_eq!(problems(source), [], "{source}");
    }
}

#[test]
fn text_in_data_goes_on_to_the_next_comma() {
    assert_eq!(problems("Data$ <=,LOAD,x:Else,\"a\":a=1\nData$"), []);
}

#[test]
fn the_rest_of_the_line_after_a_macro_is_ignored() {
    assert_eq!(problems("Macro m\nEnd Macro ( rubbish\na=1"), []);
}

#[test]
fn a_command_without_a_name_is_unknown() {
    let message = "this uses a command from a library that we do not have";
    let unknown = vec![(DiagnosticKind::Unknown, message.to_owned())];
    assert_eq!(problems("If ?$9B01?(1) Then a=1:b=2\n"), unknown);
}

#[test]
fn commands_have_their_values_but_no_help() {
    let bitmap = PROFILE.command("bitmap").expect("a command");
    assert_eq!(bitmap.word().name(), "BitMap");
    assert_eq!(bitmap.help(), "");
    assert!(bitmap.is_object() && bitmap.form(4).is_some());
    let gives = PROFILE.command("Left$").and_then(|command| command.gives());
    assert_eq!(gives, Some(ValueType::Text));
    assert_eq!(PROFILE.commands().count(), 1821);
}

proptest! {
    #[test]
    fn any_text_has_a_tree(source in any::<String>()) {
        problems(&source);
    }

    #[test]
    fn something_like_blitz_has_a_tree(
        source in "(newtype|End|if|Then|Else|Repeat|Until|For|To|Next|On|Goto|Statement|Function|Return|shared|Data|Macro|Dim|List|let|NOT|SizeOf|Peek|a|_b|e|ff|1|2[.]|\"|@@|[-+*/=<>&|.$#%`'@!?;:,\\\\\r\n é(){}]|\\[|\\]){0,40}"
    ) {
        problems(&source);
    }
}
