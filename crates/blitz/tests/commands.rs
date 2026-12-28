//! What is known of each command, and how commands become a tree.

use lang198x_blitz::ast::{SourceFile, Statement, View};
use lang198x_blitz::{Command, Profile, ValueType, parse};

const PROFILE: Profile = Profile::AMIBLITZ_3_15_0;

fn command(name: &str) -> Command {
    PROFILE.command(name).expect("a command")
}

fn first(source: &str) -> lang198x_blitz::ast::Command {
    let found = parse(source, PROFILE).expect("a tree");
    let file = SourceFile::cast(found.tree().root()).expect("a program");
    match file.statements().next() {
        Some(Statement::Command(command)) => command,
        other => panic!("{other:?}"),
    }
}

fn problem(source: &str) -> String {
    let found = parse(source, PROFILE).expect("a tree");
    assert_eq!(found.tree().text(), source);
    let [one] = found.diagnostics() else {
        panic!("{source}: {:?}", found.diagnostics())
    };
    one.message().to_owned()
}

#[test]
fn a_command_has_its_values_and_its_help() {
    let bank = command("InitBank");
    assert!(bank.is_statement() && !bank.is_function() && bank.gives().is_none());
    assert_eq!(bank.word().library(), command("Bank").word().library());
    assert!(bank.help().starts_with("bank#,size,memtype"));
    let [form] = bank.forms() else { panic!() };
    let types: Vec<_> = form.values().iter().map(|one| one.value_type()).collect();
    assert_eq!(types, [ValueType::Word, ValueType::Long, ValueType::Long]);
    assert!(form.accepts(3) && !form.accepts(2) && !form.accepts(4));
    assert!(form.repeats().is_none() && form.value(3, 3).is_none());
}

#[test]
fn what_a_function_gives() {
    for (name, gives) in [
        ("Mid$", ValueType::Text),
        ("Bank", ValueType::Long),
        ("Peek", ValueType::Chosen),
        ("FindTask_", ValueType::Long),
        ("Edit", ValueType::Float),
    ] {
        assert_eq!(command(name).gives(), Some(gives), "{name}");
    }
    assert!(command("Peek").takes_a_type() && !command("Bank").takes_a_type());
    assert!(command("FindTask_").is_system_call());
    assert!(command("Bank").is_object() && !command("NPrint").is_object());
    assert!(command("Read").forms().is_empty() && !command("Read").is_statement());
    for name in ["MOVE", "fmove", "nprint"] {
        assert!(PROFILE.command(name).is_none(), "{name}");
    }
}

#[test]
fn values_can_repeat_in_the_middle_or_at_the_end() {
    let [print] = command("NPrint").forms() else {
        panic!()
    };
    assert!(!print.accepts(0) && print.accepts(1) && print.accepts(9));
    assert_eq!(
        print.value(8, 9).map(|one| one.value_type()),
        Some(ValueType::Any)
    );

    // Its name and flags come first, and then pairs.
    let tags = command("GTSetAttrs").form(6).expect("a form");
    assert_eq!(tags.repeats(), Some(2..4));
    assert!(tags.accepts(4) && !tags.accepts(5));
    assert_eq!(tags.value(4, 6), tags.value(2, 4));
    assert_eq!(tags.value(5, 6), tags.value(3, 4));
}

#[test]
fn every_command_can_be_used() {
    let mut count = 0;
    for command in PROFILE.commands() {
        count += 1;
        for form in command.forms() {
            let least = form.values().len();
            assert!(form.accepts(least), "{}", command.word().name());
            assert!((0..least).all(|place| form.value(place, least).is_some()));
            let found = command.form(least).expect("a form");
            assert!(found.accepts(least));
        }
    }
    assert!(count > 4000, "only {count}");
}

#[test]
fn commands_in_a_tree() {
    let print = first("NPrint a,\"b\",Abs(-1)\n");
    assert_eq!(print.name().expect("a name").text(), "NPrint");
    let values: Vec<_> = print
        .values()
        .map(|one| one.syntax().text().to_string())
        .collect();
    assert_eq!(values, ["a", "\"b\"", "Abs(-1)"]);
    assert!(print.object().is_none() && print.type_name().is_none());

    assert!(first("Poke.w a,1\n").type_name().is_some());
    assert!(first("Data$ \"a\"\n").type_name().is_some());
    let free = first("Free BitMap 2\n");
    assert_eq!(free.object().expect("an object").text(), "BitMap");
    assert_eq!(free.values().count(), 1);
}

#[test]
fn problems_say_what_is_wrong() {
    for (source, message) in [
        ("InitBank 0,1", "this command does not take 2 values"),
        ("BitMap 1", "this command does not take 1 value"),
        ("InitBank", "this command needs values"),
        ("NPrint Bank", "this function needs its values in brackets"),
        ("Format 5", "a string is needed here"),
        ("NPrint Cls", "this does not give a value"),
        ("Bank 0", "this gives a value, so it cannot be a statement"),
        (
            "Dim a(1):Sort a",
            "an array with empty brackets is needed here",
        ),
        ("Fields 0,a$,5", "a variable is needed here"),
        ("NPrint.w 5", "this command does not take a type"),
        ("Data (1)", "Data takes only numbers, constants and strings"),
        ("Free 5", "the name of a kind of object is missing"),
        ("NPrint Addr Bank", "( is missing"),
        ("MaxLen a$", "= is missing"),
        ("Free Foo 1", "Foo is not a kind of object that we know"),
    ] {
        assert_eq!(problem(source), message, "{source}");
    }
}
