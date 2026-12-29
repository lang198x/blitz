//! What the parser makes of short programs.

use lang198x_blitz::ast::{Expression, SourceFile, Statement, View};
use lang198x_blitz::{Profile, parse};
use lang198x_syntax::DiagnosticKind;
use proptest::prelude::*;

fn found(source: &str) -> (SourceFile, Vec<(DiagnosticKind, String)>) {
    let result = parse(source, Profile::AMIBLITZ_3_15_0).expect("a tree");
    assert_eq!(result.tree().text(), source);
    let problems = result.diagnostics().iter();
    let problems = problems.map(|one| (one.kind(), one.message().to_owned()));
    let file = SourceFile::cast(result.tree().root()).expect("a program");
    (file, problems.collect())
}

/// The statements of a program that is right.
fn statements(source: &str) -> Vec<Statement> {
    let (file, problems) = found(source);
    assert_eq!(problems, [], "{source}");
    file.statements().collect()
}

/// An expression with brackets round every part.
fn grouped(value: &Expression) -> String {
    let show = |value: Option<Expression>| value.map_or("?".to_owned(), |value| grouped(&value));
    match value {
        Expression::Binary(one) => format!(
            "({} {} {})",
            show(one.left()),
            one.operator(),
            show(one.right())
        ),
        Expression::Unary(one) => {
            let operator = one.operator().expect("an operator");
            format!("({} {})", operator.text(), show(one.value()))
        }
        Expression::Paren(one) => show(one.inside()),
        Expression::Cast(one) => {
            let gives = one.type_name().and_then(|name| name.name());
            format!("({} {})", gives.expect("a type"), show(one.value()))
        }
        other => other.syntax().text().to_owned(),
    }
}

fn value(expression: &str) -> String {
    let statements = statements(&format!("x={expression}\n"));
    let [Statement::Assignment(one)] = &statements[..] else {
        panic!("{statements:?}")
    };
    grouped(&one.values().next().expect("a value"))
}

#[test]
fn operators_group_as_in_amiblitz() {
    // The comments give what AmiBlitz 3.15.0 printed.
    for (source, expected) in [
        ("2^3^2", "((2 ^ 3) ^ 2)"),                                   // 64
        ("7*3/2.0", "((7 * 3) / 2.0)"),                               // 10.5
        ("7 MOD 4*2", "((7 MOD 4) * 2)"),                             // 6
        ("2*3&1", "(2 * (3 & 1))"),                                   // 2
        ("1|2+4", "((1 | 2) + 4)"),                                   // 7
        ("2*3 LSL 1", "(2 * (3 LSL 1))"),                             // 12
        ("1<<3+1", "((1 << 3) + 1)"),                                 // 9
        ("-2^2", "((- 2) ^ 2)"),                                      // 4
        ("2--1", "(2 - (- 1))"),                                      // 3
        ("5&NOT 1", "(5 & (NOT 1))"),                                 // 4
        ("5*NOT 1+2", "(5 * (NOT (1 + 2)))"),                         // -20
        ("NOT z AND z", "(NOT (z AND z))"),                           // -1
        ("-NOT 1", "(- (NOT 1))"),                                    // 2
        ("1=1 OR 1=1 AND 0=1", "(((1 = 1) OR (1 = 1)) AND (0 = 1))"), // 0
        ("1^2 BitTst 3", "(1 ^ (2 BitTst 3))"),
        ("a**p", "(a * *p)"),
    ] {
        assert_eq!(value(source), expected, "{source}");
    }
}

#[test]
fn either_bracket_closes_the_other() {
    assert_eq!(value("(1+2}*3"), "((1 + 2) * 3)");
    assert_eq!(value("{1+2)*3"), "((1 + 2) * 3)");
}

#[test]
fn a_comparison_can_have_a_space_inside() {
    assert_eq!(value("a< =5"), "(a <= 5)");
    assert_eq!(value("a= <5"), "(a =< 5)");
    assert_eq!(value("1 < < 3+1"), "((1 << 3) + 1)");
}

#[test]
fn values_have_views() {
    for (source, kind) in [
        ("$2A", "Literal"),
        ("1 000", "Literal"),
        ("\"a\"", "Literal"),
        ("@\"ILBM\"", "Literal"),
        ("#width", "Constant"),
        ("#@next", "Constant"),
        ("a'b.w", "Variable"),
        ("a(1,2)", "ArrayItem"),
        ("list()", "ArrayItem"),
        ("ship\\shots[2]\\x", "Field"),
        ("\\\\x", "Field"),
        ("Abs(-5)", "Function"),
        ("Peek.w(ad)", "Function"),
        ("Peek$(ad)", "Function"),
        ("Used BitMap", "Function"),
        ("Pi", "Function"),
        ("area{w,h}", "Call"),
        ("area{}", "Call"),
        ("SizeOf.ship\\x", "SizeOf"),
        ("SizeOf ship", "SizeOf"),
        ("&a(1,2)", "AddressOf"),
        ("?here", "LabelAddress"),
        ("(.w)-5", "Cast"),
    ] {
        let before = "#width=1\n#next=2\nDim a(9,9),list(9)\nNEWTYPE .ship\nx.w\nshots.ship[3]\nEnd NEWTYPE\nDEFTYPE .ship ship\nFunction area{@w,@h}\nEnd Function\nhere:\n";
        let is_text = matches!(source, "\"a\"" | "Peek$(ad)");
        let target = if is_text { "x$" } else { "x" };
        let all = statements(&format!("{before}{target}={source}\n"));
        let [.., Statement::Assignment(one)] = &all[..] else {
            panic!("{source}")
        };
        let value = one.values().next().expect("a value");
        assert_eq!(value.syntax().text(), source);
        assert!(
            format!("{value:?}").starts_with(kind),
            "{source}: {value:?}"
        );
    }
}

