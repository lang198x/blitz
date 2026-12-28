//! Reading statements. One ends at a colon, at the end of its line, or before `Else`.

use lang198x_syntax::{DiagnosticKind, SyntaxKind};

use super::{Parser, Skip, Type};
use crate::kinds;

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
        // A macro can stand for anything, so its statement cannot be checked.
        if self.uses_a_macro() {
            return self.set_aside(DiagnosticKind::Unknown, MACRO);
        }
        let second = self.peek(1);
        let result = match self.peek(0) {
            Some(kinds::HASH) => self.constant_definition(),
            Some(kinds::BACKSLASH) => self.assignment(),
            Some(kinds::OPERATOR) if matches!(self.peek_text(0), "*" | "+") => self.assignment(),
            Some(kinds::IDENT) => match second {
                None | Some(kinds::COLON | SyntaxKind::NEWLINE) => {
                    return self.unsupported("labels are not read yet");
                }
                Some(kinds::L_BRACE) => {
                    return self.unsupported("statements of the program's own are not read yet");
                }
                // A label does not need its colon before a command.
                Some(kinds::WORD) if self.priority(1).is_none() => {
                    return self.unsupported("labels are not read yet");
                }
                Some(kinds::IDENT) if is_equate(self.peek_text(1)) => {
                    return self.unsupported("assembly is not read yet");
                }
                _ if self.is_an_unknown_command() => {
                    let message = format!("{} is not a command that we know", self.peek_text(0));
                    return self.set_aside(DiagnosticKind::Unknown, &message);
                }
                _ => self.assignment(),
            },
            Some(kinds::WORD) => match self.peek_text(0) {
                "Let" => self.assignment(),
                "DEFTYPE" => self.deftype(),
                "Dim" => self.dim(),
                "NEWTYPE" => self.newtype(),
                "Macro" => return self.macro_definition(),
                word => return self.unsupported(&format!("{word} is not read yet")),
            },
            _ => return self.unsupported("this statement is not read yet"),
        };
        if result.is_ok() && !self.at_statement_end() {
            self.unexpected("an operator or the end of the statement is missing");
        }
        self.skip();
    }

    pub(super) fn at_statement_end(&self) -> bool {
        self.peek(0).is_none_or(is_separator) || self.at_word("Else")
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

    /// Reports the statement as not supported, and puts all of it in one node.
    pub(super) fn unsupported(&mut self, message: &str) {
        self.set_aside(DiagnosticKind::Unsupported, message);
    }

    /// Reports the statement, and puts all of it in one node.
    pub(super) fn set_aside(&mut self, kind: DiagnosticKind, message: &str) {
        let here = self.here();
        self.report(kind, &here, message);
        self.node(kinds::UNSUPPORTED, |parser| {
            while !parser.peek(0).is_none_or(is_separator) {
                parser.bump();
            }
        });
    }

    /// Sets aside `Macro` to `End Macro`. What is between them can be only a part of a
    /// statement.
    fn macro_definition(&mut self) {
        let here = self.here();
        self.report(DiagnosticKind::Unsupported, &here, "Macro is not read yet");
        self.node(kinds::UNSUPPORTED, |parser| {
            while parser.peek(0).is_some() {
                let ends = parser.at_word("End") && parser.is(1, kinds::WORD, "Macro");
                parser.bump();
                if ends {
                    return parser.bump();
                }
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
        let has_let = self.at_word("Let");
        if !checked || has_let {
            self.bump();
        }
        let start = self.checkpoint();
        let from = self.here().start;
        let target = self.variable()?;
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

    fn check_assigned(&mut self, target: Type, value: Type, at: &std::ops::Range<usize>) {
        match (target, value) {
            (Type::Number, Type::Text) => self.invalid(at, "a number is needed here"),
            (Type::Text, Type::Number) => self.invalid(at, "a string is needed here"),
            _ => {}
        }
    }

    /// `#width=320`. AmiBlitz 3 also takes a name without a value.
    fn constant_definition(&mut self) -> Result<(), Skip> {
        self.node(kinds::CONSTANT_DEFINITION, |parser| {
            parser.constant_name()?;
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

/// Whether a token ends every statement.
pub(super) fn is_separator(kind: SyntaxKind) -> bool {
    matches!(kind, kinds::COLON | SyntaxKind::NEWLINE)
}

/// Whether a name gives a value to a label, as in `width equ 320`.
fn is_equate(name: &str) -> bool {
    matches!(name, "equ" | "EQU" | "SET")
}
