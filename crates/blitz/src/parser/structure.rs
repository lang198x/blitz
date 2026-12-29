//! Reading the statements that give a program its structure: blocks, labels, jumps,
//! procedures, macros and conditional compiling.

use std::ops::Range;

use lang198x_syntax::SyntaxKind;

use lang198x_syntax::DiagnosticKind;

use super::blocks::{Condition, Procedure};
use super::names::Signature;
use super::{Parser, Skip, Type};
use crate::kinds;

/// What can come after a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum After {
    /// A colon, the end of the line, or `Else`.
    End,
    /// Another statement can follow at once, as in `If a=1 Goto x`.
    Statement,
}

/// How many values a procedure can take in Blitz Basic 2.10.
const MOST_VALUES: usize = 6;

pub(super) type Read = Result<After, Skip>;

impl Parser<'_> {
    /// Reads a statement of the structure, or gives `None` for any other word.
    pub(super) fn structure(&mut self, word: &str) -> Option<Read> {
        let at = self.here();
        Some(match word {
            "If" => self.condition(kinds::IF, at, [Condition::If, Condition::LineIf]),
            "Then" => self.marker(kinds::THEN, After::Statement),
            "Else" => {
                self.check_else(&at);
                self.marker(kinds::ELSE, After::Statement)
            }
            "EndIf" => {
                self.close_condition(false, &at);
                self.marker(kinds::END_BLOCK, After::End)
            }
            "While" => self.condition(kinds::WHILE, at, [Condition::While, Condition::LineWhile]),
            "Wend" => {
                self.close_condition(true, &at);
                self.marker(kinds::END_BLOCK, After::End)
            }
            "Repeat" => {
                self.open_repeat(at);
                self.marker(kinds::REPEAT, After::End)
            }
            "Until" => {
                self.close_repeat(&at);
                self.with_value(kinds::UNTIL, After::Statement)
            }
            "Forever" => {
                self.close_repeat(&at);
                self.marker(kinds::FOREVER, After::End)
            }
            "For" => self.for_statement(at),
            "Next" => self.next_statement(&at),
            "Select" => {
                self.open_select(at);
                self.node(kinds::SELECT, |parser| {
                    parser.bump();
                    let found = parser.expression()?;
                    parser.set_select_type(found);
                    Ok(After::End)
                })
            }
            "Case" => {
                self.check_select(&at);
                self.node(kinds::CASE, |parser| {
                    parser.bump();
                    let (found, at) = parser.measured(Self::expression)?;
                    parser.check_assigned(parser.select_type(), found, &at);
                    Ok(After::End)
                })
            }
            "Default" => {
                self.check_select(&at);
                self.marker(kinds::DEFAULT, After::End)
            }
            "SetErr" => {
                self.open_set_err(&at);
                self.marker(kinds::SET_ERR, After::End)
            }
            "SetInt" => {
                self.open_set_int(&at);
                self.node(kinds::SET_INT, |parser| {
                    parser.bump();
                    parser.constant_expression()
                })
                .map(|()| After::End)
            }
            "End" => self.end_statement(&at),
            "Goto" | "Gosub" => self.node(kinds::JUMP, |parser| {
                parser.bump();
                parser.label_name()?;
                Ok(After::End)
            }),
            "On" => self.on_statement(),
            "Return" => self.marker(kinds::RETURN, After::End),
            "Restore" => self.node(kinds::RESTORE, |parser| {
                parser.bump();
                if !parser.at_statement_end() {
                    parser.label_name()?;
                }
                Ok(After::End)
            }),
            "Pop" => self.pop_statement(&at),
            "Statement" | "Function" => self.procedure_statement(word, &at),
            "AsmExit" => {
                self.check_procedure(&at);
                self.marker(kinds::PROCEDURE_RETURN, After::End)
            }
            "SHARED" => {
                if self.is_blitz_basic_2() {
                    self.check_procedure(&at);
                }
                self.shared_statement()
            }
            "Macro" | "Object" => self.macro_definition(&at),
            "CNIF" => {
                self.open_choice(at);
                self.node(kinds::CNIF, |parser| {
                    parser.bump();
                    parser.constant_expression()?;
                    Ok(After::End)
                })
            }
            "CSIF" => {
                self.open_choice(at);
                self.with_value(kinds::CNIF, After::End)
            }
            "CELSE" => {
                self.other_choice();
                self.marker(kinds::CELSE, After::Statement)
            }
            "CEND" => {
                self.close_choice(&at);
                self.marker(kinds::CEND, After::Statement)
            }
            "CERR" => self.with_value(kinds::CERR, After::End),
            "INCLUDE" | "XINCLUDE" | "IncBin" | "INCDIR" => self.include_statement(word),
            _ => return None,
        })
    }

    /// Reads a word that takes nothing.
    fn marker(&mut self, kind: SyntaxKind, after: After) -> Read {
        self.node(kind, Self::bump);
        Ok(after)
    }

    /// Reads a word and the value that it takes.
    fn with_value(&mut self, kind: SyntaxKind, after: After) -> Read {
        self.node(kind, |parser| {
            parser.bump();
            parser.expression()
        })
        .map(|_| after)
    }

    /// `If` or `While`, with its condition and its `Then`. AmiBlitz 3 does not need the
    /// `Then`. If anything comes after the condition, the block ends with its line.
    fn condition(
        &mut self,
        node: SyntaxKind,
        at: Range<usize>,
        [block, line]: [Condition; 2],
    ) -> Read {
        let result = self.node(node, |parser| {
            parser.bump();
            parser.expression()?;
            let has_then = parser.at_word("Then");
            if has_then {
                parser.bump();
            }
            Ok(has_then)
        });
        let ends_with_its_line = matches!(result, Ok(true)) || !self.at_separator();
        let kind = if result.is_ok() && ends_with_its_line {
            line
        } else {
            block
        };
        self.open_condition(kind, at);
        result.map(|_| After::Statement)
    }

    fn for_statement(&mut self, at: Range<usize>) -> Read {
        let mut name = String::new();
        let result = self.node(kinds::FOR, |parser| {
            parser.bump();
            let holds = if parser.at(kinds::INTEGER) && !parser.is_blitz_basic_2() {
                // `For 1 To 3` counts without a variable.
                Type::Number
            } else {
                let start = parser.next;
                let holds = parser.variable()?.holds;
                name = parser.written_since(start);
                if !parser.at_operator("=") {
                    return Err(parser.unexpected("= is missing"));
                }
                parser.bump();
                holds
            };
            parser.value_for(holds)?;
            if !parser.at_word("To") {
                return Err(parser.unexpected("To is missing"));
            }
            parser.bump();
            parser.value_for(holds)?;
            if parser.at_word("Step") {
                parser.bump();
                parser.value_for(holds)?;
            }
            Ok(After::End)
        });
        self.open_for(&name, at);
        result
    }

    /// Reads a value that a variable of this type can take.
    fn value_for(&mut self, holds: Type) -> Result<(), Skip> {
        let (found, at) = self.measured(Self::expression)?;
        self.check_assigned(holds, found, &at);
        Ok(())
    }

    /// `Next`, which can name the variable of each loop that it ends.
    fn next_statement(&mut self, at: &Range<usize>) -> Read {
        self.node(kinds::NEXT, |parser| {
            parser.bump();
            if parser.at_statement_end() {
                parser.close_for(None, at);
                return Ok(After::End);
            }
            loop {
                let from = parser.here().start;
                parser.node(kinds::VARIABLE, |parser| {
                    parser.plain_name("the name of a variable is missing")
                })?;
                let at = from..parser.last_end();
                let name = &parser.text[at.clone()];
                parser.close_for(Some(name), &at);
                if !parser.eat(kinds::COMMA) {
                    return Ok(After::End);
                }
            }
        })
    }

    /// `End` on its own ends the program. With another word it ends a block.
    fn end_statement(&mut self, at: &Range<usize>) -> Read {
        let whole = at.start..self.end_of(1);
        match self.peek_text(1) {
            _ if self.ends_at(1) => return self.marker(kinds::END, After::End),
            "If" => self.close_condition(false, &whole),
            "While" => self.close_condition(true, &whole),
            "Select" => self.close_select(&whole),
            "SetErr" => self.close_set_err(&whole),
            "SetInt" => self.close_set_int(&whole),
            "Statement" | "Function" => self.close_procedure(&whole),
            // These end the program too, and choose what is left on the stack.
            "noa7" | "d0" if !self.is_blitz_basic_2() => {
                self.node(kinds::END, |parser| {
                    parser.bump();
                    parser.bump();
                });
                return Ok(After::End);
            }
            _ => {
                self.bump();
                return Err(self.unexpected("End cannot be followed by this"));
            }
        }
        self.node(kinds::END_BLOCK, |parser| {
            parser.bump();
            parser.bump();
        });
        Ok(After::End)
    }

    fn on_statement(&mut self) -> Read {
        self.node(kinds::ON, |parser| {
            parser.bump();
            let (found, at) = parser.measured(Self::expression)?;
            if parser.is_blitz_basic_2() {
                parser.check_assigned(Type::Number, found, &at);
            }
            if !parser.at_word("Goto") && !parser.at_word("Gosub") {
                return Err(parser.unexpected("Goto or Gosub is missing"));
            }
            parser.bump();
            loop {
                parser.label_name()?;
                if !parser.eat(kinds::COMMA) {
                    return Ok(After::End);
                }
            }
        })
    }

    /// `Pop For` and the like, which make it safe to jump out of a block.
    fn pop_statement(&mut self, at: &Range<usize>) -> Read {
        match self.peek_text(1) {
            "For" => self.check_for(at),
            "Select" => self.check_select(at),
            "If" | "While" | "Repeat" | "Gosub" => {}
            _ => {
                self.bump();
                return Err(self.unexpected("Pop needs the name of a block"));
            }
        }
        self.node(kinds::POP, |parser| {
            parser.bump();
            parser.bump();
        });
        Ok(After::End)
    }

    /// Reads the name of a label that the program goes to.
    pub(super) fn label_name(&mut self) -> Result<(), Skip> {
        self.node(kinds::LABEL_NAME, |parser| {
            let start = parser.here().start;
            let is_local = parser.eat(kinds::APOSTROPHE);
            let from = parser.here();
            parser.label_word()?;
            let end = parser.last_end();
            let name = &parser.text[from.start..end];
            if is_local {
                parser.invalid(&(start..end), "only assembly can go to a local label");
            } else {
                parser.use_label(name, start..end);
            }
            Ok(())
        })
    }

    /// Reads the name of a label, or the number that a label can be in AmiBlitz 3.
    fn label_word(&mut self) -> Result<(), Skip> {
        if self.at(kinds::INTEGER) {
            self.not_in_blitz_basic_2("a label cannot be a number in Blitz Basic 2")?;
            self.bump();
            return Ok(());
        }
        self.plain_name("the name of a label is missing")
    }

    /// Reads the name of a local label after its apostrophe. It can start with a number in
    /// AmiBlitz 3, as in `'1` or `'32bit`.
    pub(super) fn local_name(&mut self) -> Result<(), Skip> {
        let is_number = self.at(kinds::INTEGER);
        self.label_word()?;
        if is_number && self.touches(kinds::IDENT) {
            self.bump();
        }
        Ok(())
    }

    /// Whether a label comes next. Its colon can be missing.
    pub(super) fn is_label(&self) -> bool {
        match self.peek(0) {
            Some(kinds::DOT) => true,
            Some(kinds::APOSTROPHE) => true,
            Some(kinds::INTEGER) => self.peek(1) == Some(kinds::COLON),
            Some(kinds::IDENT) if self.peek_text(0).ends_with('$') => false,
            Some(kinds::IDENT) => {
                let next = self.name_length();
                self.ends_at(next)
                    || self.peek(next) == Some(kinds::WORD) && self.priority(next).is_none()
            }
            _ => false,
        }
    }

    /// Reads a label: `here:`, `.here`, or `'here` for one that belongs to the last full
    /// label.
    pub(super) fn label(&mut self) -> Read {
        self.node(kinds::LABEL, |parser| {
            let start = parser.here().start;
            let mut from = None;
            if parser.eat(kinds::DOT) {
                // The programs that come with AmiBlitz 3 have labels such as `.@begin`.
                if parser.at(kinds::AT) && !parser.is_blitz_basic_2() {
                    from = Some(parser.here());
                    parser.bump();
                }
                if parser.ends_at(0) {
                    return Ok(After::Statement);
                }
            }
            let is_local = parser.eat(kinds::APOSTROPHE);
            let from = from.unwrap_or_else(|| parser.here());
            if is_local {
                parser.local_name()?;
            } else {
                parser.label_word()?;
            }
            let end = parser.last_end();
            let name = &parser.text[from.start..end];
            parser.define_label(name, is_local, &(start..end));
            let has_colon = parser.eat(kinds::COLON);
            let is_plain =
                parser.text[start..end].starts_with(|one: char| one.is_alphabetic() || one == '_');
            if !parser.is_blitz_basic_2() && is_plain && !has_colon && !parser.at_statement_end() {
                let message = "this label needs a colon without AmiBlitz 3's option for new syntax";
                parser.report(DiagnosticKind::Unknown, &(start..end), message);
            }
            if parser.is_blitz_basic_2() && !has_colon {
                return Ok(After::End);
            }
            Ok(After::Statement)
        })
    }

    /// Reads `Statement` or `Function`, which starts a procedure, or `Return` from one.
    fn procedure_statement(&mut self, word: &str, at: &Range<usize>) -> Read {
        let is_function = word == "Function";
        if self.is(1, kinds::WORD, "Return") {
            self.check_procedure(at);
            match (is_function, self.procedure()) {
                (true, Some(Procedure::Statement)) => {
                    self.invalid(at, "a Statement does not give a value");
                }
                (false, Some(Procedure::Function)) if !self.is_blitz_basic_2() => {
                    self.invalid(at, "a Function needs Function Return");
                }
                _ => {}
            }
            return self.node(kinds::PROCEDURE_RETURN, |parser| {
                parser.bump();
                parser.bump();
                if is_function {
                    let (found, at) = parser.measured(Self::expression)?;
                    parser.check_assigned(parser.gives(), found, &at);
                }
                Ok(After::End)
            });
        }
        let kind = if is_function {
            Procedure::Function
        } else {
            Procedure::Statement
        };
        self.open_procedure(kind, at);
        self.node(kinds::PROCEDURE, |parser| {
            parser.bump();
            let mut gives = Type::Unknown;
            if is_function && parser.eat(kinds::DOLLAR) {
                gives = Type::Text;
            } else if is_function && parser.at(kinds::DOT) {
                gives = parser.type_name()?;
            } else if is_function {
                gives = parser.holds_usual();
            }
            parser.set_gives(gives);
            if parser.peek_text(0) == "FAST" && !parser.is_blitz_basic_2() {
                parser.bump();
            }
            let name_at = parser.here();
            parser.plain_name("the name of the procedure is missing")?;
            let name_at = name_at.start..parser.last_end();
            let mut found = Signature {
                takes: Vec::new(),
                needed: 0,
                has_value: is_function,
                gives,
                optional: parser.in_a_choice(),
            };
            parser.node(kinds::PARAMETERS, |parser| parser.parameters(&mut found))?;
            let name = &parser.text[name_at.clone()];
            parser.define_procedure(name, found, &name_at);
            Ok(After::End)
        })
    }

    /// Reads `{a.w,@b.w}`. A call can leave out what comes after an `@`.
    fn parameters(&mut self, found: &mut Signature) -> Result<(), Skip> {
        self.expect(kinds::L_BRACE, "{ is missing")?;
        if self.eat(kinds::R_BRACE) {
            return Ok(());
        }
        let mut is_optional = false;
        loop {
            is_optional |= self.eat(kinds::AT);
            let at = self.here();
            let start = self.here().start;
            let takes = self.node(kinds::VARIABLE, Self::typed_name)?;
            let type_of = self.use_variable(start..self.last_end());
            let mut takes = self.holds(type_of.as_ref(), takes);
            // In both versions, a string can give its address to one of these.
            if takes == Type::Number && type_of.is_some_and(|one| one.is_long()) {
                takes = Type::Long;
            }
            if takes == Type::Record {
                self.invalid(
                    &(start..self.last_end()),
                    "a procedure takes a NEWTYPE by its address, as in *a.ship",
                );
            }
            found.takes.push(takes);
            // Blitz Basic 2.10 reads the `@`, but still needs the value.
            found.needed += usize::from(!is_optional || self.is_blitz_basic_2());
            if self.is_blitz_basic_2() && found.takes.len() == MOST_VALUES + 1 {
                self.invalid(
                    &at,
                    "a procedure cannot take more than 6 values in Blitz Basic 2",
                );
            }
            if !self.eat(kinds::COMMA) {
                return self.expect(kinds::R_BRACE, "a comma or } is missing");
            }
        }
    }

    /// `SHARED`, with the variables and arrays that a procedure uses from outside it.
    fn shared_statement(&mut self) -> Read {
        self.node(kinds::SHARED, |parser| {
            parser.bump();
            loop {
                let start = parser.checkpoint();
                let from = parser.here().start;
                parser.node(kinds::VARIABLE, Self::typed_name)?;
                if parser.at(kinds::L_PAREN) {
                    let name_at = from..parser.last_end();
                    parser.share_array(name_at);
                    parser.node_at(start, kinds::ARRAY_ITEM, |parser| {
                        parser.any_arguments(kinds::R_PAREN)
                    })?;
                } else {
                    parser.share_variable(from..parser.last_end());
                }
                if !parser.eat(kinds::COMMA) {
                    return Ok(After::End);
                }
            }
        })
    }

    /// Reads `Macro` to `End Macro`. What is between them can be only a part of a
    /// statement, so it stays as words.
    fn macro_definition(&mut self, at: &Range<usize>) -> Read {
        self.node(kinds::MACRO_DEFINITION, |parser| {
            let word = parser.peek_text(0);
            parser.bump();
            let can_be_a_word = !parser.is_blitz_basic_2();
            if !(parser.at(kinds::IDENT) || can_be_a_word && parser.at(kinds::WORD)) {
                parser.unexpected("the name of the macro is missing");
            } else if word == "Macro" {
                let name_at = parser.here();
                parser.define_macro(&parser.text[name_at.clone()], &name_at);
                parser.bump();
            }
            // A macro can hold another one.
            let mut open = 1_u32;
            while parser.peek(0).is_some() {
                if parser.at_word("End") && parser.is(1, kinds::WORD, word) {
                    parser.bump();
                    parser.bump();
                    open -= 1;
                    if open == 0 {
                        // Blitz Basic 2.10 ignores the rest of the line.
                        while parser.is_blitz_basic_2()
                            && !matches!(parser.peek(0), None | Some(SyntaxKind::NEWLINE))
                        {
                            parser.bump();
                        }
                        return Ok(After::Statement);
                    }
                    continue;
                }
                open += u32::from(parser.at_word(word));
                parser.bump();
            }
            parser.invalid(at, &format!("End {word} is missing"));
            Err(Skip)
        })
    }

    fn include_statement(&mut self, word: &str) -> Read {
        self.node(kinds::INCLUDE, |parser| {
            parser.bump();
            // `INCDIR` on its own goes back to the first folder.
            if parser.at_statement_end() && word == "INCDIR" {
                return Ok(After::End);
            }
            if parser.at_statement_end() {
                return Err(parser.unexpected("the name of a file is missing"));
            }
            if !parser.at(kinds::STRING) {
                // The name does not need its quotes.
                while !parser.at_separator() {
                    parser.bump();
                }
                return Ok(After::End);
            }
            parser.node(kinds::LITERAL, Self::bump);
            Ok(After::End)
        })
    }
}
