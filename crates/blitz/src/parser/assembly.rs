//! Reading assembly, as `assemble_it` and `get_ea` do in AmiBlitz 3's compiler.
//!
//! Each statement is one instruction, and every rule was tried in both originals. A name in
//! a value is a label or a constant without its `#`, and never a variable.

use std::ops::Range;

use super::structure::{After, Read};
use super::{Constants, Parser, Skip, Type};
use crate::instructions::{Instruction, Mode, Refusal, Size, Value};
use crate::kinds;

/// An operand that was read.
struct Operand {
    mode: Mode,
    /// Its value, if that is one number.
    value: Option<i64>,
    at: Range<usize>,
}

impl Parser<'_> {
    /// Reads a statement that starts with a word of the assembler, or gives `None` for any
    /// other word.
    pub(super) fn assembly(&mut self, word: &str) -> Option<Read> {
        if let Some(instruction) = Instruction::find(word, self.is_blitz_basic_2()) {
            return Some(self.instruction(instruction));
        }
        let read: fn(&mut Self) -> Result<(), Skip> = match word {
            "Dc" => Self::data_in_memory,
            "Ds" => |parser: &mut Self| {
                parser.data_size()?;
                parser.constant_expression()
            },
            "Dcb" => |parser: &mut Self| {
                parser.data_size()?;
                parser.constant_expression()?;
                parser.expect(kinds::COMMA, "a comma is missing")?;
                parser.constant_expression()
            },
            "Even" | "Even4" | "Even8" => |_: &mut Self| Ok(()),
            // AmiBlitz 3 has these in place of `TAS` and `MOVEP`. They start a part of the
            // program that goes to memory of its own.
            "BSS" | "Chip" => |_: &mut Self| Ok(()),
            "GetReg" => {
                return Some(self.register_statement(Self::value_for_a_register));
            }
            "PutReg" => {
                return Some(self.register_statement(|parser| parser.variable().map(|_| ())));
            }
            "SysJsr" => return Some(self.library_call(Self::system_routine)),
            "ALibJsr" | "BLibJsr" | "TokeJsr" => {
                return Some(self.library_call(Self::library_routine));
            }
            _ => return None,
        };
        Some(self.node(kinds::ASSEMBLY_DATA, |parser| {
            parser.bump();
            read(parser)?;
            Ok(After::End)
        }))
    }

    fn instruction(&mut self, instruction: &'static Instruction) -> Read {
        self.node(kinds::INSTRUCTION, |parser| {
            let at = parser.here();
            parser.bump();
            let size = parser.instruction_size()?;
            let mut operands = Vec::new();
            if !parser.at_statement_end() {
                operands.push(parser.operand_of_assembly()?);
                if parser.eat(kinds::COMMA) {
                    operands.push(parser.operand_of_assembly()?);
                }
            }
            if parser.at_statement_end() {
                parser.check_instruction(instruction, size, &operands, &at);
            }
            Ok(After::End)
        })
    }

    fn check_instruction(
        &mut self,
        instruction: &'static Instruction,
        size: Option<(Size, Range<usize>)>,
        operands: &[Operand],
        at: &Range<usize>,
    ) {
        let [first, second] = [0, 1].map(|place| operands.get(place).map(|one| one.mode));
        let (size, size_at) = size.unzip();
        match instruction.check(size, first, second, self.is_blitz_basic_2()) {
            Ok(()) => {}
            Err(Refusal::Size) => {
                let at = size_at.unwrap_or_else(|| at.clone());
                self.invalid(&at, "this instruction does not take this size");
            }
            Err(Refusal::Operands) => {
                let end = operands.last().map_or(at.end, |last| last.at.end);
                self.invalid(
                    &(at.start..end),
                    "this instruction does not take these operands",
                );
            }
        }
        for operand in operands {
            let Some(value) = operand.value else {
                continue;
            };
            if instruction.is_near() && operand.mode == Mode::Absolute {
                self.invalid(&operand.at, "this instruction needs a label");
                continue;
            }
            let (range, message) = match (operand.mode, instruction.value()) {
                (Mode::Immediate, Value::Count) => (1..=8, "this must be from 1 to 8"),
                (Mode::Immediate, Value::Byte) => (-128..=127, "this must be from -128 to 127"),
                (Mode::Immediate | Mode::Absolute, Value::Trap) => {
                    (0..=15, "this must be from 0 to 15")
                }
                (Mode::Offset, _) => (-32_768..=32_767, "this must be from -32768 to 32767"),
                (Mode::Index, _) => (-128..=127, "this must be from -128 to 127"),
                _ => continue,
            };
            if !range.contains(&value) {
                self.invalid(&operand.at, message);
            }
        }
    }

    /// Reads the size of an instruction, such as `.w`. It can have spaces around its dot.
    fn instruction_size(&mut self) -> Result<Option<(Size, Range<usize>)>, Skip> {
        if !self.at(kinds::DOT) {
            return Ok(None);
        }
        let ((), at) = self.measured(|parser| parser.size_name("bwls"))?;
        let letter = self.text[at.clone()].chars().next_back();
        let size = match letter.map(|letter| letter.to_ascii_lowercase()) {
            Some('b') => Size::Byte,
            // In AmiBlitz 3, `.s` is the same as `.b`.
            Some('s') if !self.is_blitz_basic_2() => Size::Byte,
            Some('w') => Size::Word,
            Some('l') => Size::Long,
            _ => {
                self.invalid(&at, "Blitz Basic 2 does not have this size");
                return Err(Skip);
            }
        };
        Ok(Some((size, at)))
    }

    /// Reads the size of `Dc`, `Ds` or `Dcb`, if there is one, and says what its letter is.
    fn data_size(&mut self) -> Result<char, Skip> {
        if !self.at(kinds::DOT) {
            return Ok('w');
        }
        let letters = if self.is_blitz_basic_2() {
            // Here the letter must be a small one.
            if self
                .peek_text(1)
                .starts_with(|one: char| one.is_ascii_uppercase())
            {
                return Err(self.unexpected("this size needs a small letter in Blitz Basic 2"));
            }
            "bwl"
        } else {
            "bwlsd"
        };
        let ((), at) = self.measured(|parser| parser.size_name(letters))?;
        let letter = self.text[at].chars().next_back().unwrap_or('w');
        Ok(letter.to_ascii_lowercase())
    }

    /// Reads a dot and one of these letters.
    fn size_name(&mut self, letters: &str) -> Result<(), Skip> {
        self.node(kinds::SIZE, |parser| {
            parser.bump();
            let name = parser.peek_text(0).to_ascii_lowercase();
            if name.len() != 1 || !letters.contains(&name) {
                return Err(parser.unexpected("this is not a size"));
            }
            parser.bump();
            Ok(())
        })
    }

    /// Reads the values of `Dc`.
    fn data_in_memory(&mut self) -> Result<(), Skip> {
        let size = self.data_size()?;
        loop {
            if size == 'b' && self.at(kinds::STRING) {
                self.node(kinds::LITERAL, Self::bump);
            } else {
                // Blitz Basic 2 cannot have brackets here either.
                let constants = if self.is_blitz_basic_2() {
                    Constants::Assembly
                } else {
                    Constants::Data {
                        has_point: matches!(size, 's' | 'd'),
                    }
                };
                self.value_of_assembly(constants)?;
            }
            if !self.eat(kinds::COMMA) {
                return Ok(());
            }
        }
    }

    /// Reads `GetReg` or `PutReg` and its register, then what `rest` reads.
    fn register_statement(&mut self, rest: fn(&mut Self) -> Result<(), Skip>) -> Read {
        self.node(kinds::REGISTER_STATEMENT, |parser| {
            parser.bump();
            if !is_register(parser.peek_text(0)) {
                return Err(
                    parser.unexpected("a register from d0 to d7 or a0 to a7 is needed here")
                );
            }
            parser.node(kinds::REGISTER, Self::bump);
            parser.expect(kinds::COMMA, "a comma is missing")?;
            rest(parser)?;
            Ok(After::End)
        })
    }

    fn value_for_a_register(&mut self) -> Result<(), Skip> {
        let (holds, at) = self.measured(Self::expression)?;
        // Blitz Basic 2 puts the address of a string in the register.
        if holds == Type::Text && !self.is_blitz_basic_2() {
            self.invalid(&at, "a number is needed here");
        }
        Ok(())
    }

    /// Reads a statement that calls a routine of a library by its number.
    fn library_call(&mut self, routine: fn(&mut Self) -> Result<(), Skip>) -> Read {
        self.node(kinds::COMMAND, |parser| {
            parser.bump();
            routine(parser)?;
            Ok(After::End)
        })
    }

    fn system_routine(&mut self) -> Result<(), Skip> {
        let from = self.next;
        let ((), at) = self.measured(Self::constant_expression)?;
        let number = self.number_in(from..self.next);
        if number.is_some_and(|number| number > 0xFFFF) {
            self.invalid(&at, "this must be from 0 to 65535");
        }
        Ok(())
    }

    /// Reads a command or its number, and which of its forms is wanted.
    fn library_routine(&mut self) -> Result<(), Skip> {
        let word = self.tokens.get(self.ahead(0)).and_then(crate::Token::word);
        if word.is_some_and(|word| !word.is_built_in()) {
            self.bump();
        } else {
            self.constant_expression()?;
        }
        if self.eat(kinds::COMMA) {
            self.constant_expression()?;
        }
        Ok(())
    }

    fn operand_of_assembly(&mut self) -> Result<Operand, Skip> {
        let ((mode, value), at) = self.measured(Self::mode)?;
        Ok(Operand { mode, value, at })
    }

    /// Reads an operand. Says how it gives its value, and the number in it if there is one.
    fn mode(&mut self) -> Result<(Mode, Option<i64>), Skip> {
        match self.peek(0) {
            Some(kinds::HASH) => {
                return self.node(kinds::IMMEDIATE, |parser| {
                    parser.bump();
                    let value = parser.value_of_assembly(Constants::Assembly)?;
                    Ok((Mode::Immediate, value))
                });
            }
            Some(kinds::L_PAREN) => {
                return self.node(kinds::INDIRECT, |parser| {
                    parser.address_in_brackets()?;
                    if parser.at_operator("+") {
                        parser.bump();
                        return Ok((Mode::After, None));
                    }
                    Ok((Mode::Indirect, None))
                });
            }
            Some(kinds::OPERATOR)
                if self.at_operator("-") && self.peek(1) == Some(kinds::L_PAREN) =>
            {
                return self.node(kinds::INDIRECT, |parser| {
                    parser.bump();
                    parser.address_in_brackets()?;
                    Ok((Mode::Before, None))
                });
            }
            Some(kinds::IDENT) => {
                if let Some(mode) = self.register_mode()? {
                    return Ok((mode, None));
                }
            }
            _ => {}
        }
        let start = self.checkpoint();
        let value = self.value_of_assembly(Constants::Assembly)?;
        if self.at(kinds::L_PAREN) {
            return self.node_at(start, kinds::INDIRECT, |parser| {
                Ok((parser.base_and_index()?, value))
            });
        }
        self.node_at(start, kinds::ADDRESS, |_| ());
        if self.at(kinds::DOT) {
            return Err(self.unexpected("an address cannot have a size"));
        }
        Ok((Mode::Absolute, value))
    }

    /// Reads a register that is an operand on its own, or a list of them.
    fn register_mode(&mut self) -> Result<Option<Mode>, Skip> {
        let name = self.peek_text(0).to_ascii_lowercase();
        let is_alone = self.ends_at(1) || self.peek(1) == Some(kinds::COMMA);
        if is_register(&name) && !is_alone {
            let is_list = matches!(self.peek_text(1), "-" | "/");
            return if is_list {
                self.register_list().map(Some)
            } else {
                Ok(None)
            };
        }
        let mode = match name.as_str() {
            _ if !is_alone => return Ok(None),
            "sp" => Mode::Address,
            "sr" => Mode::Sr,
            "ccr" => Mode::Ccr,
            "usp" => Mode::Usp,
            _ if !is_register(&name) => return Ok(None),
            _ if name.starts_with('d') => Mode::Data,
            _ => Mode::Address,
        };
        self.node(kinds::REGISTER, Self::bump);
        Ok(Some(mode))
    }

    /// Reads registers such as `d0-d7/a0`.
    fn register_list(&mut self) -> Result<Mode, Skip> {
        self.node(kinds::REGISTER_LIST, |parser| {
            loop {
                if !is_register(parser.peek_text(0)) {
                    return Err(parser.unexpected("a register is missing"));
                }
                parser.node(kinds::REGISTER, Self::bump);
                if !matches!(parser.peek_text(0), "-" | "/") {
                    return Ok(Mode::List);
                }
                parser.bump();
            }
        })
    }

    /// Reads `(a0)`.
    fn address_in_brackets(&mut self) -> Result<(), Skip> {
        self.bump();
        self.address_register()?;
        self.expect(kinds::R_PAREN, "a closing bracket is missing")
    }

    fn address_register(&mut self) -> Result<(), Skip> {
        let name = self.peek_text(0);
        if !is_register(name) || !name.starts_with(['a', 'A']) {
            return Err(self.unexpected("a register from a0 to a7 is needed here"));
        }
        self.node(kinds::REGISTER, Self::bump);
        Ok(())
    }

    /// Reads `(a0)`, `(pc)`, `(a0,d0.w)` or `(pc,d0.w)` after a value.
    fn base_and_index(&mut self) -> Result<Mode, Skip> {
        self.bump();
        let is_pc = self.peek_text(0).eq_ignore_ascii_case("pc");
        if is_pc {
            self.node(kinds::REGISTER, Self::bump);
        } else {
            self.address_register()?;
        }
        let has_index = self.eat(kinds::COMMA);
        if has_index {
            if !is_register(self.peek_text(0)) {
                return Err(self.unexpected("a register is missing"));
            }
            self.node(kinds::REGISTER, Self::bump);
            if self.at(kinds::DOT) {
                self.size_name("wl")?;
            }
            if self.at_operator("*") {
                self.not_in_blitz_basic_2("Blitz Basic 2 cannot multiply a register")?;
                self.bump();
                if !matches!(self.peek_text(0), "2" | "4" | "8") {
                    return Err(self.unexpected("this must be 2, 4 or 8"));
                }
                self.node(kinds::LITERAL, Self::bump);
            }
        }
        self.expect(kinds::R_PAREN, "a closing bracket is missing")?;
        Ok(match (is_pc, has_index) {
            (false, false) => Mode::Offset,
            (false, true) => Mode::Index,
            (true, false) => Mode::PcOffset,
            (true, true) => Mode::PcIndex,
        })
    }

    /// Reads a value that the assembler works out, and gives it if it is only a number.
    fn value_of_assembly(&mut self, constants: Constants) -> Result<Option<i64>, Skip> {
        // The place of an item in its `NEWTYPE`: `.ship\x`, or `\x` after `USEPATH`.
        if matches!(self.peek(0), Some(kinds::DOT | kinds::BACKSLASH)) {
            self.not_in_blitz_basic_2("Blitz Basic 2 cannot use an item of a NEWTYPE here")?;
            return self.place_of_an_item().map(|()| None);
        }
        let from = self.next;
        let before = std::mem::replace(&mut self.constants, constants);
        let result = self.expression();
        self.constants = before;
        result.map(|_| self.number_in(from..self.next))
    }

    fn place_of_an_item(&mut self) -> Result<(), Skip> {
        if self.at(kinds::BACKSLASH) {
            return self.variable().map(|_| ());
        }
        self.node(kinds::FIELD, |parser| {
            let start = parser.here().start + 1;
            parser.type_name()?;
            let name = start..parser.last_end();
            parser.expect(kinds::BACKSLASH, "the name of an item is missing")?;
            let ((), item) =
                parser.measured(|parser| parser.plain_name("the name of an item is missing"))?;
            parser.use_item_of(&name, item);
            if parser.eat(kinds::L_BRACK) {
                parser.expression()?;
                parser.expect(kinds::R_BRACK, "] is missing")?;
            }
            Ok(())
        })
    }

    /// Reads the name of a label or a constant in a value of the assembler.
    pub(super) fn name_in_assembly(&mut self) -> Result<(), Skip> {
        self.node(kinds::LABEL_NAME, |parser| {
            let start = parser.here().start;
            let is_local = parser.eat(kinds::APOSTROPHE);
            let from = parser.here().start;
            if is_local {
                parser.local_name()?;
            } else {
                // Unlike other names, this cannot hold an apostrophe or a question mark.
                if parser.peek_text(0).ends_with('$') {
                    return Err(parser.unexpected("this name cannot have a $"));
                }
                parser.expect(kinds::IDENT, "the name of a label is missing")?;
            }
            let end = parser.last_end();
            parser.use_name_in_assembly(from..end, start..end, is_local);
            Ok(())
        })
    }

    /// Reads `width equ 320` or `width SET 320`, which make a constant in AmiBlitz 3. Blitz
    /// Basic 2 has neither.
    pub(super) fn equate(&mut self) -> Result<(), Skip> {
        if self.is_blitz_basic_2() {
            return Err(self.unexpected("this is not how to make a constant; use #width=320"));
        }
        self.node(kinds::CONSTANT_DEFINITION, |parser| {
            parser.define_constant(parser.peek_text(0));
            parser.bump();
            parser.bump();
            parser.constant_expression()
        })
    }
}

/// Whether this is `d0` to `d7` or `a0` to `a7`, in letters of either size.
fn is_register(name: &str) -> bool {
    matches!(name.as_bytes(), [b'a' | b'd' | b'A' | b'D', b'0'..=b'7'])
}
