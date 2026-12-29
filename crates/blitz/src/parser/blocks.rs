//! Pairing the start and the end of each block.
//!
//! AmiBlitz 3 keeps one list for `If` and `While`, and another for each other kind of
//! block. So a `Repeat` can start inside an `If` and finish after it, but an `If` and a
//! `While` cannot overlap. The tree therefore has no node for a whole block, and this
//! check stands apart from it.

use std::ops::Range;

use lang198x_syntax::DiagnosticKind;

use super::{Parser, Type};
use crate::kinds;

/// The blocks that are open, with where each one started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Blocks {
    conditions: Vec<(Condition, Range<usize>)>,
    repeats: Vec<Range<usize>>,
    /// The variable of each `For`, as it is written, without its type.
    fors: Vec<(String, Range<usize>)>,
    /// Each `Select`, with the type of its value.
    selects: Vec<(Type, Range<usize>)>,
    set_err: Option<Range<usize>>,
    set_int: Option<Range<usize>>,
    procedure: Option<(Procedure, Range<usize>)>,
    /// What the open `Function` gives.
    gives: Option<Type>,
}

/// The two blocks that share a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Condition {
    If,
    /// An `If` with something after its condition, which ends with its line.
    LineIf,
    While,
    /// A `While` with something after its condition, which ends with its line.
    LineWhile,
}

/// What a program can call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Procedure {
    Statement,
    Function,
}

/// A `CNIF` or `CSIF` that is open.
#[derive(Debug)]
pub(super) struct Choice {
    at: Range<usize>,
    /// What was open before it.
    before: Blocks,
    /// What was open at the end of the part before `CELSE`.
    first: Option<Blocks>,
}

