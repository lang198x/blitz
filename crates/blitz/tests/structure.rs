//! What the parser makes of blocks, labels, procedures, macros and conditional compiling.

use lang198x_blitz::ast::{Expression, SourceFile, Statement, View};
use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind::{self, Invalid, Unknown};

fn found(source: &str) -> (Vec<Statement>, Vec<(DiagnosticKind, String)>) {
    let result = parse(source, Profile::AMIBLITZ_3_15_0).expect("a tree");
    assert_eq!(result.tree().text(), source);
    let problems = result.diagnostics().iter();
    let problems = problems.map(|one| (one.kind(), one.message().to_owned()));
    let file = SourceFile::cast(result.tree().root()).expect("a program");
    (file.statements().collect(), problems.collect())
}

/// The statements of a program that is right.
fn statements(source: &str) -> Vec<Statement> {
    let (all, problems) = found(source);
    assert_eq!(problems, [], "{source}");
    all
}

fn shown(value: Option<Expression>) -> String {
    value.map_or("-".to_owned(), |value| value.syntax().text().to_owned())
}

/// Checks the one problem that a program has.
fn check(source: &str, kind: DiagnosticKind, message: &str) {
    assert_eq!(found(source).1, [(kind, message.to_owned())], "{source}");
}

#[test]
fn each_unpaired_block_is_reported() {
    for (source, message) in [
        ("If 1\na=1\n", "End If is missing"),
        ("While 1\na=1\n", "Wend is missing"),
        ("Repeat\n", "Until is missing"),
        ("For i=1 To 2\n", "Next is missing"),
        ("Select 1\n", "End Select is missing"),
        ("SetInt 5\n", "End SetInt is missing"),
        ("Statement a{}\n", "End Statement is missing"),
        ("Function a{}\n", "End Function is missing"),
        ("CNIF 1\n", "CEND is missing"),
        ("End If\n", "there is no If for this"),
        ("EndIf\n", "there is no If for this"),
        ("Else\n", "there is no If for this Else"),
        ("Wend\n", "there is no While for this"),
        ("End While\n", "there is no While for this"),
        ("Until 1\n", "there is no Repeat for this"),
        ("Forever\n", "there is no Repeat for this"),
        ("Next\n", "there is no For for this"),
        ("Pop For\n", "there is no For for this"),
        ("Case 1\n", "there is no Select for this"),
        ("Default\n", "there is no Select for this"),
        ("End Select\n", "there is no Select for this"),
        ("End SetInt\n", "there is no SetInt for this"),
        ("End SetErr\n", "there is no SetErr for this"),
        (
            "End Statement\n",
            "there is no Statement or Function for this",
        ),
        ("CEND\n", "there is no CNIF for this"),
        ("SetErr\nSetErr\n", "a SetErr is still open here"),
        ("AsmExit\n", "this can only be in a Statement or a Function"),
    ] {
        check(source, Invalid, message);
    }
}

#[test]
fn if_and_while_cannot_overlap() {
    let (_, problems) = found("If 1\nWhile 1\nEnd If\nWend\n");
    assert!(problems.contains(&(Invalid, "a While is still open here".to_owned())));
    let (_, problems) = found("While 1\nIf 1\nWend\nEnd If\n");
    assert!(problems.contains(&(Invalid, "an If is still open here".to_owned())));
    let message = "a While is still open, and it cannot have an Else";
    check("While 1\nElse\nWend\n", Invalid, message);
}

#[test]
fn other_blocks_can_overlap() {
    statements("If 1\nRepeat\nEnd If\nUntil 1\n");
    statements("Repeat\nFor i=1 To 2\nUntil 1\nNext\n");
    statements("Statement a{}\nRepeat\nEnd Statement\nUntil 1\n");
}

#[test]
fn a_block_can_last_for_one_line() {
    statements("If a=1 b=2\n");
    statements("If a=1 Then b=2 Else b=3\n");
    statements("While a<3 Then a+1\n");
    check(
        "If 1 Then b=2\nEnd If\n",
        Invalid,
        "there is no If for this",
    );
    check(
        "While 1 Then\nWend\n",
        Invalid,
        "there is no While for this",
    );
}

