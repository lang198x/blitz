//! Reading expressions, as `calcloop` and `getelement2` do in AmiBlitz 3's compiler.

use std::ops::Range;

use lang198x_syntax::{Checkpoint, DiagnosticKind};

use super::{Constants, Parser, Skip, Type};
use crate::kinds;

/// The last of the built-in words that never give a value. AmiBlitz 3 refuses it, and
/// all before it, in an expression.
const LAST_WITHOUT_A_VALUE: u16 = 0x80B3;

/// The operators in groups, from those worked out last to those worked out first. The
/// operators of one group are worked out from left to right.
///
/// Source: `operators` in AmiBlitz 3's compiler. The order was confirmed in AmiBlitz
/// 3.15.0.
const OPERATORS: [&[&str]; 8] = [
    &["AND", "OR", "EOR"],
    &["=", "<>", "><", "<", "<=", ">", ">=", "=<", "=>"],
    &["+", "-"],
    &["*", "/"],
    &["&", "|", "MOD"],
    &["LSL", "ASL", "LSR", "ASR", "ROL", "ROR", "<<", ">>"],
    &["^"],
    &["BitTst", "BitSet", "BitClr", "BitChg"],
];
const COMPARISONS: usize = 2;

/// The operators that work on the bits of whole numbers. Neither version takes a number of
/// type `.f` for one.
const ON_BITS: [&str; 17] = [
    "AND", "OR", "EOR", "&", "|", "LSL", "ASL", "LSR", "ASR", "ROL", "ROR", "<<", ">>", "BitTst",
    "BitSet", "BitClr", "BitChg",
];
const WHOLE: &str = "this needs a whole number, and not one of type .f";

/// The operators that Blitz Basic 2.10 does not have. It works out the others in the same
/// order.
const ONLY_IN_AMIBLITZ: [&str; 4] = ["ROL", "ROR", "<<", ">>"];

impl<'t> Parser<'t> {
    /// How soon the operator that is `skip` after the next token is worked out, from 1
    /// for the last. It is `None` for anything else.
    pub(super) fn priority(&self, skip: usize) -> Option<usize> {
        if !matches!(self.peek(skip), Some(kinds::OPERATOR | kinds::WORD)) {
            return None;
        }
        let text = self.peek_text(skip);
        if self.is_blitz_basic_2() && ONLY_IN_AMIBLITZ.contains(&text) {
            return None;
        }
        let place = OPERATORS.iter().position(|group| group.contains(&text))?;
        Some(place + 1)
    }

