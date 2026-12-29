//! Reading `DEFTYPE`, `Dim` and `NEWTYPE`.

use std::{collections::HashMap, ops::Range};

use lang198x_syntax::DiagnosticKind;

use super::held::Item;
use super::statement::{MACRO, is_separator};
use super::{Parser, Skip};
use crate::kinds;

impl Parser<'_> {
    pub(super) fn deftype(&mut self) -> Result<(), Skip> {
        self.node(kinds::DEFTYPE, |parser| {
            parser.bump();
            let (_, name) = parser.new_type_name()?;
            parser.check_type(name.clone(), false);
            if parser.at_statement_end() {
                parser.set_usual_type(&name);
                return Ok(());
            }
            loop {
                parser.node(kinds::VARIABLE, Self::typed_name)?;
                parser.set_type(&name);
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
                let is_list = parser.at_word("List");
                if is_list {
                    parser.bump();
                }
                let start = parser.checkpoint();
                let from = parser.here().start;
                parser.node(kinds::VARIABLE, Self::typed_name)?;
                let at = from..parser.last_end();
                let name = (parser.last_name.clone(), parser.last_type.clone());
                if !parser.at(kinds::L_PAREN) {
                    return Err(parser.unexpected("the size of the array is missing"));
                }
                let size = parser.node_at(start, kinds::ARRAY_ITEM, |parser| {
                    parser.arguments(kinds::R_PAREN)
                });
                // A mistake in the size should not make every use of the array one too.
                (parser.last_name, parser.last_type) = name;
                parser.define_array(size.as_ref().ok().copied(), is_list, at);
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
            // The items are not all known if there is a macro or a mistake among them.
            let mut items = Some(HashMap::new());
            let mut last_type = None;
            let mut has_type = false;
            while let Some(kind) = parser.peek(0) {
                if is_separator(kind) {
                    parser.bump();
                } else if parser.at_word("Else") {
                    items = None;
                    parser.unsupported("Else is not read yet");
                } else if parser.at_word("End") && parser.is(1, kinds::WORD, "NEWTYPE") {
                    parser.bump();
                    parser.bump();
                    parser.define_items(&name, items);
                    return Ok(());
                } else if parser.uses_a_macro() {
                    items = None;
                    parser.set_aside(DiagnosticKind::Unknown, MACRO);
                    has_type = true;
                } else if parser.next_command().is_some_and(|one| {
                    // None of Blitz Basic 2's words can be a name.
                    !one.word().is_built_in() || parser.is_blitz_basic_2()
                }) {
                    items = None;
                    parser.unexpected("the name of a command cannot be the name of an item");
                    has_type = true;
                    parser.skip();
                } else if kind == kinds::WORD {
                    items = None;
                    let message = format!("{} is not read yet", parser.peek_text(0));
                    parser.unsupported(&message);
                } else {
                    let result = parser.field(has_type);
                    match (&result, &mut items) {
                        (Ok((at, given, has_count)), Some(items)) => {
                            last_type = given.clone().or(last_type);
                            let item = Item {
                                holds: last_type.clone(),
                                is_pointer: parser.text[at.clone()].starts_with('*'),
                                has_count: *has_count,
                            };
                            parser.define_item(items, at, item);
                        }
                        _ => items = None,
                    }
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
    /// Says where its name is, the type that it gives, and whether it has a count.
    fn field(&mut self, has_type: bool) -> Result<(Range<usize>, Option<String>, bool), Skip> {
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
            let given = parser.last_type.clone();
            let at = name.start..parser.last_end();
            if !(typed || has_type) {
                parser.invalid(&name, "the first item needs a type");
            }
            let has_count = parser.eat(kinds::L_BRACK);
            if has_count {
                parser.constant_expression()?;
                parser.expect(kinds::R_BRACK, "] is missing")?;
            }
            Ok((at, given, has_count))
        })
    }
}
