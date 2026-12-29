//! Types, sizes and items that do not fit what a name is.

use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind::{self, Invalid, Unknown};

const T: &str = "NEWTYPE .t\nx.w\ny.w[3]\n*n.t\nz$\nEnd NEWTYPE\n";

/// Checks what both versions of Blitz are told, with the text at each place.
fn both(source: &str, expected: &[(DiagnosticKind, &str, &str)]) {
    for profile in [Profile::AMIBLITZ_3_15_0, Profile::BLITZ_BASIC_2_10] {
        let found = parse(source, profile).expect("a tree");
        assert_eq!(found.tree().text(), source);
        let problems = found.diagnostics().iter().map(|one| {
            let range = one.range();
            let text = &source[range.start().get() as usize..range.end().get() as usize];
            (one.kind(), text, one.message())
        });
        assert_eq!(problems.collect::<Vec<_>>(), expected, "{source}");
    }
}

/// The same, after a `NEWTYPE` with the items `x`, `y`, `n` and `z`.
fn with_a_type(source: &str, expected: &[(DiagnosticKind, &str, &str)]) {
    both(&format!("{T}{source}"), expected);
}

#[test]
fn the_first_use_fixes_the_type() {
    both("a.w=1\na=2\nNPrint a.w\n", &[]);
    let message = "a has the type .w, and not .l";
    both("a.w=1\na.l=2\n", &[(Invalid, "a.l", message)]);
    both("a.w=1\nNPrint &a.l\n", &[(Invalid, "a.l", message)]);
    both("DEFTYPE .w a\na.l=2\n", &[(Invalid, "a.l", message)]);
    // The second one does nothing.
    both("DEFTYPE .w a\nDEFTYPE .l a\na.w=2\n", &[]);
    // `a`, `A`, `*a` and `a$` are four names.
    both("a.w=1\nA.l=2\n*a.b=0\na$=\"x\"\na.w=1\n", &[]);
}

#[test]
fn a_type_that_is_not_given_is_not_certain() {
    let message = "a is used without a type before this, so it could not be .w";
    both("a=1\na.w=2\na.w=3\n", &[(Unknown, "a.w", message)]);
    both("DEFTYPE .w\na=1\na.w=2\n", &[]);
    both("CNIF 1\nDEFTYPE .w\nCEND\na=1\na.w=2\n", &[]);
    let message = "nothing before this gives a type that has items";
    with_a_type("a\\x=1\na\\x=2\n", &[(Unknown, "x", message)]);
}

#[test]
fn a_procedure_has_its_own_names() {
    both("a.w=1\nStatement hi{}\na.l=2\nEnd Statement\na=3\n", &[]);
    both("Statement hi{a.w}\na=2\nEnd Statement\na.l=3\n", &[]);
    let message = "a has the type .w, and not .l";
    both(
        "a.w=1\nStatement hi{}\nSHARED a\na.l=2\nEnd Statement\n",
        &[(Invalid, "a.l", message)],
    );
    both(
        "Statement hi{a.w,a.l}\nEnd Statement\n",
        &[(Invalid, "a.l", message)],
    );
}

#[test]
fn a_part_that_is_left_out_is_not_certain() {
    both("CNIF 1\na.w=1\nCELSE\na.l=1\nCEND\nNPrint a\n", &[]);
    both("CNIF 0\na.w=1\nCEND\na.l=2\n", &[]);
    let message = "a has the type .w, and not .l";
    both("a.w=1\nCNIF 0\na.l=2\nCEND\n", &[(Unknown, "a.l", message)]);
    both("CNIF 0\nDim a(3)\nCELSE\nDim a(3,3)\nCEND\na(1,1)=2\n", &[]);
}

