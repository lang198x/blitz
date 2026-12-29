//! Reading variables, as `getparameter` and `calcvar` do in AmiBlitz 3's compiler.

use std::ops::Range;

use lang198x_syntax::SyntaxKind;

use super::arrays_and_types::Missing;
use super::{Parser, Skip, Type};
use crate::kinds;

/// A variable that was read.
pub(super) struct Variable {
    pub(super) holds: Type,
    /// Whether other items follow it in memory, so it can take several values.
    pub(super) has_neighbours: bool,
    /// An array that is not made before this.
    pub(super) missing: Option<Missing>,
}

impl Parser<'_> {
    /// Reads a variable, an item of an array, or an item of a `NEWTYPE`. An array must be
    /// made first.
    pub(super) fn variable(&mut self) -> Result<Variable, Skip> {
        let mut found = self.variable_or_command()?;
        if let Some(mut missing) = found.missing.take() {
            missing.must_be_an_array();
            self.note_missing(missing);
        }
        Ok(found)
    }

    /// Reads what looks like a variable, but could be a command such as `Frob(1)` from a
    /// library that we do not have.
    pub(super) fn variable_or_command(&mut self) -> Result<Variable, Skip> {
        let start = self.checkpoint();
        let mut found = Variable {
            holds: Type::Unknown,
            has_neighbours: false,
            missing: None,
        };
        if !self.at(kinds::BACKSLASH) {
            let from = self.here().start;
            found.holds = self.node(kinds::VARIABLE, Self::typed_name)?;
            if self.at(kinds::L_PAREN) {
                found.has_neighbours = !self.is_blitz_basic_2();
                found.missing = self.missing_array(from..self.last_end());
                // A list has empty brackets.
                self.node_at(start, kinds::ARRAY_ITEM, |parser| {
                    parser.any_arguments(kinds::R_PAREN)
                })?;
            }
        }
        while self.at(kinds::BACKSLASH) {
            found.holds = Type::Unknown;
            found.has_neighbours = true;
            if let Some(missing) = &mut found.missing {
                missing.must_be_an_array();
            }
            self.node_at(start, kinds::FIELD, |parser| {
                parser.bump();
                // `\\x` uses the second path, from `USEPATH2`.
                if parser.touches(kinds::BACKSLASH) {
                    parser.not_in_blitz_basic_2("Blitz Basic 2 has only one path")?;
                    parser.bump();
                }
                parser.plain_name("the name of an item is missing")?;
                let has_place = parser.eat(kinds::L_BRACK);
                if has_place {
                    parser.expression()?;
                    parser.expect(kinds::R_BRACK, "] is missing")?;
                }
                found.has_neighbours = !(has_place && parser.is_blitz_basic_2());
                Ok(())
            })?;
        }
        Ok(found)
    }

    /// Reads a name with its `*` and its type, and says what it holds.
    pub(super) fn typed_name(&mut self) -> Result<Type, Skip> {
        let is_pointer = self.at_operator("*");
        if is_pointer {
            self.bump();
        }
        let has_dollar = self.peek_text(0).ends_with('$');
        let name_at = self.here().start;
        // AmiBlitz 3 takes even `*3` as a name.
        let takes_a_number = is_pointer && !self.is_blitz_basic_2();
        if !(takes_a_number && self.eat(kinds::INTEGER)) {
            self.name("the name of a variable is missing")?;
        }
        let pointer = if is_pointer { "*" } else { "" };
        self.last_name = format!("{pointer}{}", &self.text[name_at..self.last_end()]);
        let holds = if has_dollar {
            Type::Text
        } else if self.at(kinds::DOT) {
            let (holds, at) = self.new_type_name()?;
            self.check_type(at, is_pointer);
            holds
        } else {
            Type::Unknown
        };
        // What a pointer holds is an address, whatever its type.
        Ok(if is_pointer { Type::Unknown } else { holds })
    }

    /// How many tokens the name that comes next has.
    pub(super) fn name_length(&self) -> usize {
        let kind = |at: usize| self.tokens.get(at).map(|token| token.kind());
        let start = self.ahead(0);
        let mut end = start + 1;
        while matches!(kind(end), Some(kinds::APOSTROPHE | kinds::QUESTION)) {
            end += 1;
            if matches!(kind(end), Some(kinds::IDENT | kinds::INTEGER)) {
                end += 1;
            }
        }
        end - start
    }

    /// Whether a call of the program's own procedure comes next.
    pub(super) fn is_call(&self) -> bool {
        self.at(kinds::IDENT) && self.peek(self.name_length()) == Some(kinds::L_BRACE)
    }

    fn name(&mut self, message: &str) -> Result<(), Skip> {
        self.expect(kinds::IDENT, message)?;
        // A name can hold an apostrophe or a question mark after its first letter.
        // In Blitz Basic 2 it can only hold an apostrophe.
        while self.touches(kinds::APOSTROPHE) || self.touches(kinds::QUESTION) {
            if self.at(kinds::QUESTION) {
                self.not_in_blitz_basic_2("a name cannot hold a ? in Blitz Basic 2")?;
            }
            self.bump();
            if self.touches(kinds::IDENT) || self.touches(kinds::INTEGER) {
                self.bump();
            }
        }
        Ok(())
    }

    /// Reads a name that cannot end with a `$`.
    pub(super) fn plain_name(&mut self, message: &str) -> Result<(), Skip> {
        if self.at(kinds::IDENT) && self.peek_text(0).ends_with('$') {
            return Err(self.unexpected("this name cannot have a $"));
        }
        self.name(message)
    }

    /// Reads `.w`, and says what a variable of that type holds. The type must be made first.
    pub(super) fn type_name(&mut self) -> Result<Type, Skip> {
        let (holds, at) = self.new_type_name()?;
        self.check_type(at, false);
        Ok(holds)
    }

    /// Reads `.w`, which can be a type that is not made yet, and says where its name is.
    pub(super) fn new_type_name(&mut self) -> Result<(Type, Range<usize>), Skip> {
        self.node(kinds::TYPE_NAME, |parser| {
            parser.expect(kinds::DOT, "a type is missing")?;
            let holds = match parser.peek_text(0) {
                // A string gives its address to one of these in Blitz Basic 2.
                "l" if parser.is_blitz_basic_2() => Type::Unknown,
                "b" | "w" | "l" | "q" | "f" | "d" => Type::Number,
                "s" => Type::Text,
                _ => Type::Unknown,
            };
            let start = parser.here().start;
            parser.plain_name("the name of a type is missing")?;
            Ok((holds, start..parser.last_end()))
        })
    }

    /// Reads values in brackets, which can be empty.
    pub(super) fn any_arguments(&mut self, end: SyntaxKind) -> Result<(), Skip> {
        if self.peek(1) != Some(end) {
            return self.arguments(end);
        }
        self.node(kinds::ARGUMENTS, |parser| {
            parser.bump();
            parser.bump();
        });
        Ok(())
    }

    /// Reads one value or more in brackets, up to `end`.
    pub(super) fn arguments(&mut self, end: SyntaxKind) -> Result<(), Skip> {
        self.node(kinds::ARGUMENTS, |parser| {
            parser.bump();
            loop {
                parser.expression()?;
                if !parser.eat(kinds::COMMA) {
                    return parser.expect(end, "a comma or the closing bracket is missing");
                }
            }
        })
    }
}