#[test]
fn an_assignment_has_a_target_and_values() {
    let all = statements(
        "NEWTYPE .t\nx.w\nEnd NEWTYPE\nDEFTYPE .t ship,b\nDim c(3)\nLet a.w=5\n\nship\\x=1,2,3\na+1\nb\\x+1,2\nc(1)/2+5:x.w\n",
    );
    let shown: Vec<_> = all[3..]
        .iter()
        .map(|one| match one {
            Statement::Assignment(one) => {
                let target = one.target().expect("a target");
                let values: Vec<_> = one.values().map(|value| grouped(&value)).collect();
                (target.syntax().text().to_owned(), one.is_short(), values)
            }
            Statement::Declaration(one) => {
                let variable = one.variable().expect("a variable");
                (variable.syntax().text().to_owned(), false, Vec::new())
            }
            other => panic!("{other:?}"),
        })
        .collect();
    let row = |target: &str, short, values: &[&str]| {
        let values = values.iter().map(|&value| value.to_owned()).collect();
        (target.to_owned(), short, values)
    };
    assert_eq!(
        shown,
        [
            row("a.w", false, &["5"]),
            row("ship\\x", false, &["1", "2", "3"]),
            row("a", true, &[]),
            row("b\\x", true, &["2"]),
            row("c(1)", true, &[]),
            row("x.w", false, &[]),
        ]
    );
}

#[test]
fn a_newtype_has_fields() {
    let all = statements(
        "#most=1\nNEWTYPE .ship ; a comment\n  x.w ;:@y ; note\n  *next.ship\n  name$\n  shots.b[#most*2]\nEnd NEWTYPE\n",
    );
    let [_, Statement::NewType(one)] = &all[..] else {
        panic!("{all:?}")
    };
    assert_eq!(
        one.type_name().and_then(|name| name.name()),
        Some("ship".to_owned())
    );
    let fields: Vec<_> = one
        .fields()
        .map(|field| {
            (
                field.name().expect("a name"),
                field.type_name().and_then(|name| name.name()),
                field.count().map(|count| grouped(&count)),
            )
        })
        .collect();
    let row = |name: &str, kind: Option<&str>, count: Option<&str>| {
        (
            name.to_owned(),
            kind.map(str::to_owned),
            count.map(str::to_owned),
        )
    };
    assert_eq!(
        fields,
        [
            row("x", Some("w"), None),
            row("y", None, None),
            row("next", Some("ship"), None),
            row("name$", None, None),
            row("shots", Some("b"), Some("(#most * 2)")),
        ]
    );
}

#[test]
fn declarations_have_views() {
    let all = statements("#n=3\nDEFTYPE .w a,*b\nDim KEEP a.w(3),b(#n,2)\n#6x#=5\n");
    let [
        _,
        Statement::DefType(kind),
        Statement::Dim(dim),
        Statement::ConstantDefinition(constant),
    ] = &all[..]
    else {
        panic!("{all:?}")
    };
    assert_eq!(
        kind.type_name().and_then(|name| name.name()),
        Some("w".to_owned())
    );
    let names: Vec<_> = kind
        .variables()
        .map(|one| (one.name().expect("a name"), one.is_pointer()))
        .collect();
    assert_eq!(names, [("a".to_owned(), false), ("b".to_owned(), true)]);
    let sizes: Vec<_> = dim
        .arrays()
        .map(|one| {
            let name = one.array().and_then(|array| array.name());
            let sizes = one.arguments().expect("sizes").values().count();
            (name.expect("a name"), sizes)
        })
        .collect();
    assert_eq!(sizes, [("a".to_owned(), 1), ("b".to_owned(), 2)]);
    assert_eq!(constant.name(), "6x#");
    assert!(matches!(constant.value(), Some(Expression::Literal(_))));
}