#[test]
fn next_must_name_the_loop_that_is_open() {
    statements("For i=1 To 2:For j=1 To 2\nNext j,i\n");
    let source = "For i=1 To 2\nFor j=1 To 2\nNext i\nNext\nNext\n";
    check(source, Invalid, "the For that is open here uses j");
    let source = "For i=1 To 2\nFor i=1 To 2\nNext\nNext\n";
    check(source, Invalid, "a For with this variable is still open");
}

#[test]
fn labels_must_be_there_once() {
    statements("Goto b\n.b\nc:\n1:\nOn a Gosub b,c\nRestore c\nx=?c\n");
    check("Goto b\n", Invalid, "there is no label b");
    check("a:\na:\n", Invalid, "this label is already in use");
    statements("a:\n'x\nb:\n'x\n");
    check("a:\n'x\n'x\n", Invalid, "this label is already in use");
    check(
        "'x\n",
        Invalid,
        "a local label needs a full label before it",
    );
    let message = "only assembly can go to a local label";
    check("a:\nGoto 'x\n'x\n", Invalid, message);
}

#[test]
fn a_procedure_comes_before_its_calls() {
    let body = "Function.w half{a.w,@b.w}\nFunction Return a\nEnd Function\n";
    statements(&format!("{body}x=half{{1}}\nx=half{{1,2}}\n"));
    let after = |call: &str| format!("{body}{call}\n");
    check(&after("x=half{}"), Invalid, "this call needs more values");
    check(
        &after("x=half{1,2,3}"),
        Invalid,
        "this call has too many values",
    );
    check(&after("x=half{\"a\"}"), Invalid, "a number is needed here");
    check(&after("x$=half{1}"), Invalid, "a string is needed here");
    let early = format!("x=half{{1}}\n{body}");
    check(&early, Invalid, "half must come before its first use");
    let message = "a Statement does not give a value";
    check("Statement a{}\nEnd Statement\nx=a{}\n", Invalid, message);
    let source = "Statement a{}\nFunction Return 1\nEnd Statement\n";
    check(source, Invalid, message);
    let source = "Function a{}\nStatement Return\nEnd Function\n";
    check(source, Invalid, "a Function needs Function Return");
}

#[test]
fn a_name_can_have_a_question_mark() {
    let all = statements("Statement done?{}\nEnd Statement\ndone?{}\nready?\n");
    let [
        Statement::Procedure(one),
        _,
        Statement::Call(call),
        Statement::Label(label),
    ] = &all[..]
    else {
        panic!("{all:?}")
    };
    assert_eq!(one.name().as_deref(), Some("done?"));
    assert_eq!(call.name().as_deref(), Some("done?"));
    assert_eq!(label.name().as_deref(), Some("ready?"));
}

#[test]
fn a_macro_could_hold_the_other_half_of_a_block() {
    let message = "End If is missing";
    let (_, problems) = found("If 1\n!close\n");
    assert!(problems.contains(&(Unknown, message.to_owned())));
}

#[test]
fn only_one_part_of_a_choice_is_compiled() {
    // Each part starts the block, and one end closes it.
    statements("#a=1\nCNIF #a\nIf 1\nCELSE\nIf 2\nCEND\nEnd If\n");
    statements("#a=1\nCNIF #a\nx:\nCELSE\nx:\nCEND\n");
    let twice = "#a=1\nCNIF #a\nStatement s{}\nEnd Statement\nCELSE\n\
                 Statement s{b}\nEnd Statement\nCEND\ns{1}\n";
    statements(twice);
    // Only one part starts the block, so nobody can say whether it is open.
    let source = "#a=1\nCNIF #a\nIf 1\nCEND\n";
    check(source, Unknown, "End If is missing");
}

#[test]
fn macros_stay_as_words() {
    let all = statements("Macro m\n1,2)\nMacro n\nEnd Macro\nEnd Macro\na=1\n");
    let [Statement::MacroDefinition(one), Statement::Assignment(_)] = &all[..] else {
        panic!("{all:?}")
    };
    assert_eq!(one.name().as_deref(), Some("m"));
    check("Macro m\n1,2)", Invalid, "End Macro is missing");
    let source = "Macro m\nEnd Macro\nMacro m\nEnd Macro\n";
    check(source, Invalid, "this macro is already in use");
}

