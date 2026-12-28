//! What each command takes, and what it gives.

pub(crate) mod amiblitz;
pub(crate) mod blitz_basic;

use crate::Word;

/// A row of a table: the number of the word, its kind, its forms and its help.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Row(
    pub(crate) u16,
    u16,
    &'static [Form],
    pub(crate) &'static str,
);

// The bits of a kind, as in `libmacs.ab3`.
const STATEMENT: u16 = 1;
const FUNCTION: u16 = 2;
const SYSTEM: u16 = 4;
const SIZED: u16 = 8;
const OBJECT: u16 = 16;

/// A command or a function that a version of Blitz knows, with the values that it takes.
///
/// ```
/// use lang198x_blitz::{Profile, ValueType};
///
/// let load = Profile::AMIBLITZ_3_15_0.command("LoadBank").expect("a command");
/// assert_eq!(load.help(), "bank#,filename$[,memtype]");
/// let form = load.forms().iter().find(|form| form.accepts(2)).expect("a form");
/// assert_eq!(form.values()[1].value_type(), ValueType::Text);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command {
    pub(crate) word: Word,
    pub(crate) row: &'static Row,
}

impl Command {
    /// The command's word.
    #[must_use]
    pub const fn word(self) -> Word {
        self.word
    }

    /// Whether the command can be a statement of its own.
    ///
    /// It is false for the compiler's own words, such as `If` and `Read`. Blitz has rules
    /// for each of those, and only their help is known here.
    #[must_use]
    pub const fn is_statement(self) -> bool {
        self.row.1 & (STATEMENT | SYSTEM) != 0
    }

    /// Whether it gives a value. A command can do both.
    #[must_use]
    pub const fn is_function(self) -> bool {
        self.row.1 & FUNCTION != 0
    }

    /// Whether it calls the Amiga's own system, as `Delay_` does.
    #[must_use]
    pub const fn is_system_call(self) -> bool {
        self.row.1 & SYSTEM != 0
    }

    /// Whether a type can follow its name, as in `Peek.w`.
    #[must_use]
    pub const fn takes_a_type(self) -> bool {
        self.row.1 & SIZED != 0 && self.row.1 & (STATEMENT | FUNCTION) != 0
    }

    /// Whether it names a kind of numbered object, which `Free` and `Use` can take.
    #[must_use]
    pub const fn is_object(self) -> bool {
        self.row.1 & OBJECT != 0
    }

    /// What it gives, if it is a function. `Peek` gives the type that follows its name.
    #[must_use]
    pub const fn gives(self) -> Option<ValueType> {
        if !self.is_function() {
            None
        } else if self.is_system_call() {
            Some(ValueType::Long)
        } else if self.takes_a_type() {
            Some(ValueType::Chosen)
        } else {
            Some(ValueType::from_number((self.row.1 >> 8) as u8))
        }
    }

    /// The ways to give it values. AmiBlitz 3 uses the first that takes as many values as
    /// the program gives.
    ///
    /// It is empty for the compiler's own words.
    #[must_use]
    pub const fn forms(self) -> &'static [Form] {
        self.row.2
    }

    /// The help that AmiBlitz 3 shows, which often names the values. It can be empty.
    #[must_use]
    pub const fn help(self) -> &'static str {
        self.row.3
    }

    /// The first form that takes this many values.
    #[must_use]
    pub fn form(self, count: usize) -> Option<&'static Form> {
        self.forms().iter().find(|form| form.accepts(count))
    }
}

/// One way to give a command its values.
#[derive(Debug, PartialEq, Eq)]
pub struct Form(u8, u8, &'static [u8]);

impl Form {
    /// The values, in order. Those that can repeat are here once.
    #[must_use]
    pub fn values(&self) -> Vec<Value> {
        self.2.iter().map(|&bits| Value(bits)).collect()
    }

    /// Which of the values can repeat as a group, as in `NPrint a,b,c`.
    #[must_use]
    pub fn repeats(&self) -> Option<std::ops::Range<usize>> {
        let first = usize::from(self.0);
        (self.1 != 0).then(|| first..first + usize::from(self.1))
    }

    /// Whether a command in this form can have this many values.
    #[must_use]
    pub fn accepts(&self, count: usize) -> bool {
        let least = self.2.len();
        match self.repeats() {
            Some(group) => count >= least && (count - least).is_multiple_of(group.len()),
            None => count == least,
        }
    }

    /// The value at this place, when the command has `count` values. Both start from
    /// nought and one.
    #[must_use]
    pub fn value(&self, place: usize, count: usize) -> Option<Value> {
        let extra = count.saturating_sub(self.2.len());
        let place = match self.repeats() {
            Some(group) if place >= group.end + extra => place - extra,
            Some(group) if place >= group.start => {
                group.start + (place - group.start) % group.len()
            }
            _ => place,
        };
        self.2.get(place).map(|&bits| Value(bits))
    }
}

/// A value that a command takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Value(u8);

impl Value {
    /// The type of the value.
    #[must_use]
    pub const fn value_type(self) -> ValueType {
        ValueType::from_number(self.0 & 15)
    }

    /// Whether it must be an array or a list, written with empty brackets.
    #[must_use]
    pub const fn is_array(self) -> bool {
        self.0 & 32 != 0
    }

    /// Whether it must be a variable, which the command can change.
    #[must_use]
    pub const fn is_variable(self) -> bool {
        self.0 & 128 != 0
    }
}

/// The type of a value that a command takes or gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ValueType {
    /// `.b`
    Byte,
    /// `.w`
    Word,
    /// `.l`
    Long,
    /// `.q`
    Quick,
    /// `.f`
    Float,
    /// `.s`, a string.
    Text,
    /// Any type.
    Any,
    /// The type that follows the command's name, as in `Poke.w`.
    Chosen,
}

impl ValueType {
    const fn from_number(number: u8) -> Self {
        match number {
            0 => Self::Chosen,
            1 => Self::Byte,
            2 => Self::Word,
            3 => Self::Long,
            4 => Self::Quick,
            5 => Self::Float,
            7 => Self::Text,
            _ => Self::Any,
        }
    }
}
