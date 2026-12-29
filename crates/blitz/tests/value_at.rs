//! Which command and which value a place in the text is in.

use lang198x_blitz::{Profile, ValueAt, ValueType, value_at};
use proptest::prelude::*;

/// The place of the `|`.
fn at(marked: &str, profile: Profile) -> Option<ValueAt> {
    let offset = marked.find('|').expect("a mark");
    value_at(&marked.replacen('|', "", 1), profile, offset)
}

fn check(marked: &str, expected: Option<(&str, usize)>) {
    for profile in [Profile::AMIBLITZ_3_15_0, Profile::BLITZ_BASIC_2_10] {
        let found = at(marked, profile);
        let found = found.map(|found| (found.command().word().name(), found.index()));
        assert_eq!(found, expected, "{marked}");
    }
}

#[test]
fn a_statement_has_values_after_its_name() {
    check("InitBank |", Some(("InitBank", 0)));
    check("InitBank 0,|", Some(("InitBank", 1)));
    check("InitBank 0,1|,2", Some(("InitBank", 1)));
    check("InitBank 0,1,2|", Some(("InitBank", 2)));
    check("Init|Bank 0", None);
    check("InitBank| 0", None);
    check("x=1:|InitBank 0", None);
    check("InitBank 0:|", None);
    check("InitBank 0,1\nx=|2", None);
    check("x=1:InitBank 0,|", Some(("InitBank", 1)));
}

#[test]
fn a_function_has_values_in_its_brackets() {
    check("InitBank 0,Abs(|", Some(("Abs", 0)));
    check("InitBank 0,Abs(1|),2", Some(("Abs", 0)));
    check("InitBank 0,Abs(1)|,2", Some(("InitBank", 1)));
    check("InitBank 0,Abs(1),|2", Some(("InitBank", 2)));
    check("x=Mid$(a$,|", Some(("Mid$", 1)));
    check("x=Mid$(Left$(a$,2),|3)", Some(("Mid$", 1)));
    check("x=Mid$(Left$(a$,|2),3)", Some(("Left$", 1)));
    check("InitBank 0,Peek.w(|1)", Some(("Peek", 0)));
}

#[test]
fn other_brackets_belong_to_the_command_round_them() {
    check("InitBank a(1,|2),3", Some(("InitBank", 0)));
    check("InitBank a(1,2),|3", Some(("InitBank", 1)));
    check("InitBank (1+2),|3", Some(("InitBank", 1)));
    check("InitBank go{1,2},|3", Some(("InitBank", 1)));
    check("x=a(1,|2)", None);
}

#[test]
fn a_statement_can_follow_another() {
    check("If x=1 Then InitBank 0,|", Some(("InitBank", 1)));
    check("If x=1 Then x=2 Else InitBank 0,|", Some(("InitBank", 1)));
    check("If x=1 InitBank 0,|9", Some(("InitBank", 1)));
}

#[test]
fn the_kind_of_an_object_is_not_a_command() {
    check("InitBank Addr Screen(0),|1", Some(("InitBank", 1)));
    check("Use BitMap 0:InitBank 0,|", Some(("InitBank", 1)));
    let found = at("Use BitMap 0,|", Profile::BLITZ_BASIC_2_10);
    assert_eq!(found, None);
}

#[test]
fn a_comment_and_a_string_have_no_commas() {
    check("InitBank 0 ; a,|b", None);
    check("InitBank \"a,b\",|1", Some(("InitBank", 1)));
    check("InitBank x\\InitBank,|1", Some(("InitBank", 1)));
}

#[test]
fn amiblitz_can_join_lines() {
    let found = at("InitBank 0,@@\n  1,|2", Profile::AMIBLITZ_3_15_0).expect("in a command");
    assert_eq!(found.index(), 2);
}

#[test]
fn it_says_what_a_value_must_be() {
    let profile = Profile::AMIBLITZ_3_15_0;
    let found = at("x=1:InitBank 0,|", profile).expect("in a command");
    assert_eq!((found.name(), found.is_statement()), (4..12, true));
    assert_eq!(found.form(), Some(0));
    let value = found.value().expect("a value");
    assert_eq!(value.value_type(), ValueType::Long);

    let found = at("x$=Left$(|", profile).expect("in a function");
    assert!(!found.is_statement());
    let value = found.value().expect("a value");
    assert_eq!(value.value_type(), ValueType::Text);

    let found = at("InitBank 0,1,2,3,4,5,|", profile).expect("in a command");
    assert_eq!((found.form(), found.value()), (None, None));
    assert_eq!(value_at("x", profile, 9), None);
}

proptest! {
    #[test]
    fn any_place_is_safe(
        parts in prop::collection::vec(
            prop_oneof![
                prop::sample::select(vec![
                    "InitBank ", "Peek.w(", "Abs(", "Mid$(", "a(", ")", ",", "Then ", "Else ",
                    "Use ", "Addr ", "BitMap ", "\n", ":", ";", "@@\n", "{", "}", "\"", ".", "\\",
                    " LSL ", "NOT ", "Data.", "Poke$",
                ]).prop_map(str::to_owned),
                "[ -~é]{1,3}",
            ],
            0..30,
        ),
        blitz_2 in any::<bool>(),
    ) {
        let text = parts.concat();
        let profile = if blitz_2 { Profile::BLITZ_BASIC_2_10 } else { Profile::AMIBLITZ_3_15_0 };
        for offset in 0..=text.len() + 1 {
            if let Some(found) = value_at(&text, profile, offset) {
                prop_assert!(found.name().end <= offset);
                prop_assert_eq!(
                    text[found.name()].to_ascii_lowercase(),
                    found.command().word().name().to_ascii_lowercase()
                );
                if let Some(form) = found.form() {
                    prop_assert!(form < found.command().forms().len());
                }
                let _ = found.value();
            }
        }
    }
}