    /// The next operator, and how soon it is worked out. It can have a space inside it, as
    /// in `a< =5`.
    fn operator(&self) -> Option<(&'t str, usize)> {
        let first = self.peek_text(0);
        if self.at(kinds::OPERATOR) && self.peek(1) == Some(kinds::OPERATOR) {
            let split = OPERATORS.iter().enumerate().find_map(|(place, group)| {
                let is_split = |whole: &&&'static str| {
                    whole.strip_prefix(first) == Some(self.peek_text(1))
                        && !(self.is_blitz_basic_2() && ONLY_IN_AMIBLITZ.contains(whole))
                };
                group.iter().find(is_split).map(|&whole| (whole, place + 1))
            });
            if split.is_some() {
                return split;
            }
        }
        self.priority(0).map(|priority| (first, priority))
    }

    /// Reads an expression, and says what it gives.
    pub(super) fn expression(&mut self) -> Result<Type, Skip> {
        self.above(0)
    }

    /// Reads an expression that can only use numbers and other constants.
    pub(super) fn constant_expression(&mut self) -> Result<(), Skip> {
        self.constants = Constants::Needed;
        let result = self.expression();
        self.constants = Constants::NotNeeded;
        result.map(|_| ())
    }

    /// Reads something, and says where it was.
    pub(super) fn measured<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, Skip>,
    ) -> Result<(T, Range<usize>), Skip> {
        let start = self.here().start;
        let found = read(self)?;
        Ok((found, start..self.last_end()))
    }

    /// The end of the last token that was read.
    pub(super) fn last_end(&self) -> usize {
        let last = self.next.checked_sub(1).and_then(|at| self.tokens.get(at));
        last.map_or(0, |token| token.range().end)
    }

    /// Reads a value, and the operators after it that are worked out before `lowest`.
    fn above(&mut self, lowest: usize) -> Result<Type, Skip> {
        self.deeper(|parser| {
            let start = parser.checkpoint();
            let left = parser.measured(Self::operand)?;
            parser.operators(start, left, lowest)
        })
    }

    /// Reads operators and their right sides, when `left` was read since `start`.
    pub(super) fn operators(
        &mut self,
        start: Checkpoint,
        (mut left, mut left_at): (Type, Range<usize>),
        lowest: usize,
    ) -> Result<Type, Skip> {
        while let Some((operator, priority)) = self.operator().filter(|found| found.1 > lowest) {
            let (right, right_at) = self.node_at(start, kinds::BINARY, |parser| {
                let is_split = parser.peek_text(0) != operator;
                parser.bump();
                if is_split {
                    parser.bump();
                }
                parser.measured(|parser| parser.above(priority))
            })?;
            left = self.combine(operator, priority, (left, &left_at), (right, &right_at));
            left_at.end = right_at.end;
        }
        Ok(left)
    }

    /// Checks the values on both sides of an operator, and says what it gives.
    fn combine(
        &mut self,
        operator: &str,
        priority: usize,
        (left, left_at): (Type, &Range<usize>),
        (right, right_at): (Type, &Range<usize>),
    ) -> Type {
        const TOGETHER: &str = "a string and a number cannot go together";
        const ONLY_JOIN: &str = "strings can only be joined with + or compared";
        if operator == "+" || priority == COMPARISONS {
            let is_mixed = |one: Type, other: Type| one == Type::Text && other.is_number();
            if is_mixed(left, right) || is_mixed(right, left) {
                self.invalid(right_at, TOGETHER);
                return Type::Unknown;
            }
            let pair = [left, right];
            if pair.contains(&Type::Text) && pair.contains(&Type::Assumed) {
                self.note_misfit(right_at.clone(), TOGETHER.to_owned(), false);
                return Type::Unknown;
            }
            return match (left, right) {
                _ if priority == COMPARISONS => Type::Truth,
                (Type::Record, _) => Type::Number,
                (left, right) if left.is_number() && right.is_number() => {
                    self.sum(left, right, right_at)
                }
                (Type::Unknown | Type::Assumed, other) | (other, _) => other,
            };
        }
        for (side, at) in [(left, left_at), (right, right_at)] {
            if side == Type::Text {
                self.invalid(at, ONLY_JOIN);
                return Type::Unknown;
            }
        }
        if !ON_BITS.contains(&operator) {
            return self.sum(left, right, right_at);
        }
        if left == Type::Truth || right == Type::Truth {
            // `If a.f AND a<2` works.
            return Type::Number;
        }
        // Blitz Basic 2 sometimes makes a written number whole. That depends on what the
        // value is for, so it is not checked.
        let can_be_whole = self.is_blitz_basic_2() && self.is_written(left_at);
        if can_be_whole && (left == Type::Fraction || self.is_written(right_at)) {
            return Type::Number;
        }
        if left == Type::Fraction {
            self.invalid(left_at, WHOLE);
        } else if right == Type::Fraction {
            self.invalid(right_at, WHOLE);
        }
        Type::Number
    }

    /// What the sum of two numbers is. One that is written after an operator takes the type of
    /// the value before it.
    fn sum(&self, left: Type, right: Type, right_at: &Range<usize>) -> Type {
        if self.is_written(right_at) {
            left.with(Type::Number)
        } else {
            left.with(right)
        }
    }

    /// Whether a value is a number that is written in the program.
    fn is_written(&self, at: &Range<usize>) -> bool {
        self.text[at.clone()].starts_with(|one: char| one.is_ascii_digit() || one == '.')
    }

    pub(super) fn operand(&mut self) -> Result<Type, Skip> {
        match self.peek(0) {
            _ if self.is_a_split_number() => self.literal(),
            Some(kinds::L_PAREN) if self.constants == Constants::Assembly => {
                Err(self.unexpected("a value in assembly cannot have brackets"))
            }
            Some(kinds::IDENT) if self.is_place_of_a_variable() => self.place_of_a_variable(),
            Some(kinds::IDENT) if self.is_in_assembly() && self.peek_text(0) == "SizeOf" => {
                Err(self.unexpected("AmiBlitz 3 does not see the word SizeOf just after a #"))
            }
            Some(kinds::APOSTROPHE | kinds::IDENT) if self.is_in_assembly() => {
                self.name_in_assembly()?;
                Ok(Type::Number)
            }
            Some(kinds::L_PAREN) if self.peek(1) == Some(kinds::DOT) => {
                self.not_in_blitz_basic_2("Blitz Basic 2 cannot change the type of a value")?;
                self.cast()
            }
            Some(kinds::L_PAREN | kinds::L_BRACE) => self.node(kinds::PAREN, |parser| {
                parser.bump();
                let inside = parser.expression()?;
                // AmiBlitz 3 lets either bracket close the other.
                if !parser.at(kinds::R_BRACE) {
                    parser.expect(kinds::R_PAREN, "a closing bracket is missing")?;
                } else {
                    parser.bump();
                }
                Ok(inside)
            }),
            Some(kinds::INTEGER | kinds::DECIMAL | kinds::STRING | kinds::UNTERMINATED_STRING) => {
                self.literal()
            }
            Some(kinds::HASH) => {
                let (name, at) = self.node(kinds::CONSTANT, |parser| {
                    parser.measured(Self::constant_name)
                })?;
                self.use_constant(name, &at);
                Ok(Type::Number)
            }
            // `@#name` asks whether there is such a constant.
            Some(kinds::AT) if self.peek(1) == Some(kinds::HASH) => {
                self.not_in_blitz_basic_2("Blitz Basic 2 cannot ask for a constant like this")?;
                self.node(kinds::CONSTANT, |parser| {
                    parser.bump();
                    parser.constant_name().map(|_| ())
                })?;
                Ok(Type::Number)
            }
            Some(kinds::OPERATOR) => self.sign(),
            Some(kinds::WORD) => self.word(),
            _ => {
                self.only_constants()?;
                self.name_or_address()
            }
        }
    }

    /// Reads `(.type)` and its value. AmiBlitz 3 does not take another `(` there.
    fn cast(&mut self) -> Result<Type, Skip> {
        self.node(kinds::CAST, |parser| {
            parser.bump();
            let gives = parser.type_name()?;
            parser.expect(kinds::R_PAREN, "a closing bracket is missing")?;
            if parser.at(kinds::L_PAREN) {
                return Err(parser.unexpected("a type cannot be followed by ("));
            }
            parser.deeper(Self::operand)?;
            Ok(gives)
        })
    }

    fn literal(&mut self) -> Result<Type, Skip> {
        let kind = self.peek(0);
        let is_known = match kind {
            Some(kinds::STRING) => self.is_in_assembly(),
            Some(kinds::DECIMAL) => self.constants == Constants::Data { has_point: true },
            _ => kind == Some(kinds::INTEGER),
        };
        if !is_known {
            self.only_constants()?;
        }
        if kind == Some(kinds::UNTERMINATED_STRING) {
            self.unexpected("the closing quote is missing");
        }
        let ends_with_a_point = kind == Some(kinds::DECIMAL) && self.peek_text(0).ends_with('.');
        let has_more = self.is_blitz_basic_2() && self.peek(1) == Some(kinds::INTEGER);
        if ends_with_a_point && !has_more {
            return Err(self.unexpected("a digit is missing after the point"));
        }
        if self.is_too_big(false) {
            self.unexpected("this number is too big");
        } else if self.is_too_big(true) {
            let here = self.here();
            let message = "this number is too big without AmiBlitz 3's option for the FPU";
            self.report(DiagnosticKind::Unknown, &here, message);
        }
        let gives = match kind {
            // The assembler takes a string for the number that its letters make.
            Some(kinds::STRING) if self.is_in_assembly() => Type::Number,
            Some(kinds::STRING | kinds::UNTERMINATED_STRING) => Type::Text,
            Some(kinds::DECIMAL) => Type::Fraction,
            _ => Type::Number,
        };
        let is_binary = self.peek_text(0).starts_with('%');
        let is_hexadecimal = self.peek_text(0).starts_with('$');
        self.node(kinds::LITERAL, |parser| {
            parser.bump();
            // Blitz ignores spaces inside a number, so `1 000` is a thousand.
            let goes_on = |text: &str| {
                let last = if is_binary { '1' } else { '9' };
                text.chars().all(|digit| ('0'..=last).contains(&digit))
            };
            while kind == Some(kinds::INTEGER) && goes_on(parser.peek_text(0)) {
                if !parser.eat(kinds::INTEGER) {
                    break;
                }
            }
            if kind == Some(kinds::INTEGER) && parser.peek_text(0).starts_with('.') {
                parser.eat(kinds::DECIMAL);
            }
            if parser.is_blitz_basic_2() {
                parser.rest_of_a_number(is_hexadecimal);
            }
        });
        Ok(gives)
    }

    /// Reads what is left of a number that has spaces in it, which Blitz Basic 2 ignores
    /// anywhere: `$ff ff`, `1 . 5` or `1e 3`.
    fn rest_of_a_number(&mut self, is_hexadecimal: bool) {
        let is_part =
            |text: &str| !text.is_empty() && text.bytes().all(|digit| digit.is_ascii_hexdigit());
        if is_hexadecimal {
            while matches!(self.peek(0), Some(kinds::INTEGER | kinds::IDENT))
                && is_part(self.peek_text(0))
            {
                self.bump();
            }
            return;
        }
        for (kind, text) in [(kinds::DOT, "."), (kinds::IDENT, "e")] {
            if self.is(0, kind, text) && self.peek(1) == Some(kinds::INTEGER) {
                self.bump();
            }
            self.eat(kinds::INTEGER);
        }
    }

    /// Whether a `$` or a `%` comes next with a space between it and its digits.
    fn is_a_split_number(&self) -> bool {
        self.is_blitz_basic_2()
            && match self.peek(0) {
                Some(kinds::DOLLAR) => {
                    matches!(self.peek(1), Some(kinds::INTEGER | kinds::IDENT))
                        && self
                            .peek_text(1)
                            .bytes()
                            .all(|digit| digit.is_ascii_hexdigit())
                }
                _ => {
                    self.peek_text(0) == "%"
                        && self.peek(1) == Some(kinds::INTEGER)
                        && self
                            .peek_text(1)
                            .bytes()
                            .all(|digit| matches!(digit, b'0' | b'1'))
                }
            }
    }

    /// Reads a constant's name with its `#`, and gives the name without it.
    pub(super) fn constant_name(&mut self) -> Result<&'t str, Skip> {
        self.expect(kinds::HASH, "# is missing")?;
        let start = self.here().start;
        if self.is_blitz_basic_2() {
            self.plain_name("the name of a constant is missing")?;
            return Ok(&self.text[start..self.last_end()]);
        }
        // `#@name` gives the constant the next free number.
        self.eat(kinds::AT);
        // The name can start with a digit, as no other name can.
        let starts_with_a_digit = matches!(self.peek(0), Some(kinds::INTEGER | kinds::DECIMAL));
        if starts_with_a_digit {
            self.bump();
        }
        if !starts_with_a_digit || self.touches(kinds::IDENT) {
            self.plain_name("the name of a constant is missing")?;
        }
        // It can also end with a `#`.
        if self.touches(kinds::HASH) {
            self.bump();
        }
        Ok(self.text[start..self.last_end()].trim_start_matches('@'))
    }

    /// Reads what an operator can be when no value comes before it.
    fn sign(&mut self) -> Result<Type, Skip> {
        match self.peek_text(0) {
            // This belongs to the next value alone, so `-2^2` is 4.
            "-" => self.unary(Self::operand),
            "&" => {
                self.only_constants()?;
                self.node(kinds::ADDRESS_OF, |parser| {
                    parser.bump();
                    parser.variable()
                })?;
                Ok(Type::Number)
            }
            "*" => {
                self.only_constants()?;
                self.value_of_a_variable()
            }
            _ => Err(self.unexpected("a value is missing")),
        }
    }

    fn unary(&mut self, value: fn(&mut Self) -> Result<Type, Skip>) -> Result<Type, Skip> {
        self.node(kinds::UNARY, |parser| {
            let is_not = parser.peek_text(0) == "NOT";
            parser.bump();
            let (value, at) = parser.deeper(|parser| parser.measured(value))?;
            if value == Type::Text {
                parser.invalid(&at, "a number is needed here");
            } else if is_not && value == Type::Fraction {
                parser.invalid(&at, WHOLE);
            }
            Ok(if is_not {
                Type::Number
            } else {
                value.with(Type::Number)
            })
        })
    }

    fn name_or_address(&mut self) -> Result<Type, Skip> {
        match self.peek(0) {
            Some(kinds::QUESTION) => self.node(kinds::LABEL_ADDRESS, |parser| {
                parser.bump();
                parser.label_name()?;
                Ok(Type::Number)
            }),
            Some(kinds::AT) if self.peek(1) == Some(kinds::STRING) => {
                self.not_in_blitz_basic_2("Blitz Basic 2 cannot turn a string into a number")?;
                self.node(kinds::LITERAL, |parser| {
                    parser.bump();
                    parser.bump();
                });
                Ok(Type::Number)
            }
            Some(kinds::IDENT) if self.peek_text(0).starts_with('_') && self.is_blitz_basic_2() => {
                Err(self.unexpected("a value cannot start with _ in Blitz Basic 2"))
            }
            Some(kinds::IDENT) if self.is_call() => self.call(true),
            Some(kinds::IDENT | kinds::BACKSLASH) => self.value_of_a_variable(),
            _ => Err(self.unexpected("a value is missing")),
        }
    }

    fn value_of_a_variable(&mut self) -> Result<Type, Skip> {
        let found = self.variable_or_command()?;
        if let Some(missing) = found.missing {
            self.note_missing(missing);
        }
        Ok(found.holds)
    }

    /// Reads a value that starts with one of Blitz's words.
    fn word(&mut self) -> Result<Type, Skip> {
        match self.peek_text(0) {
            // This takes everything that is left, so `NOT a AND b` is `NOT (a AND b)`.
            "NOT" => return self.unary(Self::expression),
            "SizeOf" => return self.size_of(),
            "On" | "Off" => {
                self.node(kinds::FUNCTION, Self::bump);
                return Ok(Type::Number);
            }
            _ => {}
        }
        let word = self.tokens.get(self.ahead(0)).and_then(crate::Token::word);
        if word.is_none_or(|word| word.number() <= LAST_WITHOUT_A_VALUE) {
            return Err(self.unexpected("this word does not give a value"));
        }
        self.only_constants()?;
        match self.next_command() {
            Some(command) if !command.word().is_built_in() => self.function(command),
            _ => self.own_function(),
        }
    }

    /// Reads one of the compiler's own functions.
    fn own_function(&mut self) -> Result<Type, Skip> {
        let word = self.peek_text(0);
        if !matches!(word, "Addr" | "Maximum" | "Used" | "Pi") {
            return Err(self.unexpected("this word does not give a value"));
        }
        self.node(kinds::FUNCTION, |parser| {
            parser.bump();
            if word != "Pi" {
                parser.object()?;
            }
            if word == "Addr" {
                if !parser.at(kinds::L_PAREN) {
                    return Err(parser.unexpected("( is missing"));
                }
                parser.arguments(kinds::R_PAREN)?;
            }
            Ok(Type::Number)
        })
    }

    fn size_of(&mut self) -> Result<Type, Skip> {
        self.node(kinds::SIZE_OF, |parser| {
            parser.bump();
            if !parser.at(kinds::DOT) {
                parser.check_known();
                let after = parser.peek(parser.name_length());
                let has_type = parser.at(kinds::IDENT) && after == Some(kinds::DOT);
                let has_more = parser.at(kinds::IDENT)
                    && matches!(after, Some(kinds::L_PAREN | kinds::BACKSLASH));
                let ((), at) = parser.measured(|parser| parser.variable().map(|_| ()))?;
                if has_type {
                    parser.invalid(&at, "SizeOf takes a variable without its type");
                } else if has_more {
                    parser.invalid(&at, "SizeOf takes only a whole variable");
                }
                return Ok(Type::Number);
            }
            let (_, name) = parser.new_type_name()?;
            parser.check_type(name.clone(), false);
            if parser.eat(kinds::BACKSLASH) {
                let start = parser.here().start;
                parser.plain_name("the name of an item is missing")?;
                parser.use_item_of(&name, start..parser.last_end());
            }
            Ok(Type::Number)
        })
    }

    /// Whether a value of the assembler is being read.
    pub(super) const fn is_in_assembly(&self) -> bool {
        matches!(self.constants, Constants::Assembly | Constants::Data { .. })
    }

    /// Refuses the next token where only constants can be used.
    fn only_constants(&mut self) -> Result<(), Skip> {
        let message = match self.constants {
            Constants::NotNeeded => return Ok(()),
            Constants::Needed => "only numbers and constants can be used here",
            Constants::Assembly | Constants::Data { .. } => {
                "only numbers, constants and labels can be used here"
            }
        };
        if self.at_statement_end() {
            return Ok(());
        }
        Err(self.unexpected(message))
    }
}
