//! The 68000 instructions that Blitz assembles, and what each one takes.
//!
//! AmiBlitz 3.15.0 and Blitz Basic 2.10 check an instruction in the same way, from the same
//! table. [`Instruction::check`] follows `assemble_it` in AmiBlitz 3's compiler step by step,
//! because some of what it accepts is not in the 68000's own manual: `ANDI #1,#2` is one.

mod table;

use table::INSTRUCTIONS;

/// How an operand says where its value is. The number of each is its bit in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Mode {
    /// `d0`
    Data,
    /// `a0`
    Address,
    /// `(a0)`
    Indirect,
    /// `(a0)+`
    After,
    /// `-(a0)`
    Before,
    /// `4(a0)`
    Offset,
    /// `4(a0,d0.w)`
    Index,
    /// `$100`, or a label. The table has a bit before this for `$100.w`, but neither version
    /// can read that.
    Absolute = 8,
    /// `label(pc)`
    PcOffset,
    /// `label(pc,d0.w)`
    PcIndex,
    /// `#5`
    Immediate,
    /// `ccr`
    Ccr,
    /// `sr`
    Sr,
    /// `usp`
    Usp,
    /// `d0-d7/a0-a6`
    List,
}

impl Mode {
    const fn is_in(self, modes: u16) -> bool {
        modes >> self as u8 & 1 == 1
    }
}

/// How much an instruction works on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Size {
    Byte,
    Word,
    Long,
}

/// What an instruction's value can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value {
    Any,
    /// From 1 to 8.
    Count,
    /// From -128 to 127.
    Byte,
    /// From 0 to 15.
    Trap,
}

/// The routine that checks an instruction further. The names are AmiBlitz 3's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Check {
    None,
    Abcd,
    Add,
    Andi,
    Asl,
    Bit,
    Exg,
    Lsl,
    Move,
    Movem,
    Movep,
    Rol,
    Roxl,
}

/// Why an instruction is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// It does not take these operands.
    Operands,
    /// It does not take this size.
    Size,
}

/// One instruction.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Instruction {
    name: &'static str,
    /// The modes that its first operand can have. It is 0 if there is none.
    first: u16,
    /// The modes that its second operand can have.
    second: u16,
    /// Four bits for each of byte, word and long, from the lowest. All four are set for a
    /// size that it does not take.
    sizes: u16,
    check: Check,
    value: Value,
}

