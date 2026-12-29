//! Arrays and types that a program does not make, or makes too late.

use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind::{self, Invalid, Unknown};

/// What is wrong, with the text at each place.
fn problems(source: &str, profile: Profile) -> Vec<(DiagnosticKind, String, String)> {
    let found = parse(source, profile).expect("a tree");
    let problems = found.diagnostics().iter().map(|one| {
        let range = one.range();
        let text = &source[range.start().get() as usize..range.end().get() as usize];
        (one.kind(), text.to_owned(), one.message().to_owned())
    });
    problems.collect()
}

fn both(source: &str, expected: &[(DiagnosticKind, &str, &str)]) {
    for profile in [Profile::AMIBLITZ_3_15_0, Profile::BLITZ_BASIC_2_10] {
        let found = problems(source, profile);
        let found: Vec<_> = found
            .iter()
            .map(|(kind, text, message)| (*kind, text.as_str(), message.as_str()))
            .collect();
        assert_eq!(found, expected, "{source}");
    }
}

#[test]
fn an_array_is_made_before_its_use() {
    both("Dim a(3)\na(1)=2\nNPrint a(1)\n", &[]);
    let late = "there is no Dim a() before this";
    both(
        "a(1)=2\nNPrint a(1)\nDim a(3)\n",
        &[(Invalid, "a", late), (Invalid, "a", late)],
    );
    // The name has its `$` and its `*`, and its capital letters.
    both("Dim a$(3)\na(1)=2\n", &[(Invalid, "a", late)]);
    both(
        "Dim a(3)\nA(1)=2\n",
        &[(Invalid, "A", "there is no Dim A() before this")],
    );
    both(
        "Dim p.w(3)\n*p(1)=0\n",
        &[(Invalid, "*p", "there is no Dim *p() before this")],
    );
}

#[test]
fn a_mistake_in_a_dim_does_not_hide_its_array() {
    let found = problems("Dim a(3,)\na(1)=2\n", Profile::AMIBLITZ_3_15_0);
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_value_could_be_a_function_that_we_do_not_have() {
    // One report of each name is enough.
    let message = "Frob is not an array or a command that we know";
    both(
        "NPrint Frob(1)\nNPrint Frob(2)\nFrob(3)\n",
        &[(Unknown, "Frob", message)],
    );
    let late = "there is no Dim Frob() before this";
    both("Frob(1)=2\n", &[(Invalid, "Frob", late)]);
    both("NPrint Frob(1)\\x\n", &[(Invalid, "Frob", late)]);
    both("Read Frob(1)\n", &[(Invalid, "Frob", late)]);
}

#[test]
fn a_procedure_names_the_arrays_that_it_shares() {
    both(
        "Dim a(3)\nStatement hi{}\nSHARED a()\na(1)=2\nEnd Statement\na(1)=3\n",
        &[],
    );
    both(
        "Dim a(3)\nStatement hi{}\na(1)=2\nEnd Statement\n",
        &[(Invalid, "a", "this procedure needs SHARED a()")],
    );
    both(
        "Statement hi{}\nDim a(3)\nEnd Statement\na(1)=2\n",
        &[(Invalid, "a", "there is no Dim a() before this")],
    );
    both(
        "Statement hi{}\nSHARED a()\na(1)=2\nEnd Statement\nDim a(3)\n",
        &[(Invalid, "a", "there is no Dim a() before this")],
    );
    // A file that includes this one can have the array.
    both(
        "Statement hi{}\nSHARED a()\nEnd Statement\n",
        &[(Unknown, "a", "there is no Dim a() before this")],
    );
}

#[test]
fn amiblitz_can_share_an_array_with_every_procedure() {
    let source = "Dim a(3)\nSHARED a()\nStatement hi{}\na(1)=2\nEnd Statement\n";
    assert_eq!(problems(source, Profile::AMIBLITZ_3_15_0), []);
}

#[test]
fn a_type_is_made_before_its_use() {
    both("NEWTYPE .t\nx.w\nEnd NEWTYPE\na.t\\x=1\n", &[]);
    both(
        "a.t\\x=1\nNEWTYPE .t\nx.w\nEnd NEWTYPE\n",
        &[(Invalid, "t", "there is no NEWTYPE .t before this")],
    );
    // A resident file can have a type that the program never makes.
    both(
        "a.t\\x=1\nb.t\\x=1\n",
        &[(Unknown, "t", "there is no NEWTYPE .t before this")],
    );
    both(
        "a.W=1\n",
        &[(Unknown, "W", "there is no type .W here, only .w")],
    );
    let double = problems("a.d=1\n", Profile::BLITZ_BASIC_2_10);
    assert_eq!(double.len(), 1);
    assert_eq!(problems("a.d=1\n", Profile::AMIBLITZ_3_15_0), []);
}

#[test]
fn a_type_can_point_to_a_later_one() {
    let later = "NEWTYPE .u\ny.w\nEnd NEWTYPE\n";
    both(
        &format!("NEWTYPE .t\n*x.u\n*y.t\nEnd NEWTYPE\n{later}"),
        &[],
    );
    both(
        &format!("NEWTYPE .t\nx.u\nEnd NEWTYPE\n{later}"),
        &[(Invalid, "u", "there is no NEWTYPE .u before this")],
    );
    both(
        "NEWTYPE .t\n*x.u\nEnd NEWTYPE\n",
        &[(Unknown, "u", "there is no NEWTYPE .u before this")],
    );
}

#[test]
fn a_type_is_made_once() {
    let one = "NEWTYPE .t\nx.w\nEnd NEWTYPE\n";
    let again = (Invalid, "t", "this type is already in use");
    both(&format!("{one}{one}"), &[again]);
    both(
        "NEWTYPE .w\nx.b\nEnd NEWTYPE\n",
        &[(Invalid, "w", "this type is already in use")],
    );
    both(&format!("CNIF 1\n{one}CELSE\n{one}CEND\n"), &[]);
}

#[test]
fn a_part_that_is_left_out_is_not_checked() {
    let message = "there is no Dim a() before this";
    both("CNIF 0\na(1)=2\nCEND\n", &[(Unknown, "a", message)]);
}

#[test]
fn a_path_is_only_text() {
    both("USEPATH a(1)\\x\n", &[]);
}

#[test]
fn a_macro_could_hold_what_is_missing() {
    let found = problems(
        "Macro m\nDim a(3)\nEnd Macro\n!m\na(1)=2\n",
        Profile::AMIBLITZ_3_15_0,
    );
    let found: Vec<_> = found.iter().map(|one| (one.0, one.1.as_str())).collect();
    assert_eq!(found.last(), Some(&(Unknown, "a")));
}