impl Parser<'_> {
    /// Reports a block that does not fit. A macro could hold its other half.
    fn unpaired(&mut self, at: &Range<usize>, message: &str) {
        let kind = if self.names.has_macros || self.uneven_choice {
            DiagnosticKind::Unknown
        } else {
            DiagnosticKind::Invalid
        };
        self.report(kind, at, message);
    }

    pub(super) fn open_condition(&mut self, kind: Condition, at: Range<usize>) {
        self.blocks.conditions.push((kind, at));
    }

    pub(super) fn check_else(&mut self, at: &Range<usize>) {
        match self.blocks.conditions.last() {
            None => self.unpaired(at, "there is no If for this Else"),
            Some((Condition::While | Condition::LineWhile, _)) => {
                self.unpaired(at, "a While is still open, and it cannot have an Else");
            }
            Some(_) => {}
        }
    }

    /// Closes an `If`, or a `While` if `is_while`.
    pub(super) fn close_condition(&mut self, is_while: bool, at: &Range<usize>) {
        let last = self.blocks.conditions.last();
        let has_while = last.map(|last| matches!(last.0, Condition::While | Condition::LineWhile));
        let message = match (has_while, is_while) {
            (None, true) => "there is no While for this",
            (None, false) => "there is no If for this",
            (Some(false), true) => "an If is still open here",
            (Some(true), false) => "a While is still open here",
            _ => {
                self.blocks.conditions.pop();
                return;
            }
        };
        self.unpaired(at, message);
    }

    /// Closes each `If` and `While` that lasts for one line.
    pub(super) fn end_line(&mut self) {
        while let Some((Condition::LineIf | Condition::LineWhile, _)) =
            self.blocks.conditions.last()
        {
            self.blocks.conditions.pop();
        }
    }

    pub(super) fn open_repeat(&mut self, at: Range<usize>) {
        self.blocks.repeats.push(at);
    }

    pub(super) fn close_repeat(&mut self, at: &Range<usize>) {
        if self.blocks.repeats.pop().is_none() {
            self.unpaired(at, "there is no Repeat for this");
        }
    }

    pub(super) fn open_for(&mut self, variable: &str, at: Range<usize>) {
        let mut open = self.blocks.fors.iter();
        if !variable.is_empty() && open.any(|(name, _)| name == variable) {
            self.unpaired(&at, "a For with this variable is still open");
        }
        self.blocks.fors.push((variable.to_owned(), at));
    }

    /// Closes the last `For`. `variable` is its name, if `Next` gives one.
    pub(super) fn close_for(&mut self, variable: Option<&str>, at: &Range<usize>) {
        let message = match (self.blocks.fors.last(), variable) {
            (None, _) => "there is no For for this".to_owned(),
            (Some((open, _)), Some(name)) if open != name => {
                format!("the For that is open here uses {open}")
            }
            _ => {
                self.blocks.fors.pop();
                return;
            }
        };
        self.unpaired(at, &message);
    }

    /// Checks that a `For` is open. `Pop For` leaves it open for the lines after it.
    pub(super) fn check_for(&mut self, at: &Range<usize>) {
        if self.blocks.fors.is_empty() {
            self.unpaired(at, "there is no For for this");
        }
    }

    pub(super) fn open_select(&mut self, at: Range<usize>) {
        self.blocks.selects.push((Type::Unknown, at));
    }

    /// Notes the type of the value of the last `Select`.
    pub(super) fn set_select_type(&mut self, found: Type) {
        if let Some(select) = self.blocks.selects.last_mut() {
            select.0 = found;
        }
    }

    /// The type of the value of the last `Select`.
    pub(super) fn select_type(&self) -> Type {
        let last = self.blocks.selects.last();
        last.map_or(Type::Unknown, |select| select.0)
    }

    /// Notes what the open `Function` gives.
    pub(super) const fn set_gives(&mut self, gives: Type) {
        self.blocks.gives = Some(gives);
    }

    /// What the open `Function` gives.
    pub(super) fn gives(&self) -> Type {
        self.blocks.gives.unwrap_or(Type::Unknown)
    }

    pub(super) fn check_select(&mut self, at: &Range<usize>) {
        if self.blocks.selects.is_empty() {
            self.unpaired(at, "there is no Select for this");
        }
    }

    pub(super) fn close_select(&mut self, at: &Range<usize>) {
        self.check_select(at);
        self.blocks.selects.pop();
    }

    pub(super) fn open_set_err(&mut self, at: &Range<usize>) {
        if self.blocks.set_err.replace(at.clone()).is_some() {
            self.unpaired(at, "a SetErr is still open here");
        }
    }

    pub(super) fn close_set_err(&mut self, at: &Range<usize>) {
        if self.blocks.set_err.take().is_none() {
            self.unpaired(at, "there is no SetErr for this");
        }
    }

    pub(super) fn open_set_int(&mut self, at: &Range<usize>) {
        if self.blocks.procedure.is_some() {
            self.unpaired(at, "a Statement or a Function cannot have a SetInt");
        }
        if self.blocks.set_int.replace(at.clone()).is_some() {
            self.unpaired(at, "a SetInt is still open here");
        }
    }

    pub(super) fn close_set_int(&mut self, at: &Range<usize>) {
        if self.blocks.set_int.take().is_none() {
            self.unpaired(at, "there is no SetInt for this");
        }
    }

    pub(super) fn open_procedure(&mut self, kind: Procedure, at: &Range<usize>) {
        if self.blocks.procedure.replace((kind, at.clone())).is_some() {
            self.unpaired(at, "a Statement or a Function is still open here");
        }
        self.names.started += 1;
        self.made.enter_procedure();
        self.holding.enter_procedure();
    }

    /// Closes a `Statement` or a `Function`. AmiBlitz 3 lets the end of either close the
    /// other.
    pub(super) fn close_procedure(&mut self, at: &Range<usize>) {
        self.blocks.gives = None;
        if self.blocks.procedure.take().is_none() {
            return self.unpaired(at, "there is no Statement or Function for this");
        }
        for (kind, start) in std::mem::take(&mut self.blocks.conditions) {
            self.unclosed_condition(kind, &start);
        }
    }

    pub(super) fn procedure(&self) -> Option<Procedure> {
        self.blocks.procedure.as_ref().map(|open| open.0)
    }

    /// Checks something that only a `Statement` or a `Function` can have.
    pub(super) fn check_procedure(&mut self, at: &Range<usize>) {
        if self.blocks.procedure.is_none() {
            self.unpaired(at, "this can only be in a Statement or a Function");
        }
    }

    fn unclosed_condition(&mut self, kind: Condition, at: &Range<usize>) {
        match kind {
            Condition::If => self.unpaired(at, "End If is missing"),
            Condition::While => self.unpaired(at, "Wend is missing"),
            Condition::LineIf | Condition::LineWhile => {}
        }
    }

    pub(super) fn open_choice(&mut self, at: Range<usize>) {
        self.choices.push(Choice {
            at,
            before: self.blocks.clone(),
            first: None,
        });
    }

    /// Starts the other part of a choice, with what was open before the first part.
    ///
    /// AmiBlitz 3 takes more than one `CELSE`, and even one without a `CNIF`.
    pub(super) fn other_choice(&mut self) {
        if let Some(choice) = self.choices.last_mut() {
            let first = std::mem::replace(&mut self.blocks, choice.before.clone());
            choice.first.get_or_insert(first);
        }
    }

    /// Ends a choice. If its parts leave different blocks open, nobody can say which
    /// blocks are open after it.
    pub(super) fn close_choice(&mut self, at: &Range<usize>) {
        let Some(choice) = self.choices.pop() else {
            return self.unpaired(at, "there is no CNIF for this");
        };
        let other = choice.first.unwrap_or(choice.before);
        self.uneven_choice |= other != self.blocks;
    }

    /// Whether a `CNIF` or a `CSIF` is open.
    pub(super) fn in_a_choice(&self) -> bool {
        !self.choices.is_empty()
    }

    /// Reports each block that is still open at the end of the program. AmiBlitz 3 lets
    /// a `SetErr` stay open.
    pub(super) fn end_blocks(&mut self) {
        self.end_line();
        let open = std::mem::take(&mut self.blocks);
        for (kind, at) in &open.conditions {
            self.unclosed_condition(*kind, at);
        }
        let choices = std::mem::take(&mut self.choices);
        let mut missing: Vec<(Range<usize>, &str)> = Vec::new();
        missing.extend(open.repeats.into_iter().map(|at| (at, "Until is missing")));
        missing.extend(open.fors.into_iter().map(|one| (one.1, "Next is missing")));
        let selects = open.selects.into_iter();
        missing.extend(selects.map(|one| (one.1, "End Select is missing")));
        missing.extend(open.set_int.map(|at| (at, "End SetInt is missing")));
        missing.extend(open.procedure.map(|(kind, at)| match kind {
            Procedure::Statement => (at, "End Statement is missing"),
            Procedure::Function => (at, "End Function is missing"),
        }));
        missing.extend(choices.into_iter().map(|one| (one.at, "CEND is missing")));
        for (at, message) in missing {
            self.unpaired(&at, message);
        }
    }

    /// The name in the next token, as a loop's variable has it: with its `*`, and with
    /// what is after its type, but without the type.
    pub(super) fn written_since(&self, start: usize) -> String {
        let mut result = String::new();
        let mut in_type = false;
        for token in &self.tokens[start..self.next] {
            let kind = token.kind();
            if in_type || kind == kinds::DOT {
                in_type = kind == kinds::DOT;
            } else if !matches!(kind, lang198x_syntax::SyntaxKind::WHITESPACE) {
                result.push_str(&self.text[token.range()]);
            }
        }
        result
    }
}
