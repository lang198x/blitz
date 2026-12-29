//! Reading statements. One ends at a colon, at the end of its line, or before `Else`.

use lang198x_syntax::{DiagnosticKind, SyntaxKind};

use super::blocks::Condition;
use super::structure::After;
use super::{Parser, Skip, Type};
use crate::{Token, kinds};

/// What is said of a statement with a command that only has its number.
const UNNAMED: &str = "this uses a command from a library that we do not have";

/// What is said of a statement that uses a macro.
pub(super) const MACRO: &str = "this depends on what a macro stands for";

impl Parser<'_> {
    pub(super) fn statements(&mut self) {
        while let Some(kind) = self.peek(0) {
            if self.is_hidden_field() {
                // This only means something in a `NEWTYPE`.
                while !matches!(self.peek(0), None | Some(SyntaxKind::NEWLINE)) {
                    self.bump();
                }
            } else if is_separator(kind) {
                self.bump();
                if kind == SyntaxKind::NEWLINE {
                    self.end_line();
                }
            } else {
                self.statement();
            }
        }
    }

    /// Whether `:@` comes next, just after a comment.
    fn is_hidden_field(&self) -> bool {
        let next = self.ahead(0);
        let last = next.checked_sub(1).map(|last| self.tokens[last].kind());
        last == Some(SyntaxKind::COMMENT)
            && self.at(kinds::COLON)
            && self.peek(1) == Some(kinds::AT)
    }

    fn statement(&mut self) {
        // The body of a macro can have `!` and `` ` `` in it.
        if self.uses_a_macro() && !self.at_word("Macro") && !self.at_word("Else") {
            self.guess_block();
            // It could have a `USEPATH` in it.
            self.lose_path();
            return self.set_aside(DiagnosticKind::Unknown, MACRO);
        }
        if self.has_an_unnamed_command() && !self.at_word("Else") {
            self.guess_block();
            return self.set_aside(DiagnosticKind::Unknown, UNNAMED);
        }
        let result = match self.peek(0) {
            _ if self.is_label() => self.label(),
            Some(kinds::HASH) => self.constant_definition().map(|()| After::End),
            Some(kinds::BACKSLASH) => self.assignment().map(|()| After::End),
            Some(kinds::OPERATOR) if matches!(self.peek_text(0), "*" | "+") => {
                self.assignment().map(|()| After::End)
            }
            Some(kinds::IDENT) if self.is_call() => self.call(false).map(|_| After::End),
            Some(kinds::IDENT) => match self.peek(1) {
                Some(kinds::IDENT) if is_equate(self.peek_text(1)) => {
                    self.equate().map(|()| After::End)
                }
                _ if self.is_an_unknown_command() => {
                    let message = format!("{} is not a command that we know", self.peek_text(0));
                    return self.set_aside(DiagnosticKind::Unknown, &message);
                }
                _ => self.assignment().map(|()| After::End),
            },
            Some(kinds::WORD) => {
                let word = self.peek_text(0);
                match word {
                    "Let" => self.assignment().map(|()| After::End),
                    "DEFTYPE" => self.deftype().map(|()| After::End),
                    "Dim" => self.dim().map(|()| After::End),
                    "NEWTYPE" => self.newtype().map(|()| After::End),
                    _ => match self.structure(word) {
                        Some(result) => result,
                        None => match self.next_command() {
                            Some(command) if !command.word().is_built_in() => self.command(command),
                            _ => match self.built_in(word) {
                                Some(result) => result.map(|()| After::End),
                                None => match self.assembly(word) {
                                    Some(result) => result,
                                    None => {
                                        let message = format!("{word} is not read yet");
                                        return self.unsupported(&message);
                                    }
                                },
                            },
                        },
                    },
                }
            }
            _ => return self.unsupported("this statement is not read yet"),
        };
        match result {
            Ok(After::Statement) => return,
            Ok(After::End) if !self.at_statement_end() => {
                self.unexpected("an operator or the end of the statement is missing");
            }
            _ => {}
        }
        self.skip();
    }

    pub(super) fn at_statement_end(&self) -> bool {
        self.ends_at(0)
    }

    /// Whether the statement ends before the token that is `skip` after the next one.
    pub(super) fn ends_at(&self, skip: usize) -> bool {
        self.peek(skip).is_none_or(is_separator) || self.is(skip, kinds::WORD, "Else")
    }

    /// Whether a colon or the end of the line comes next.
    pub(super) fn at_separator(&self) -> bool {
        self.peek(0).is_none_or(is_separator)
    }

    /// Where the token that is `skip` after the next one ends.
    pub(super) fn end_of(&self, skip: usize) -> usize {
        let token = self.tokens.get(self.ahead(skip));
        token.map_or(self.text.len(), |token| token.range().end)
    }

    /// Whether the statement calls a macro, or uses a value given to one.
    pub(super) fn uses_a_macro(&self) -> bool {
        self.rest_has(|parser, at| {
            matches!(
                parser.tokens[at].kind(),
                kinds::BANG | kinds::MACRO_PARAMETER
            )
        })
    }

    /// Whether the statement has a command that a listing shows as its number, such as
    /// `?$9B01?`. It is from a library that we do not have.
    fn has_an_unnamed_command(&self) -> bool {
        let kind = |at: usize| self.tokens.get(at).map(Token::kind);
        self.is_blitz_basic_2()
            && self.rest_has(|parser, at| {
                kind(at) == Some(kinds::QUESTION)
                    && kind(at + 1) == Some(kinds::INTEGER)
                    && kind(at + 2) == Some(kinds::QUESTION)
                    && parser.text[parser.tokens[at + 1].range()].starts_with('$')
            })
    }

    /// Whether any token of the rest of the statement passes a test.
    fn rest_has(&self, test: impl Fn(&Self, usize) -> bool) -> bool {
        (self.next..self.tokens.len())
            .filter(|&at| !self.ignored[at])
            .take_while(|&at| !is_separator(self.tokens[at].kind()))
            .any(|at| test(self, at))
    }

    /// Whether a name can only be a command from a library that we do not have.
    ///
    /// A value cannot follow a variable. `line \x,\y` could be a path with a space in
    /// it, but a path on its own does nothing.
    fn is_an_unknown_command(&self) -> bool {
        match self.peek(1) {
            Some(
                kinds::IDENT
                | kinds::INTEGER
                | kinds::DECIMAL
                | kinds::STRING
                | kinds::UNTERMINATED_STRING
                | kinds::HASH
                | kinds::QUESTION,
            ) => true,
            Some(kinds::BACKSLASH) => {
                self.ahead(1) > self.ahead(0) + 1
                    && !self.rest_has(|parser, at| &parser.text[parser.tokens[at].range()] == "=")
            }
            _ => false,
        }
    }

    /// Notes the block that a statement with a macro starts or ends, as far as its first
    /// word tells.
    fn guess_block(&mut self) {
        let at = self.here();
        match self.peek_text(0) {
            "If" => {
                let is_then =
                    |parser: &Self, one: usize| parser.spelled(&parser.tokens[one]) == "Then";
                let kind = if self.rest_has(is_then) {
                    Condition::LineIf
                } else {
                    Condition::If
                };
                self.open_condition(kind, at);
            }
            "While" => self.open_condition(Condition::While, at),
            "Select" => self.open_select(at),
            "Until" => self.close_repeat(&at),
            "For" => {
                let variable = self.peek_text(1);
                self.open_for(variable, at);
            }
            _ => {}
        }
    }

    /// Reports the statement as not supported, and puts all of it in one node.
    pub(super) fn unsupported(&mut self, message: &str) {
        self.set_aside(DiagnosticKind::Unsupported, message);
    }

    /// Reports the statement, and puts all of it in one node.
    pub(super) fn set_aside(&mut self, kind: DiagnosticKind, message: &str) {
        let here = self.here();
        self.report(kind, &here, message);
        self.node(kinds::UNSUPPORTED, |parser| {
            // An `Else` ends a statement, but one that comes first must be read, or the
            // parser would never get past it.
            if parser.at_word("Else") {
                parser.bump();
            }
            let has_variables = parser.at_word("PutReg") || parser.at_word("GetReg");
            while !parser.at_statement_end() {
                if has_variables {
                    parser.note_type();
                }
                parser.bump();
            }
        });
    }

    /// Puts what is left of a statement in an `ERROR` node.
    pub(super) fn skip(&mut self) {
        if !self.at_statement_end() {
            self.node(SyntaxKind::ERROR, |parser| {
                while !parser.at_statement_end() {
                    parser.bump();
                }
            });
        }
    }

    /// `a=1`, `Let a=1`, `a+1`, which means `a=a+1`, or a variable on its own.
    fn assignment(&mut self) -> Result<(), Skip> {
        let whole = self.checkpoint();
        // A `+` in front turns off the check of types.
        let checked = !self.at_operator("+");
        if !checked {
            self.not_in_blitz_basic_2("a statement cannot start with + in Blitz Basic 2")?;
        }
        let has_let = self.at_word("Let");
        if !checked || has_let {
            self.bump();
        }
        let start = self.checkpoint();
        let from = self.here().start;
        let mut target = self.variable_or_command()?;
        let target_at = from..self.last_end();
        if let Some(mut missing) = target.missing.take() {
            // `Frob(1)` on its own could be a command, but `Frob(1)=2` could not.
            if !self.at_statement_end() || has_let {
                missing.must_be_an_array();
            }
            self.note_missing(missing);
        }
        if let Some((held, at)) = target.empty.take()
            && !self.at_statement_end()
        {
            self.check_list(&held, at);
        }
        if self.at_statement_end() && checked {
            self.node_at(whole, kinds::DECLARATION, |_| ());
            return Ok(());
        }
        // This comes first, because a node cannot start inside one that is still open.
        let is_short = self.priority(0).is_some() && !self.peek_text(0).starts_with('=');
        let first = if is_short {
            let to = self.last_end();
            self.operators(start, (target.holds, from..to), 0)
        } else {
            Ok(target.holds)
        };
        if target.holds == Type::Record {
            self.invalid(&target_at, WHOLE_NEWTYPE);
        }
        self.node_at(whole, kinds::ASSIGNMENT, |parser| {
            first?;
            if !is_short {
                if matches!(parser.peek_text(0), "=<" | "=>") {
                    return Err(parser.unexpected("a value is missing after ="));
                }
                if !parser.at_operator("=") {
                    return Err(parser.unexpected("= or another operator is missing"));
                }
                parser.bump();
                parser.assigned(target.holds, checked)?;
            }
            // Later values go to the items after the first.
            while target.has_neighbours && parser.eat(kinds::COMMA) {
                // Those of a `NEWTYPE` can have other types.
                parser.assigned(Type::Unknown, checked)?;
            }
            Ok(())
        })
    }

    /// Reads a value for something that holds `target`.
    fn assigned(&mut self, target: Type, checked: bool) -> Result<(), Skip> {
        let (value, at) = self.measured(Self::expression)?;
        if checked {
            self.check_assigned(target, value, &at);
        }
        Ok(())
    }

    pub(super) fn check_assigned(
        &mut self,
        target: Type,
        value: Type,
        at: &std::ops::Range<usize>,
    ) {
        const NUMBER: &str = "a number is needed here";
        const TEXT: &str = "a string is needed here";
        match (target, value) {
            (Type::Number | Type::Fraction, Type::Text) => self.invalid(at, NUMBER),
            (Type::Text, value) if value.is_number() => self.invalid(at, TEXT),
            (Type::Assumed, Type::Text) => self.note_misfit(at.clone(), NUMBER.to_owned(), false),
            (Type::Text, Type::Assumed) => self.note_misfit(at.clone(), TEXT.to_owned(), false),
            _ => {}
        }
    }

    /// `#width=320`. AmiBlitz 3 also takes a name without a value.
    fn constant_definition(&mut self) -> Result<(), Skip> {
        self.node(kinds::CONSTANT_DEFINITION, |parser| {
            let name = parser.constant_name()?;
            parser.define_constant(name);
            if parser.at_statement_end() {
                return Ok(());
            }
            if !parser.at_operator("=") {
                return Err(parser.unexpected("= is missing"));
            }
            parser.bump();
            parser.constant_expression()
        })
    }
}

/// What is said of a `NEWTYPE` that is given a value without the name of an item.
pub(super) const WHOLE_NEWTYPE: &str = "all of a NEWTYPE cannot be given a value at once";

/// Whether a token ends every statement.
pub(super) fn is_separator(kind: SyntaxKind) -> bool {
    matches!(kind, kinds::COLON | SyntaxKind::NEWLINE)
}

/// Whether a name gives a value to a label, as in `width equ 320`.
fn is_equate(name: &str) -> bool {
    matches!(name, "equ" | "EQU" | "SET")
}
