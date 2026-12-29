//! Reading variables, as `getparameter` and `calcvar` do in AmiBlitz 3's compiler.

use std::ops::Range;

use lang198x_syntax::SyntaxKind;

use super::arrays_and_types::Missing;
use super::held::{Held, TypeOf};
use super::{Parser, Skip, Type};
use crate::kinds;

/// A variable that was read.
pub(super) struct Variable {
    pub(super) holds: Type,
    /// Whether other items follow it in memory, so it can take several values.
    pub(super) has_neighbours: bool,
    /// An array that is not made before this.
    pub(super) missing: Option<Missing>,
    /// An array with empty brackets, which only a list can have in some places.
    pub(super) empty: Option<(Held, Range<usize>)>,
    /// Its type, if that is known.
    pub(super) type_of: Option<TypeOf>,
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
            empty: None,
            type_of: None,
        };
        let mut inside = None;
        if !self.at(kinds::BACKSLASH) {
            let from = self.here().start;
            found.holds = self.node(kinds::VARIABLE, Self::typed_name)?;
            if self.at(kinds::L_PAREN) {
                found.has_neighbours = !self.is_blitz_basic_2();
                let at = from..self.last_end();
                found.missing = self.missing_array(at.clone());
                let held = self.array();
                if let Some(held) = &held {
                    inside = self.use_array(held, at.clone());
                }
                // A list has empty brackets.
                let places = self.node_at(start, kinds::ARRAY_ITEM, |parser| {
                    parser.any_arguments(kinds::R_PAREN)
                })?;
                if let Some(held) = held {
                    if places == 0 {
                        found.empty = Some((held, at));
                    } else {
                        self.check_places(&held, places, at);
                    }
                }
            } else {
                inside = self.use_variable(from..self.last_end());
            }
            found.holds = self.holds(inside.as_ref(), found.holds);
        } else {
            inside = self.path_type();
        }
        while self.at(kinds::BACKSLASH) {
            found.has_neighbours = true;
            if let Some(missing) = &mut found.missing {
                missing.must_be_an_array();
            }
            if let Some((held, at)) = found.empty.take() {
                self.check_list(&held, at);
            }
            let holds = inside.take();
            inside = self.node_at(start, kinds::FIELD, |parser| {
                parser.bump();
                // `\\x` uses the second path, from `USEPATH2`.
                if parser.touches(kinds::BACKSLASH) {
                    parser.not_in_blitz_basic_2("Blitz Basic 2 has only one path")?;
                    parser.bump();
                }
                let from = parser.here().start;
                parser.plain_name("the name of an item is missing")?;
                let at = from..parser.last_end();
                let has_place = parser.eat(kinds::L_BRACK);
                if has_place {
                    parser.expression()?;
                    parser.expect(kinds::R_BRACK, "] is missing")?;
                }
                found.has_neighbours = !(has_place && parser.is_blitz_basic_2());
                Ok(parser.use_item(holds, at, has_place))
            })?;
            found.holds = self.holds(inside.as_ref(), Type::Unknown);
        }
        found.type_of = inside;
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
        self.last_type = None;
        self.note_name(false);
        let holds = if has_dollar {
            self.last_type = Some("s".to_owned());
            Type::Text
        } else if self.at(kinds::DOT) {
            let (holds, at) = self.new_type_name()?;
            self.last_type = Some(self.text[at.clone()].to_owned());
            self.check_type(at, is_pointer);
            holds
        } else {
            Type::Unknown
        };
        // What a pointer holds is an address, whatever its type.
        Ok(if is_pointer { Type::Unknown } else { holds })
    }

    /// Whether `total@` comes next. In AmiBlitz 3, that is how far a variable of the main
    /// program is from the address in `a5`, as in `MOVE.l total@(a5),d0`.
    pub(super) fn is_place_of_a_variable(&self) -> bool {
        let after = self.ahead(0) + self.name_length();
        !self.is_blitz_basic_2()
            && !self.peek_text(0).ends_with('$')
            && self.tokens.get(after).map(|token| token.kind()) == Some(kinds::AT)
    }

    pub(super) fn place_of_a_variable(&mut self) -> Result<Type, Skip> {
        self.node(kinds::VARIABLE, |parser| {
            let at = parser.here().start;
            parser.name("the name of a variable is missing")?;
            parser.note_place(at..parser.last_end());
            parser.bump();
            Ok(Type::Number)
        })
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
                "l" if parser.is_blitz_basic_2() => Type::Long,
                "b" | "w" | "l" | "q" => Type::Number,
                "f" | "d" => Type::Fraction,
                "s" => Type::Text,
                _ => Type::Unknown,
            };
            let start = parser.here().start;
            parser.plain_name("the name of a type is missing")?;
            Ok((holds, start..parser.last_end()))
        })
    }

    /// Reads values in brackets, which can be empty, and counts them.
    pub(super) fn any_arguments(&mut self, end: SyntaxKind) -> Result<usize, Skip> {
        if self.peek(1) != Some(end) {
            return self.arguments(end);
        }
        self.node(kinds::ARGUMENTS, |parser| {
            parser.bump();
            parser.bump();
        });
        Ok(0)
    }

    /// Reads one value or more in brackets, up to `end`, and counts them.
    pub(super) fn arguments(&mut self, end: SyntaxKind) -> Result<usize, Skip> {
        self.node(kinds::ARGUMENTS, |parser| {
            parser.bump();
            for count in 1.. {
                parser.expression()?;
                if !parser.eat(kinds::COMMA) {
                    parser.expect(end, "a comma or the closing bracket is missing")?;
                    return Ok(count);
                }
            }
            Err(Skip)
        })
    }
}