#[test]
fn parts_of_values_have_names() {
    let all = statements(
        "NEWTYPE .t\nx.w\nEnd NEWTYPE\nDEFTYPE .t ship\nFunction area{w,h}\nEnd Function\n#a=1\nUSEPATH ship\nx=Abs(1)\nx=area{1,2}\nx=ship\\x\nx=\\x\nx=#a\nx=b.w\n",
    );
    let values = all.iter().skip(6).map(|one| match one {
        Statement::Assignment(one) => one.values().next().expect("a value"),
        other => panic!("{other:?}"),
    });
    let shown: Vec<_> = values
        .map(|value| match value {
            Expression::Function(one) => {
                let name = one.name().expect("a name").text().to_owned();
                (name, one.arguments().expect("values").values().count())
            }
            Expression::Call(one) => (
                one.name().expect("a name"),
                one.arguments().expect("values").values().count(),
            ),
            Expression::Field(one) => (
                one.name().expect("a name"),
                usize::from(one.owner().is_some()),
            ),
            Expression::Constant(one) => (one.name(), 0),
            Expression::Variable(one) => {
                let kind = one.type_name().and_then(|kind| kind.name());
                (
                    one.name().expect("a name"),
                    kind.map_or(0, |kind| kind.len()),
                )
            }
            other => panic!("{other:?}"),
        })
        .collect();
    let row = |name: &str, number| (name.to_owned(), number);
    assert_eq!(
        shown,
        [
            row("Abs", 1),
            row("area", 2),
            row("x", 1),
            row("x", 0),
            row("a", 0),
            row("b", 1)
        ]
    );
}

#[test]
fn code_after_a_comment_only_counts_in_a_newtype() {
    assert_eq!(statements("a=1 ;:@ rubbish 1 2 (\nb=2\n").len(), 2);
}

#[test]
fn two_at_signs_join_lines() {
    let all = statements("x=1+@@ ignored ) here\n  ; and a comment\n\t2\ny=1\n");
    assert_eq!(all.len(), 2);
}

#[test]
fn what_is_not_read_yet_is_not_called_wrong() {
    for source in [
        "fmove.s fp0,d0",
        "fadd.x fp0,fp1",
        "#a=1\nNEWTYPE .t\nCNIF #a\nx.w\nCEND\nEnd NEWTYPE",
    ] {
        let (_, problems) = found(source);
        assert!(!problems.is_empty(), "{source}");
        let is_unsupported = |(kind, _): &(DiagnosticKind, String)| {
            assert_eq!(*kind, DiagnosticKind::Unsupported, "{source}");
        };
        problems.iter().for_each(is_unsupported);
    }
}

#[test]
fn what_depends_on_something_else_is_unknown() {
    for source in [
        "Wline 1,2",
        "Wline \\x,\\y",
        "Wline #a",
        "x=!most{1}",
        "x=`1",
        "x=area{1,2}",
        "area{1}",
        "INCLUDE \"other\"\nGoto there",
        "!m\nGoto there",
        "NEWTYPE .t\n!items\nEnd NEWTYPE",
    ] {
        let (_, problems) = found(source);
        assert!(!problems.is_empty(), "{source}");
        let kinds: Vec<_> = problems.iter().map(|one| one.0).collect();
        assert_eq!(
            kinds,
            [DiagnosticKind::Unknown].repeat(problems.len()),
            "{source}"
        );
    }
}

#[test]
fn a_problem_does_not_hide_the_next_statement() {
    let (file, problems) = found("x=:y=2 3)\nz=4\n");
    assert_eq!(problems.len(), 2);
    assert_eq!(file.statements().count(), 3);
}

#[test]
fn deep_nesting_is_not_supported() {
    for part in ["(", "-", "NOT ", "a(", "f{"] {
        let (_, problems) = found(&format!("x={}", part.repeat(5000)));
        assert_eq!(problems[0].0, DiagnosticKind::Unsupported, "{part}");
    }
    let long = format!("x=1{}\n", "+1".repeat(5000));
    assert_eq!(statements(&long).len(), 1);
}

#[test]
fn an_else_in_the_wrong_place_does_not_stop_the_parser() {
    for profile in [Profile::AMIBLITZ_3_15_0, Profile::BLITZ_BASIC_2_10] {
        for source in [
            "NEWTYPE .t\nx.w\nElse\nEnd NEWTYPE",
            "NEWTYPE .t\nElse !a\nx.w:Else y",
            "If 1\nElse !a\nEnd If",
            "If 1\nElse b=?$9B01?\nEnd If",
        ] {
            let found = parse(source, profile).expect("a tree");
            assert_eq!(found.tree().text(), source);
        }
    }
}

proptest! {
    #[test]
    fn any_text_has_a_tree(source in any::<String>()) {
        found(&source);
    }

    #[test]
    fn something_like_blitz_has_a_tree(
        source in "(NEWTYPE|End|If|Then|While|Wend|Repeat|Until|For|To|Next|Select|Case|Goto|On|Statement|Function|Return|CNIF|CELSE|CEND|Pop|Dim|List|KEEP|DEFTYPE|Let|NOT|AND|SizeOf|Peek|Pi|Macro|Else|a|b|1|2[.]|\"|@@|[-+*/=<>&|.$#%`'@!?;:,\\\\\r\n é(){}]|\\[|\\]){0,40}"
    ) {
        found(&source);
    }
}