#[test]
fn block_statements_have_views() {
    let all = statements(
        "#e=1\nIf a=1\nEnd If\nWhile b\nWend\nRepeat\nUntil c\nSelect d\nCase 5\nEnd Select\n\
         CNIF #e\nCEND\n",
    );
    let values = all.iter().filter_map(|one| match one {
        Statement::If(one) => Some(shown(one.condition())),
        Statement::While(one) => Some(shown(one.condition())),
        Statement::Until(one) => Some(shown(one.condition())),
        Statement::Select(one) => Some(shown(one.value())),
        Statement::Case(one) => Some(shown(one.value())),
        Statement::ConditionalIf(one) => Some(shown(one.condition())),
        _ => None,
    });
    assert_eq!(
        values.collect::<Vec<_>>(),
        ["a=1", "b", "c", "d", "5", "#e"]
    );
}

#[test]
fn loops_have_views() {
    let all = statements("For i.w=1 To 9 Step 2\nNext i\nFor j=1 To 2\nNext\n");
    let [
        Statement::For(one),
        Statement::Next(next),
        Statement::For(two),
        Statement::Next(bare),
    ] = &all[..]
    else {
        panic!("{all:?}")
    };
    let parts = [one.variable(), one.from(), one.to(), one.step()].map(shown);
    assert_eq!(parts, ["i.w", "1", "9", "2"]);
    assert_eq!(shown(two.step()), "-");
    let all = statements("For 1 To 3\nFor 1 To 2\nNext\nNext\n");
    let [Statement::For(plain), ..] = &all[..] else {
        panic!("{all:?}")
    };
    let parts = [plain.variable(), plain.from(), plain.to(), plain.step()].map(shown);
    assert_eq!(parts, ["-", "1", "3", "-"]);
    assert_eq!(shown(next.variables().next()), "i");
    assert_eq!(bare.variables().count(), 0);
}

#[test]
fn labels_and_jumps_have_views() {
    let all = statements("a:\n'b\n12:\nGoto a\nGosub 12\nOn x Goto a,12\nRestore a\nRestore\n");
    let mut lines = Vec::new();
    for one in &all {
        lines.push(match one {
            Statement::Label(one) => format!("{:?} {}", one.name(), one.is_local()),
            Statement::Jump(one) => {
                let label = one.label().and_then(|label| label.name());
                format!("{label:?} {}", one.is_gosub())
            }
            Statement::On(one) => {
                let labels: Vec<_> = one.labels().filter_map(|label| label.name()).collect();
                format!("{} {labels:?}", shown(one.value()))
            }
            Statement::Restore(one) => format!("{:?}", one.label().and_then(|label| label.name())),
            other => panic!("{other:?}"),
        });
    }
    let expected = [
        "Some(\"a\") false",
        "Some(\"b\") true",
        "Some(\"12\") false",
        "Some(\"a\") false",
        "Some(\"12\") true",
        "x [\"a\", \"12\"]",
        "Some(\"a\")",
        "None",
    ];
    assert_eq!(lines, expected);
}

#[test]
fn procedures_have_views() {
    let all = statements(
        "Function.l FAST area{w.w,h.w}\nFunction Return w*h\nEnd Function\n\
         Statement hi{}\nStatement Return\nEnd Statement\n",
    );
    let [
        Statement::Procedure(area),
        Statement::ProcedureReturn(value),
        _,
        Statement::Procedure(hi),
        Statement::ProcedureReturn(none),
        _,
    ] = &all[..]
    else {
        panic!("{all:?}")
    };
    assert_eq!(area.name().as_deref(), Some("area"));
    assert!(area.is_function() && !hi.is_function());
    let gives = area.type_name().and_then(|name| name.name());
    assert_eq!(gives.as_deref(), Some("l"));
    let names: Vec<_> = area.parameters().filter_map(|one| one.name()).collect();
    assert_eq!(names, ["w", "h"]);
    assert_eq!(hi.parameters().count(), 0);
    assert_eq!(shown(value.value()), "w*h");
    assert_eq!(shown(none.value()), "-");
}

#[test]
fn includes_have_a_path() {
    let all = statements("INCLUDE \"a.bb2\"\nINCDIR\nIncBin b.dat\n");
    let paths = all.iter().map(|one| match one {
        Statement::Include(one) => one.path(),
        other => panic!("{other:?}"),
    });
    assert_eq!(
        paths.collect::<Vec<_>>(),
        [Some("a.bb2".to_owned()), None, None]
    );
}
