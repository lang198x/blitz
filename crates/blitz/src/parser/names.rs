//! Finding the labels and the procedures that a program names.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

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
    /// Each label, with where it is.
    labels: HashMap<Label, Place>,
    jumps: Vec<Jump>,
    /// The constants that have been made so far.
    constants: HashSet<String>,
    /// Each constant that had not been made yet when the program used it.
    early_constants: Vec<EarlyConstant>,
    /// The last label that was not a local one.
    last: Option<String>,
    /// How many procedures have started.
    pub(super) started: usize,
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
    /// Whether it is in assembly, where a constant can have the name instead.
    in_assembly: bool,
    place: Place,
}

/// Where a label or a use of it is.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// Whether a `CNIF` could leave it out.
    is_optional: bool,
    /// Which `Statement` or `Function` it is in, counted from 1, or 0 for the main program.
    procedure: usize,
}

/// A use of a constant that was not made before it.
#[derive(Debug)]
struct EarlyConstant {
    name: String,
    at: Range<usize>,
    /// Whether it can be made later. The assembler works its values out at the end.
    can_be_later: bool,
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
            // AmiBlitz 3 makes this one itself.
            constants: HashSet::from(["__autoconstantnum".to_owned()]),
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
        let place = self.place();
        let before = self.names.labels.insert((owner, name.to_owned()), place);
        if before.is_some_and(|before| !before.is_optional && !place.is_optional) {
            self.invalid(at, "this label is already in use");
        }
    }

    fn place(&self) -> Place {
        Place {
            is_optional: self.in_a_choice(),
            procedure: self.procedure().map_or(0, |_| self.names.started),
        }
    }

    /// Notes a use of a label, which can come later.
    pub(super) fn use_label(&mut self, name: &str, at: Range<usize>) {
        self.names.jumps.push(Jump {
            label: (None, name.to_owned()),
            at,
            in_assembly: false,
            place: self.place(),
        });
    }

    /// Notes a name in a value of the assembler. It can be a label or a constant, and either
    /// can come later.
    pub(super) fn use_name_in_assembly(
        &mut self,
        name: Range<usize>,
        at: Range<usize>,
        is_local: bool,
    ) {
        let owner = if is_local {
            if self.names.last.is_none() {
                let kind = self.names.missing();
                return self.report(kind, &at, "a local label needs a full label before it");
            }
            self.names.last.clone()
        } else {
            None
        };
        self.names.jumps.push(Jump {
            label: (owner, self.text[name].to_owned()),
            at,
            in_assembly: true,
            place: self.place(),
        });
    }

    /// Notes a constant that the program makes. Making it again gives it a new value.
    pub(super) fn define_constant(&mut self, name: &str) {
        self.names.constants.insert(name.to_owned());
    }

    /// Notes a use of a constant, which must be made earlier in the text.
    pub(super) fn use_constant(&mut self, name: &str, at: &Range<usize>) {
        if !self.names.constants.contains(name) {
            let can_be_later = self.in_a_choice() || self.is_in_assembly();
            self.names.early_constants.push(EarlyConstant {
                name: name.to_owned(),
                at: at.clone(),
                can_be_later,
            });
        }
    }

    /// Reports each constant that the program does not make before it uses it. The compiler
    /// can load constants from a resident file, so one that is never made is only unknown.
    fn end_constants(&mut self) {
        let mut reported = HashSet::new();
        for early in std::mem::take(&mut self.names.early_constants) {
            let EarlyConstant {
                name,
                at,
                can_be_later,
            } = early;
            if self.names.constants.contains(&name) {
                if !can_be_later {
                    let message = format!("#{name} must be made before this");
                    self.report(self.names.missing(), &at, message);
                }
            } else if reported.insert(name.clone()) {
                let message = format!("there is no constant #{name} before this");
                self.report(DiagnosticKind::Unknown, &at, message);
            }
        }
    }

    /// Reports the labels and the procedures that the program uses but does not have.
    ///
    /// Both versions refuse a jump into or out of a procedure, unless it is in assembly.
    /// AmiBlitz 3 has an option that allows it, and the program does not say if that is on.
    pub(super) fn end_names(&mut self) {
        let missing = self.names.missing();
        for jump in std::mem::take(&mut self.names.jumps) {
            let (owner, name) = &jump.label;
            let is_constant =
                jump.in_assembly && owner.is_none() && self.names.constants.contains(name);
            let Some(found) = self.names.labels.get(&jump.label) else {
                if !is_constant {
                    let message = format!("there is no label {name}");
                    self.report(missing, &jump.at, message);
                }
                continue;
            };
            let is_optional = found.is_optional || jump.place.is_optional;
            if found.procedure != jump.place.procedure && !jump.in_assembly && !is_optional {
                let kind = if self.is_blitz_basic_2() {
                    DiagnosticKind::Invalid
                } else {
                    DiagnosticKind::Unknown
                };
                let message = format!("{name} is not in the same Statement or Function as this");
                self.report(kind, &jump.at, message);
            }
        }
        self.end_constants();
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