#[test]
fn an_array_keeps_its_number_of_sizes() {
    both("Dim a(3)\nDim a(5)\na(5)=2\n", &[]);
    let message = "this array has 1 size, and not 2";
    both("Dim a(3)\na(1,2)=1\n", &[(Invalid, "a", message)]);
    both("Dim a(3)\nDim a(3,3)\n", &[(Invalid, "a", message)]);
    let message = "this array has 2 sizes, and not 1";
    both("Dim a(3,3)\nNPrint a(1)\n", &[(Invalid, "a", message)]);
    both(
        "Dim a(3,3)\nStatement hi{}\nSHARED a()\na(1)=2\nEnd Statement\n",
        &[(Invalid, "a", message)],
    );
}

#[test]
fn only_a_list_can_have_empty_brackets() {
    both("Dim List a(3)\na()=2\n", &[]);
    both("Dim a(3,3)\nSort a()\n", &[]);
    let message = "this array is not a list, so it needs a place";
    both("Dim a(3)\na()=1\n", &[(Invalid, "a", message)]);
    with_a_type("Dim a.t(3)\na()\\x=2\n", &[(Invalid, "a", message)]);
    both(
        "Dim List a(3,3)\n",
        &[(Invalid, "a", "a list has one size")],
    );
}

#[test]
fn an_array_has_a_type() {
    both("Dim a.w(3)\na(1)=2\na.w(1)=2\n", &[]);
    let message = "a() has the type .w, and not .l";
    both("Dim a.w(3)\na.l(1)=2\n", &[(Invalid, "a.l", message)]);
    // A new `Dim` can change it, but then neither type works everywhere.
    both("Dim a.w(3)\nDim a.l(3)\na.l(1)=2\n", &[]);
}

#[test]
fn an_item_is_in_its_type() {
    with_a_type("a.t\\x=1\na\\y[1]=2\na\\z=\"p\"\n", &[]);
    with_a_type("a.t\\n=0\na\\n\\n\\x=2\n", &[]);
    let message = "the type .t has no item q";
    with_a_type("a.t\\q=1\n", &[(Invalid, "q", message)]);
    with_a_type("*p.t=0\nNPrint *p\\n\\q\n", &[(Invalid, "q", message)]);
    with_a_type("Dim a.t(3)\na(1)\\q=1\n", &[(Invalid, "q", message)]);
    with_a_type("NPrint SizeOf.t\\q\n", &[(Invalid, "q", message)]);
    let message = "the type .w has no items";
    with_a_type("a.t\\x\\q=1\n", &[(Invalid, "q", message)]);
    with_a_type("a.w=1\na\\x=1\n", &[(Invalid, "x", message)]);
    let message = "x is one item, so it cannot have a place in [ ]";
    with_a_type("a.t\\x[1]=1\n", &[(Invalid, "x", message)]);
}

#[test]
fn a_type_that_is_not_all_known_has_any_item() {
    both(
        "CNIF 1\nNEWTYPE .t\nx.w\nEnd NEWTYPE\nCEND\na.t\\q=1\n",
        &[],
    );
    let source = "NEWTYPE .t\nx.w\n!more\nEnd NEWTYPE\na.t\\q=1\n";
    let found = parse(source, Profile::AMIBLITZ_3_15_0).expect("a tree");
    let is_unknown = |one: &lang198x_syntax::Diagnostic| one.kind() == Unknown;
    assert!(found.diagnostics().iter().all(is_unknown));
}

#[test]
fn a_type_has_each_item_once() {
    let message = "this type has an item with this name already";
    both(
        "NEWTYPE .t\nx.w\n*x.l\nEnd NEWTYPE\n",
        &[(Invalid, "*x.l", message)],
    );
}

#[test]
fn a_path_is_only_text() {
    with_a_type("a.t\\x=1\nUSEPATH a\\q\n", &[]);
}

#[test]
fn a_statement_that_is_not_read_can_give_a_type() {
    for name in ["a", "*a"] {
        let source = format!("{T}PutReg d0,{name}.t\nNPrint {name}\\x\n");
        let found = parse(&source, Profile::BLITZ_BASIC_2_10).expect("a tree");
        let kinds: Vec<_> = found.diagnostics().iter().map(|one| one.kind()).collect();
        assert_eq!(kinds, [DiagnosticKind::Unsupported], "{source}");
    }
}
