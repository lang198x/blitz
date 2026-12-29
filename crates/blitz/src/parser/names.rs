//! Finding the labels and the procedures that a program names.

use std::{collections::HashMap, ops::Range};

use lang198x_syntax::DiagnosticKind;

use super::{Parser, Skip, Type};
use crate::{Token, kinds};

/// The labels and the procedures of a program.
#[derive(Debug, Default)]
pub(super) struct Names {
    /// Whether the program uses a macro, which could hold anything.
    pub(super) has_macros: bool,
    /// Whether another file is included.
    has_files: bool,
    /// Each label, with whether a `CNIF` could leave it out.
    labels: HashMap<Label, bool>,
    jumps: Vec<Jump>,
    /// The last label that was not a local one.
    last: Option<String>,
    procedures: HashMap<String, Signature>,
    /// Each call of a procedure that had not come yet.
    early_calls: Vec<(String, Range<usize>)>,
    /// Each macro, with whether a `CNIF` could leave it out.
    macros: HashMap<String, bool>,
}

/// A label's name. A local label also has the label that it belongs to.
type Label = (Option<String>, String);

#[derive(Debug)]
struct Jump {
    label: Label,
    at: Range<usize>,
}

/// What a procedure takes and gives.
#[derive(Debug, Clone)]
pub(super) struct Signature {
    pub(super) takes: Vec<Type>,
    /// How many of them a call must have.
    pub(super) needed: usize,
    /// Whether it is a `Function`. A `Statement` has no value.
    pub(super) has_value: bool,
    pub(super) gives: Type,
    /// Whether a `CNIF` could leave it out, so that another can have its name.
    pub(super) optional: bool,
}

impl Names {
    pub(super) fn new(tokens: &[Token]) -> Self {
        let has = |word: &str| {
            let mut words = tokens.iter().filter_map(Token::word);
            words.any(|one| one.name() == word)
        };
        Self {
            has_macros: tokens.iter().any(|token| token.kind() == kinds::BANG),
            has_files: has("INCLUDE") || has("XINCLUDE"),
            ..Self::default()
        }
    }

    /// What is said of a name that the program does not have. A macro or another file
    /// could have it.
    pub(super) const fn missing(&self) -> DiagnosticKind {
        if self.has_macros || self.has_files {
            DiagnosticKind::Unknown
        } else {
            DiagnosticKind::Invalid
        }
    }
}

impl Parser<'_> {
    /// Notes a label. `is_local` is for one with an apostrophe.
    pub(super) fn define_label(&mut self, name: &str, is_local: bool, at: &Range<usize>) {
        let owner = if is_local {
            if self.names.last.is_none() {
                let kind = self.names.missing();
                return self.report(kind, at, "a local label needs a full label before it");
            }
            self.names.last.clone()
        } else {
            self.names.last = Some(name.to_owned());
            None
        };
        // Only one part of a `CNIF` is compiled, so both can have the label.
        let optional = self.in_a_choice();
        let before = self.names.labels.insert((owner, name.to_owned()), optional);
        if before.is_some_and(|before| !before && !optional) {
            self.invalid(at, "this label is already in use");
        }
    }

    /// Notes a use of a label, which can come later.
    pub(super) fn use_label(&mut self, name: &str, at: Range<usize>) {
        self.names.jumps.push(Jump {
            label: (None, name.to_owned()),
            at,
        });
    }

    /// Reports the labels and the procedures that the program uses but does not have.
    ///
    /// AmiBlitz 3 also refuses a jump into or out of a procedure, unless its option for
    /// the new syntax is on. The program does not say, so that is not checked.
    pub(super) fn end_names(&mut self) {
        let missing = self.names.missing();
        for jump in std::mem::take(&mut self.names.jumps) {
            if !self.names.labels.contains_key(&jump.label) {
                let message = format!("there is no label {}", jump.label.1);
                self.report(missing, &jump.at, message);
            }
        }
        for (name, at) in std::mem::take(&mut self.names.early_calls) {
            let found = self.names.procedures.get(&name);
            if found.is_some_and(|found| !found.optional) {
                self.report(
                    missing,
                    &at,
                    format!("{name} must come before its first use"),
                );
            } else {
                // A file that includes this one can have it.
                let message = format!("there is no Statement or Function {name} before this");
                self.report(DiagnosticKind::Unknown, &at, message);
            }
        }
    }

    pub(super) fn define_procedure(&mut self, name: &str, found: Signature, at: &Range<usize>) {
        let optional = found.optional;
        let before = self.names.procedures.insert(name.to_owned(), found);
        if before.is_some_and(|before| !before.optional && !optional) {
            self.invalid(at, "this Statement or Function is already in use");
        }
    }

    /// Reads a call of the program's own procedure, such as `area{w,h}`, and says what it
    /// gives.
    ///
    /// `needs_value` is for a call in an expression.
    pub(super) fn call(&mut self, needs_value: bool) -> Result<Type, Skip> {
        self.node(kinds::CALL, |parser| {
            let ((), at) = parser
                .measured(|parser| parser.plain_name("the name of the procedure is missing"))?;
            let mut given = Vec::new();
            parser.node(kinds::ARGUMENTS, |parser| {
                parser.bump();
                if parser.eat(kinds::R_BRACE) {
                    return Ok(());
                }
                loop {
                    given.push(parser.measured(Self::expression)?);
                    if !parser.eat(kinds::COMMA) {
                        let message = "a comma or the closing bracket is missing";
                        return parser.expect(kinds::R_BRACE, message);
                    }
                }
            })?;
            let name = &parser.text[at.clone()];
            let found = parser.names.procedures.get(name);
            let has_value = found
                .filter(|found| !found.optional)
                .map(|found| found.has_value);
            if needs_value && has_value == Some(false) {
                parser.invalid(&at, "a Statement does not give a value");
            }
            if parser.is_blitz_basic_2() && !needs_value && has_value == Some(true) {
                parser.invalid(&at, "Blitz Basic 2 needs a use for the value of a Function");
            }
            Ok(parser.check_call(name, &given, &at))
        })
    }

    /// Checks a call against the procedure, which must come before it. Says what the
    /// call gives.
    fn check_call(
        &mut self,
        name: &str,
        given: &[(Type, Range<usize>)],
        at: &Range<usize>,
    ) -> Type {
        let Some(found) = self.names.procedures.get(name).cloned() else {
            let call = (name.to_owned(), at.clone());
            self.names.early_calls.push(call);
            return Type::Unknown;
        };
        if found.optional {
            // Another part of the `CNIF` could have one that takes other values.
            return Type::Unknown;
        }
        if given.len() < found.needed {
            self.invalid(at, "this call needs more values");
        }
        if given.len() > found.takes.len() {
            self.invalid(at, "this call has too many values");
        }
        for ((given, at), takes) in given.iter().zip(&found.takes) {
            self.check_assigned(*takes, *given, at);
        }
        found.gives
    }

    pub(super) fn define_macro(&mut self, name: &str, at: &Range<usize>) {
        let optional = self.in_a_choice();
        let before = self.names.macros.insert(name.to_owned(), optional);
        if before.is_some_and(|before| !before && !optional) {
            self.invalid(at, "this macro is already in use");
        }
    }
}
