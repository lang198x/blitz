//! Reading commands and functions, as `statement_`, `dolibtoke` and `fetchlibps` do in
//! AmiBlitz 3's compiler.

use std::ops::Range;

use lang198x_syntax::{DiagnosticKind, SyntaxKind};

use super::statement::WHOLE_NEWTYPE;
use super::structure::After;
use super::{Parser, Skip, Type};
use crate::commands::{Command, ValueType};
use crate::kinds;

/// A value that a command was given.
struct Given {
    holds: Type,
    at: Range<usize>,
    /// Whether it is an array or a list with empty brackets, such as `a()`.
    is_array: bool,
    /// Whether it starts as a variable does. A constant can be one here.
    can_be_a_variable: bool,
}

impl Parser<'_> {
    /// What is known of the word that comes next.
    pub(super) fn next_command(&self) -> Option<Command> {
        let word = self.tokens.get(self.ahead(0))?.word()?;
        self.profile.command_of(word)
    }

    /// Reads a statement that is a command of a library.
    pub(super) fn command(&mut self, command: Command) -> Result<After, Skip> {
        if !command.is_statement() {
            return Err(self.unexpected(if command.is_function() {
                "this gives a value, so it cannot be a statement"
            } else {
                "this cannot be a statement"
            }));
        }
        self.node(kinds::COMMAND, |parser| {
            let at = parser.here();
            parser.bump();
            let chosen = parser.chosen_type(command)?;
            let mut given = Vec::new();
            if !parser.at_statement_end() {
                loop {
                    given.push(parser.given()?);
                    if !parser.eat(kinds::COMMA) {
                        break;
                    }
                }
            }
            if parser.at_statement_end() {
                parser.check_values(command, chosen, &given, &at);
            }
            Ok(After::End)
        })
    }

    /// Reads a function that a library gives, and says what it gives.
    pub(super) fn function(&mut self, command: Command) -> Result<Type, Skip> {
        if !command.is_function() {
            return Err(self.unexpected("this does not give a value"));
        }
        self.node(kinds::FUNCTION, |parser| {
            let at = parser.here();
            parser.bump();
            let chosen = parser.chosen_type(command)?;
            let takes_values = command.forms().iter().any(|form| !form.accepts(0));
            if command.is_system_call() && !takes_values {
                // `Output_()` is the same as `Output_`, but only where a value is needed.
                if parser.at(kinds::L_PAREN) && parser.peek(1) == Some(kinds::R_PAREN) {
                    parser.any_arguments(kinds::R_PAREN)?;
                }
            } else if takes_values && parser.at(kinds::L_PAREN) {
                let mut given = Vec::new();
                parser.node(kinds::ARGUMENTS, |parser| {
                    parser.bump();
                    loop {
                        given.push(parser.given()?);
                        if !parser.eat(kinds::COMMA) {
                            let message = "a comma or the closing bracket is missing";
                            return parser.expect(kinds::R_PAREN, message);
                        }
                    }
                })?;
                parser.check_values(command, chosen, &given, &at);
            } else if command.form(0).is_none() {
                parser.invalid(&at, "this function needs its values in brackets");
            }
            Ok(match command.gives() {
                Some(ValueType::Text) => Type::Text,
                Some(ValueType::Chosen) => chosen,
                Some(ValueType::Any) | None => Type::Unknown,
                Some(ValueType::Float) => Type::Fraction,
                Some(_) => Type::Number,
            })
        })
    }

    /// Reads the type that touches the name of a command such as `Peek`.
    fn chosen_type(&mut self, command: Command) -> Result<Type, Skip> {
        let has_dollar = self.touches(kinds::DOLLAR);
        if !has_dollar && !self.touches(kinds::DOT) {
            return Ok(Type::Unknown);
        }
        if !command.takes_a_type() {
            return Err(self.unexpected("this command does not take a type"));
        }
        if has_dollar {
            self.node(kinds::TYPE_NAME, Self::bump);
            return Ok(Type::Text);
        }
        self.type_name()
    }

    fn given(&mut self) -> Result<Given, Skip> {
        let from = self.next;
        let can_be_a_variable = !matches!(
            self.peek(0),
            Some(kinds::INTEGER | kinds::DECIMAL | kinds::STRING | kinds::L_PAREN)
        );
        let (holds, at) = self.measured(Self::expression)?;
        let read = from..self.next;
        let mut last = read.rev().filter(|&at| !self.ignored[at]);
        let ends = [last.next(), last.next()].map(|at| at.map(|at| self.tokens[at].kind()));
        Ok(Given {
            holds,
            at,
            can_be_a_variable,
            is_array: ends == [Some(kinds::R_PAREN), Some(kinds::L_PAREN)],
        })
    }

    /// Checks how many values a command has, and the type of each.
    fn check_values(&mut self, command: Command, chosen: Type, given: &[Given], at: &Range<usize>) {
        let Some(form) = command.form(given.len()) else {
            let message = match given.len() {
                0 => "this command needs values".to_owned(),
                1 => "this command does not take 1 value".to_owned(),
                count => format!("this command does not take {count} values"),
            };
            return self.invalid(at, &message);
        };
        for (place, one) in given.iter().enumerate() {
            let Some(value) = form.value(place, given.len()) else {
                continue;
            };
            if value.is_variable() && !one.can_be_a_variable {
                self.invalid(&one.at, "a variable is needed here");
                continue;
            }
            if value.is_array() {
                if !one.is_array {
                    self.invalid(&one.at, "an array with empty brackets is needed here");
                } else if one.holds == Type::Record && command.word().name() == "Sort" {
                    self.invalid(&one.at, "an array of a NEWTYPE cannot be sorted");
                }
                continue;
            }
            match value.value_type() {
                ValueType::Text => self.check_assigned(Type::Text, one.holds, &one.at),
                ValueType::Chosen if chosen == Type::Text => {
                    self.check_assigned(Type::Text, one.holds, &one.at);
                }
                // A string gives its address where a long is needed.
                ValueType::Byte | ValueType::Word | ValueType::Quick | ValueType::Float => {
                    self.check_assigned(Type::Number, one.holds, &one.at);
                }
                _ => {}
            }
        }
    }

    /// Reads one of the compiler's own commands, or gives `None` for any other word.
    pub(super) fn built_in(&mut self, word: &str) -> Option<Result<(), Skip>> {
        let read: fn(&mut Self) -> Result<(), Skip> = match word {
            "AMIGA" | "BLITZ" | "QAMIGA" | "WBStartup" | "NoCli" | "CloseEd" | "RunErrsOn"
            | "RunErrsOff" | "LastRunErrsMode" | "MouseWait" | "ClrErr" | "ErrFail" => {
                |_: &mut Self| Ok(())
            }
            "USELASTPATH" => |parser: &mut Self| {
                parser.use_other_paths();
                Ok(())
            },
            "VWait" => |parser: &mut Self| {
                if parser.at_statement_end() {
                    return Ok(());
                }
                parser.number()
            },
            // These two read one letter or digit, and AmiBlitz 3 takes anything there.
            "SYNTAX" | "Stop" => |parser: &mut Self| {
                if !parser.is_blitz_basic_2()
                    && !parser.at_statement_end()
                    && parser.peek_text(0).len() == 1
                {
                    parser.bump();
                }
                Ok(())
            },
            "ClrInt" | "OPTIMIZE" => Self::constant_expression,
            "USEPATH" => Self::path,
            "USEPATH2" => |parser: &mut Self| {
                parser.use_other_paths();
                parser.path()
            },
            "Free" | "Use" => |parser: &mut Self| {
                parser.object()?;
                parser.number()
            },
            "MaxLen" => |parser: &mut Self| {
                let (target, at) = parser.measured(Self::variable)?;
                parser.check_assigned(Type::Text, target.holds, &at);
                if !parser.at_operator("=") {
                    return Err(parser.unexpected("= is missing"));
                }
                parser.bump();
                if parser.is_blitz_basic_2() {
                    // Version 2.10 takes a string here too.
                    return parser.expression().map(|_| ());
                }
                parser.number()
            },
            "Exchange" => |parser: &mut Self| {
                let first = parser.variable()?;
                parser.expect(kinds::COMMA, "a comma is missing")?;
                let (second, at) = parser.measured(Self::variable)?;
                parser.check_exchange(&first, &second, at);
                Ok(())
            },
            "Read" => |parser: &mut Self| {
                loop {
                    let (target, at) = parser.measured(Self::variable)?;
                    if target.holds == Type::Record {
                        parser.invalid(&at, WHOLE_NEWTYPE);
                    }
                    if !parser.eat(kinds::COMMA) {
                        return Ok(());
                    }
                }
            },
            "Data" => Self::data,
            // Only the debugger can use this.
            "Cont" => {
                |parser: &mut Self| Err(parser.unexpected("Cont cannot be used in a program"))
            }
            _ => return None,
        };
        Some(self.node(kinds::COMMAND, |parser| {
            if word != "Cont" {
                parser.bump();
            }
            read(parser)
        }))
    }

    /// Reads a value that must be a number.
    fn number(&mut self) -> Result<(), Skip> {
        let (found, at) = self.measured(Self::expression)?;
        self.check_assigned(Type::Number, found, &at);
        Ok(())
    }

    /// Reads the name of a kind of numbered object, such as `Bank`.
    pub(super) fn object(&mut self) -> Result<(), Skip> {
        if self.next_command().is_some_and(Command::is_object) {
            self.bump();
            return Ok(());
        }
        if self.at(kinds::IDENT) {
            let here = self.here();
            let message = format!("{} is not a kind of object that we know", self.peek_text(0));
            self.report(DiagnosticKind::Unknown, &here, message);
            return Err(Skip);
        }
        Err(self.unexpected("the name of a kind of object is missing"))
    }

    /// Reads the strings of `Data$` in Blitz Basic 2. One without quotes goes on to the next
    /// comma, whatever is in it, so it can hold a colon.
    fn text_data(&mut self) -> Result<(), Skip> {
        loop {
            if self.at(kinds::STRING) || self.at(kinds::UNTERMINATED_STRING) {
                self.operand()?;
            } else {
                self.node(kinds::LITERAL, |parser| {
                    while !matches!(
                        parser.peek(0),
                        None | Some(SyntaxKind::NEWLINE | kinds::COMMA)
                    ) {
                        parser.bump();
                    }
                });
            }
            if !self.eat(kinds::COMMA) {
                return Ok(());
            }
        }
    }

    /// Reads the type and the values of `Data`. Each value is on its own, not a sum.
    fn data(&mut self) -> Result<(), Skip> {
        let letter = self.touches(kinds::DOT).then(|| self.peek_text(1));
        let most = match letter {
            Some("b") => 0xFF,
            Some("w") => 0xFFFF,
            None => 0x7FFF,
            Some(_) => i64::MAX,
        };
        // Only Blitz Basic 2 makes a byte whole.
        let needs_whole =
            matches!(letter, Some("w" | "l")) || letter == Some("b") && !self.is_blitz_basic_2();
        let holds = if self.touches(kinds::DOLLAR) {
            self.node(kinds::TYPE_NAME, Self::bump);
            Type::Text
        } else if self.touches(kinds::DOT) {
            self.type_name()?
        } else {
            Type::Number
        };
        if self.is_blitz_basic_2() && holds == Type::Text {
            return self.text_data();
        }
        loop {
            if matches!(self.peek(0), Some(kinds::L_PAREN | kinds::QUESTION))
                || self.at_operator("&")
            {
                return Err(self.unexpected("Data takes only numbers, constants and strings"));
            }
            if self.at(kinds::HASH) {
                self.not_in_blitz_basic_2("Data cannot use constants in Blitz Basic 2")?;
            }
            let from = self.next;
            let (found, at) = self.measured(Self::operand)?;
            // A number that is too far below 0 is not refused.
            let is_too_big = self
                .number_in(from..self.next)
                .is_some_and(|value| value > most);
            let is_too_big = is_too_big
                || letter.is_none()
                    && self.text[at.clone()]
                        .parse()
                        .is_ok_and(|value: f64| value >= 32_768.0);
            if is_too_big {
                self.invalid(&at, "this number is too big for its type");
            } else if needs_whole && found == Type::Fraction {
                self.invalid(&at, "this needs a whole number");
            }
            // AmiBlitz 3 takes any text as a string here.
            if holds.is_number() {
                self.check_assigned(holds, found, &at);
            }
            if !self.eat(kinds::COMMA) {
                return Ok(());
            }
        }
    }
}
