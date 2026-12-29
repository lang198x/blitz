//! Reading `DEFTYPE`, `Dim` and `NEWTYPE`.

use lang198x_syntax::DiagnosticKind;

use super::statement::{MACRO, is_separator};
use super::{Parser, Skip};
use crate::kinds;

impl Parser<'_> {
    pub(super) fn deftype(&mut self) -> Result<(), Skip> {
        self.node(kinds::DEFTYPE, |parser| {
            parser.bump();
            parser.type_name()?;
            if parser.at_statement_end() {
                return Ok(());
            }
            loop {
                parser.node(kinds::VARIABLE, Self::typed_name)?;
                if !parser.eat(kinds::COMMA) {
                    return Ok(());
                }
            }
        })
    }

    pub(super) fn dim(&mut self) -> Result<(), Skip> {
        self.node(kinds::DIM, |parser| {
            parser.bump();
            if parser.at_word("KEEP") {
                parser.bump();
            }
            loop {
                if parser.at_word("List") {
                    parser.bump();
                }
                let start = parser.checkpoint();
                parser.node(kinds::VARIABLE, Self::typed_name)?;
                let name = parser.last_name.clone();
                if !parser.at(kinds::L_PAREN) {
                    return Err(parser.unexpected("the size of the array is missing"));
                }
                let size = parser.node_at(start, kinds::ARRAY_ITEM, |parser| {
                    parser.arguments(kinds::R_PAREN)
                });
                // A mistake in the size should not make every use of the array one too.
                parser.define_array(name);
                size?;
                if !parser.eat(kinds::COMMA) {
                    return Ok(());
                }
            }
        })
    }

    pub(super) fn newtype(&mut self) -> Result<(), Skip> {
        self.node(kinds::NEWTYPE, |parser| {
            let start = parser.here();
            parser.bump();
            let (_, name) = parser.new_type_name()?;
            // An item can have the type that it is in, so this comes first.
            parser.define_type(&name);
            let mut has_type = false;
            while let Some(kind) = parser.peek(0) {
                if is_separator(kind) {
                    parser.bump();
                } else if parser.at_word("Else") {
                    parser.unsupported("Else is not read yet");
                } else if parser.at_word("End") && parser.is(1, kinds::WORD, "NEWTYPE") {
                    parser.bump();
                    parser.bump();
                    return Ok(());
                } else if parser.uses_a_macro() {
                    parser.set_aside(DiagnosticKind::Unknown, MACRO);
                    has_type = true;
                } else if parser.next_command().is_some_and(|one| {
                    // None of Blitz Basic 2's words can be a name.
                    !one.word().is_built_in() || parser.is_blitz_basic_2()
                }) {
                    parser.unexpected("the name of a command cannot be the name of an item");
                    has_type = true;
                    parser.skip();
                } else if kind == kinds::WORD {
                    let message = format!("{} is not read yet", parser.peek_text(0));
                    parser.unsupported(&message);
                } else {
                    let result = parser.field(has_type);
                    if result.is_ok() && !parser.at_statement_end() {
                        parser.unexpected("the end of the item is missing");
                    }
                    has_type = true;
                    parser.skip();
                }
            }
            // Blitz Basic 2.10 lets the end of the program end it.
            if !parser.is_blitz_basic_2() {
                parser.report(DiagnosticKind::Invalid, &start, "End NEWTYPE is missing");
            }
            Err(Skip)
        })
    }

    /// Reads one item. One without a type has the type of the item before it.
    fn field(&mut self, has_type: bool) -> Result<(), Skip> {
        self.node(kinds::FIELD_DEFINITION, |parser| {
            // This is left from `;:@`, which hides an item from older versions.
            parser.eat(kinds::AT);
            let name = parser.here();
            let has_dollar = parser.peek_text(0).ends_with('$');
            let typed = has_dollar || {
                let skip = usize::from(parser.at_operator("*"));
                parser.peek(skip + 1) == Some(kinds::DOT)
            };
            parser.made.in_newtype = true;
            let result = parser.typed_name();
            parser.made.in_newtype = false;
            result?;
            if !(typed || has_type) {
                parser.invalid(&name, "the first item needs a type");
            }
            if parser.eat(kinds::L_BRACK) {
                parser.constant_expression()?;
                parser.expect(kinds::R_BRACK, "] is missing")?;
            }
            Ok(())
        })
    }
}