impl Instruction {
    /// The instruction with this name. AmiBlitz 3's table has two that only Blitz Basic 2 can
    /// use, under names that AmiBlitz 3 gave to something else.
    pub(crate) fn find(name: &str, is_blitz_basic_2: bool) -> Option<&'static Self> {
        let name = match name {
            "MOVEP" if is_blitz_basic_2 => "Chip",
            "TAS" if is_blitz_basic_2 => "BSS",
            "Chip" | "BSS" => return None,
            _ => name,
        };
        Self::named(name)
    }

    fn named(name: &str) -> Option<&'static Self> {
        let at = INSTRUCTIONS.binary_search_by(|one| one.name.cmp(name));
        INSTRUCTIONS.get(at.ok()?)
    }

    /// What its value can be.
    pub(crate) const fn value(&self) -> Value {
        self.value
    }

    /// Whether it can only jump to a place in the program that is near.
    pub(crate) fn is_near(&self) -> bool {
        self.is_branch() || self.name.starts_with("DB")
    }

    /// Whether it is a jump to a label that is near, such as `BRA` or `BEQ`.
    const fn is_branch(&self) -> bool {
        self.first == 1 << Mode::PcOffset as u8
    }

    fn takes(&self, size: Size, is_blitz_basic_2: bool) -> bool {
        if is_blitz_basic_2 && matches!(self.name, "BRA" | "BSR") {
            return false;
        }
        self.sizes >> (4 * size as u16) & 0xF != 0xF
    }

    /// The version of it that these operands choose: `ADD` with an address register is
    /// `ADDA`, and with a value is `ADDI`.
    fn version(&'static self, first: Mode, second: Option<Mode>) -> &'static Self {
        let to_address = second == Some(Mode::Address) && first != Mode::Usp;
        let name = match self.name {
            "ADD" if to_address => "ADDA",
            "CMP" if to_address => "CMPA",
            "SUB" if to_address => "SUBA",
            "MOVE" if to_address => "MOVEA",
            _ if first != Mode::Immediate => return self,
            "ADD" => "ADDI",
            "CMP" => "CMPI",
            "SUB" => "SUBI",
            "OR" => "ORI",
            "EOR" => "EORI",
            _ => return self,
        };
        Self::named(name).unwrap_or(self)
    }

    /// Checks its size and its operands.
    pub(crate) fn check(
        &'static self,
        size: Option<Size>,
        first: Option<Mode>,
        second: Option<Mode>,
        is_blitz_basic_2: bool,
    ) -> Result<(), Refusal> {
        if let Some(size) = size
            && !self.takes(size, is_blitz_basic_2)
        {
            // AmiBlitz 3 has the 68020's version of these four, and takes `.b` for it too.
            let is_long =
                matches!(self.name, "MULS" | "MULU" | "DIVS" | "DIVU") && !is_blitz_basic_2;
            if !is_long {
                return Err(Refusal::Size);
            }
            return if [first, second] == [Some(Mode::Data); 2] {
                Ok(())
            } else {
                Err(Refusal::Operands)
            };
        }
        let Some(first) = first else {
            return if self.first | self.second == 0 {
                Ok(())
            } else {
                Err(Refusal::Operands)
            };
        };
        let size = size.unwrap_or(Size::Word);
        let version = self.version(first, second);
        let (first, second) = version.check_further(size, first, second)?;
        version.check_modes(first, second, is_blitz_basic_2)
    }

    /// Does what the instruction's own routine does, and gives the operands in the order of
    /// the table.
    fn check_further(
        &self,
        size: Size,
        first: Mode,
        second: Option<Mode>,
    ) -> Result<(Mode, Option<Mode>), Refusal> {
        let as_they_are = Ok((first, second));
        let needs = |is_right: bool| {
            if is_right {
                as_they_are
            } else {
                Err(Refusal::Operands)
            }
        };
        let needs_size = |needed: Size, then| {
            if size == needed {
                then
            } else {
                Err(Refusal::Size)
            }
        };
        match self.check {
            Check::None | Check::Exg => as_they_are,
            Check::Abcd => needs(second == Some(first)),
            Check::Add => match second {
                Some(Mode::Data) => as_they_are,
                Some(second) if first == Mode::Data => Ok((second, Some(first))),
                _ => Err(Refusal::Operands),
            },
            Check::Andi => match second {
                Some(Mode::Ccr) => needs_size(Size::Byte, as_they_are),
                Some(Mode::Sr) => needs_size(Size::Word, as_they_are),
                _ => as_they_are,
            },
            Check::Asl | Check::Lsl | Check::Rol | Check::Roxl => match second {
                // This moves the bits of a word in memory by one.
                None if first == Mode::Data => Err(Refusal::Operands),
                None => needs_size(Size::Word, Ok((first, Some(Mode::Data)))),
                Some(second) => {
                    needs(second == Mode::Data && matches!(first, Mode::Data | Mode::Immediate))
                }
            },
            Check::Bit if first == Mode::Data || size != Size::Long => as_they_are,
            Check::Bit => Err(Refusal::Size),
            Check::Move => match (first, second) {
                (Mode::Usp, Some(Mode::Address)) | (Mode::Address, Some(Mode::Usp)) => {
                    // The instruction has the register in it, so nothing is left to check.
                    Ok((Mode::Data, Some(Mode::Data)))
                }
                (Mode::Usp, _) | (_, Some(Mode::Usp)) => Err(Refusal::Operands),
                (Mode::Ccr | Mode::Sr, Some(Mode::Ccr | Mode::Sr)) => Err(Refusal::Operands),
                (Mode::Ccr | Mode::Sr, Some(second)) => {
                    needs_size(Size::Word, Ok((second, Some(Mode::Data))))
                }
                (_, Some(Mode::Ccr | Mode::Sr)) => {
                    needs_size(Size::Word, Ok((first, Some(Mode::Data))))
                }
                _ => needs(first != Mode::List && second != Some(Mode::List)),
            },
            Check::Movem => match (first, second) {
                (Mode::List, Some(to)) => needs(!to.is_in(0x8E0B)),
                (from, Some(Mode::List)) => needs(!from.is_in(0x0813)),
                _ => Err(Refusal::Operands),
            },
            Check::Movep => needs(second != Some(first)),
        }
    }

    /// Checks both operands against the table.
    fn check_modes(
        &self,
        first: Mode,
        second: Option<Mode>,
        is_blitz_basic_2: bool,
    ) -> Result<(), Refusal> {
        let is_right = match self.value {
            // Blitz puts the value in the instruction before it looks at the table.
            Value::Count if first == Mode::Immediate => true,
            Value::Byte => is_blitz_basic_2 || first == Mode::Immediate,
            Value::Trap => true,
            _ if self.is_branch() => first == Mode::Absolute,
            _ => first.is_in(self.first),
        };
        let is_near = self.second == 1 << Mode::PcOffset as u8;
        let is_right = is_right
            && match second {
                None => self.second == 0,
                Some(second) if is_near => second == Mode::Absolute,
                Some(second) => second.is_in(self.second),
            };
        if is_right {
            Ok(())
        } else {
            Err(Refusal::Operands)
        }
    }
}

/// Whether a word of the assembler can have a size after it.
pub(crate) fn takes_a_size(word: &str) -> bool {
    matches!(word, "Dc" | "Ds" | "Dcb") || INSTRUCTIONS.iter().any(|one| one.name == word)
}
