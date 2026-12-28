//! Reading expressions, as `calcloop` and `getelement2` do in AmiBlitz 3's compiler.

use std::ops::Range;

use lang198x_syntax::Checkpoint;

use super::{Parser, Skip, Type};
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

impl<'t> Parser<'t> {
    /// How soon the operator that is `skip` after the next token is worked out, from 1
    /// for the last. It is `None` for anything else.
    pub(super) fn priority(&self, skip: usize) -> Option<usize> {
        if !matches!(self.peek(skip), Some(kinds::OPERATOR | kinds::WORD)) {
            return None;
        }
        let text = self.peek_text(skip);
        let place = OPERATORS.iter().position(|group| group.contains(&text))?;
        Some(place + 1)
    }

    /// The next operator, and how soon it is worked out. It can have a space inside it, as
    /// in `a< =5`.
    fn operator(&self) -> Option<(&'t str, usize)> {
        let first = self.peek_text(0);
        if self.at(kinds::OPERATOR) && self.peek(1) == Some(kinds::OPERATOR) {
            let split = OPERATORS.iter().enumerate().find_map(|(place, group)| {
                let is_split =
                    |whole: &&&'static str| whole.strip_prefix(first) == Some(self.peek_text(1));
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
        self.constant = true;
        let result = self.expression();
        self.constant = false;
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
            if matches!(
                (left, right),
                (Type::Text, Type::Number) | (Type::Number, Type::Text)
            ) {
                self.invalid(right_at, TOGETHER);
                return Type::Unknown;
            }
            return match (left, right) {
                _ if priority == COMPARISONS => Type::Number,
                (Type::Unknown, other) | (other, _) => other,
            };
        }
        for (side, at) in [(left, left_at), (right, right_at)] {
            if side == Type::Text {
                self.invalid(at, ONLY_JOIN);
                return Type::Unknown;
            }
        }
        Type::Number
    }

    pub(super) fn operand(&mut self) -> Result<Type, Skip> {
        match self.peek(0) {
            Some(kinds::L_PAREN) if self.peek(1) == Some(kinds::DOT) => self.cast(),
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
                self.node(kinds::CONSTANT, Self::constant_name)?;
                Ok(Type::Number)
            }
            // `@#name` asks whether there is such a constant.
            Some(kinds::AT) if self.peek(1) == Some(kinds::HASH) => {
                self.node(kinds::CONSTANT, |parser| {
                    parser.bump();
                    parser.constant_name()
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
        if kind != Some(kinds::INTEGER) {
            self.only_constants()?;
        }
        if kind == Some(kinds::UNTERMINATED_STRING) {
            self.unexpected("the closing quote is missing");
        }
        if kind == Some(kinds::DECIMAL) && self.peek_text(0).ends_with('.') {
            return Err(self.unexpected("a digit is missing after the point"));
        }
        let gives = match kind {
            Some(kinds::STRING | kinds::UNTERMINATED_STRING) => Type::Text,
            _ => Type::Number,
        };
        let is_binary = self.peek_text(0).starts_with('%');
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
        });
        Ok(gives)
    }

    /// Reads a constant's name with its `#`.
    pub(super) fn constant_name(&mut self) -> Result<(), Skip> {
        self.expect(kinds::HASH, "# is missing")?;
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
        Ok(())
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
                self.variable().map(|found| found.holds)
            }
            _ => Err(self.unexpected("a value is missing")),
        }
    }

    fn unary(&mut self, value: fn(&mut Self) -> Result<Type, Skip>) -> Result<Type, Skip> {
        self.node(kinds::UNARY, |parser| {
            parser.bump();
            let (value, at) = parser.deeper(|parser| parser.measured(value))?;
            if value == Type::Text {
                parser.invalid(&at, "a number is needed here");
            }
            Ok(Type::Number)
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
                self.node(kinds::LITERAL, |parser| {
                    parser.bump();
                    parser.bump();
                });
                Ok(Type::Number)
            }
            Some(kinds::IDENT) if self.is_call() => self.call(true),
            Some(kinds::IDENT | kinds::BACKSLASH) => self.variable().map(|found| found.holds),
            _ => Err(self.unexpected("a value is missing")),
        }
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
                parser.variable()?;
                return Ok(Type::Number);
            }
            parser.type_name()?;
            if parser.eat(kinds::BACKSLASH) {
                parser.plain_name("the name of an item is missing")?;
            }
            Ok(Type::Number)
        })
    }

    /// Refuses the next token where only constants can be used.
    fn only_constants(&mut self) -> Result<(), Skip> {
        if self.constant && !self.at_statement_end() {
            return Err(self.unexpected("only numbers and constants can be used here"));
        }
        Ok(())
    }
}
