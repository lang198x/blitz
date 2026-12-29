//! Which value of which command a place in the text is in.
//!
//! This reads the words, and not the tree. A line that is only half typed often has no node
//! for the value that comes next.

use std::ops::Range;

use lang198x_syntax::SyntaxKind;

use crate::parser::ignored;
use crate::{Command, Form, Profile, Token, Value, Word, kinds, lex};

/// A place among the values of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueAt {
    command: Command,
    name: Range<usize>,
    is_statement: bool,
    index: usize,
    count: usize,
}

impl ValueAt {
    /// The command, or the function, whose value it is.
    #[must_use]
    pub const fn command(&self) -> Command {
        self.command
    }

    /// Where the command's name is, in bytes.
    #[must_use]
    pub fn name(&self) -> Range<usize> {
        self.name.clone()
    }

    /// Whether the command starts a statement here. Some can also be a function.
    #[must_use]
    pub const fn is_statement(&self) -> bool {
        self.is_statement
    }

    /// Which value it is, from 0.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }

    /// Which of the command's [`forms`](Command::forms) fits what is there so far.
    ///
    /// It is the one that takes as many values as there are, or else the first that could
    /// still fit if more were typed. It does not look at their types.
    #[must_use]
    pub fn form(&self) -> Option<usize> {
        let find = |fits: &dyn Fn(&Form) -> bool| self.command.forms().iter().position(fits);
        find(&|form| form.accepts(self.count)).or_else(|| {
            let has_room = |form: &Form| self.index < form.values().len();
            find(&|form| has_room(form) || form.repeats().is_some())
        })
    }

    /// What the value here must be, in the form that fits.
    #[must_use]
    pub fn value(&self) -> Option<Value> {
        let form = self.command.forms().get(self.form()?)?;
        // The rest of the values may not be typed yet.
        let least = self.count.max(self.index + 1);
        let most = least + form.values().len();
        let count = (least..=most).find(|&count| form.accepts(count))?;
        form.value(self.index, count)
    }
}

/// Finds the innermost command or function that has a value at `offset`.
///
/// `offset` is a byte in `text`. A command's values start after its name, and a function's
/// after its opening bracket. What comes after can be missing, or wrong. Returns `None` in a
/// comment, on the name of a command, or anywhere else that is not among the values of one.
///
/// Some of the compiler's own words, such as `If`, count as commands here if AmiBlitz 3 has
/// help for them. They have no [`forms`](Command::forms).
///
/// ```
/// use lang198x_blitz::{Profile, ValueType, value_at};
///
/// let text = "InitBank 0,Peek.w(";
/// let profile = Profile::AMIBLITZ_3_15_0;
/// let found = value_at(text, profile, text.len()).expect("in Peek");
/// assert_eq!((found.command().word().name(), found.index()), ("Peek", 0));
///
/// let found = value_at(text, profile, 11).expect("in InitBank");
/// assert_eq!((found.command().word().name(), found.index()), ("InitBank", 1));
/// assert_eq!(found.command().help(), "bank#,size,memtype ;0=fast 2=chip 65536=clrmem");
/// assert_eq!(found.value().map(|value| value.value_type()), Some(ValueType::Long));
/// ```
#[must_use]
pub fn value_at(text: &str, profile: Profile, offset: usize) -> Option<ValueAt> {
    if offset > text.len() {
        return None;
    }
    let tokens = lex(text, profile);
    let is_comment = |token: &Token| {
        let at = token.range();
        token.kind() == SyntaxKind::COMMENT && at.start < offset && offset <= at.end
    };
    if tokens.iter().any(is_comment) {
        return None;
    }
    let calls = Calls::read(&tokens, profile, offset).found;
    // A call comes after the one that it is in.
    let mut inside = calls.iter().rev().filter(|call| call.holds(offset));
    let (call, command) = inside.find_map(|call| Some((call, call.command?)))?;
    let commas = &call.commas;
    Some(ValueAt {
        command,
        name: call.name.clone(),
        is_statement: call.is_statement,
        index: commas.iter().filter(|&&end| end <= offset).count(),
        count: if call.is_empty && commas.is_empty() {
            0
        } else {
            commas.len() + 1
        },
    })
}

/// A command with values, or a pair of brackets.
struct Call {
    /// Brackets that only group a value, or that belong to an array or a procedure, have none.
    command: Option<Command>,
    is_statement: bool,
    name: Range<usize>,
    /// Where its values can be.
    values: Range<usize>,
    is_empty: bool,
    /// Where each of its commas ends.
    commas: Vec<usize>,
}

impl Call {
    const fn holds(&self, at: usize) -> bool {
        // Straight after its name, a command could still become a longer one.
        let is_after = at > self.values.start || !self.is_statement && at == self.values.start;
        is_after && at <= self.values.end
    }
}

/// The calls of the statements near a place, in order of where they start.
struct Calls {
    found: Vec<Call>,
    /// The calls that have not ended yet, from the outside in.
    open: Vec<usize>,
    /// Where the text ends.
    end: usize,
}

impl Calls {
    fn read(tokens: &[Token], profile: Profile, offset: usize) -> Self {
        let mut calls = Self {
            found: Vec::new(),
            open: Vec::new(),
            end: tokens.last().map_or(0, |token| token.range().end),
        };
        let ignored = ignored(tokens, !profile.is_blitz_basic_2());
        let mut places = (0..tokens.len()).filter(|&at| !ignored[at]).peekable();
        // Whether a value has to come next, and not an operator or a new statement.
        let mut needs_value = false;
        let mut last = None;
        // Whether the last word was one like `Use`, which the kind of an object follows.
        let mut names_an_object = false;
        while let Some(at) = places.next() {
            let token = &tokens[at];
            let (kind, span) = (token.kind(), token.range());
            let before = last.replace(kind);
            match kind {
                SyntaxKind::NEWLINE | kinds::COLON => {
                    calls.end(span.start);
                    if span.start >= offset {
                        break;
                    }
                    // Only the statement at the place matters.
                    calls.found.clear();
                    needs_value = false;
                }
                kinds::COMMA => {
                    calls.separate(span.end);
                    needs_value = true;
                }
                kinds::L_PAREN | kinds::L_BRACE | kinds::L_BRACK => {
                    calls.fill();
                    calls.begin(None, false, span.clone(), span.end);
                    needs_value = true;
                }
                kinds::R_PAREN | kinds::R_BRACE | kinds::R_BRACK => {
                    calls.close(span.start);
                    needs_value = false;
                }
                kinds::OPERATOR => {
                    calls.fill();
                    needs_value = true;
                }
                // A word is only a name after one of these.
                kinds::WORD
                    if !matches!(before, Some(kinds::DOT | kinds::BACKSLASH | kinds::HASH)) =>
                {
                    let word = token.word();
                    if word.is_some_and(is_joining) {
                        calls.fill();
                        needs_value = true;
                        continue;
                    }
                    if word.is_some_and(starts_a_statement) {
                        calls.end(span.start);
                        needs_value = false;
                        continue;
                    }
                    if std::mem::take(&mut names_an_object) {
                        // `BitMap` in `Use BitMap 0` is not a command.
                        calls.fill();
                        needs_value = false;
                        continue;
                    }
                    names_an_object = word.is_some_and(takes_an_object);
                    let command = word.and_then(|word| profile.command_of(word));
                    let values_start = skip_type(tokens, at, command);
                    while places.next_if(|&next| next < values_start).is_some() {}
                    let name_end = tokens[values_start - 1].range().end;
                    let bracket = places
                        .peek()
                        .map(|&next| &tokens[next])
                        .filter(|next| next.kind() == kinds::L_PAREN)
                        .map(|next| next.range().end);
                    let is_value =
                        calls.is_in_brackets() || needs_value && command.is_some_and(gives_a_value);
                    if !is_value {
                        calls.end(span.start);
                        calls.begin(command.filter(says_something), true, span, name_end);
                        needs_value = true;
                        continue;
                    }
                    calls.fill();
                    needs_value = false;
                    if let Some(start) = bracket {
                        places.next();
                        last = Some(kinds::L_PAREN);
                        let command = command.filter(|command| command.is_function());
                        calls.begin(command, false, span, start);
                        needs_value = true;
                    }
                }
                _ => {
                    calls.fill();
                    needs_value = false;
                }
            }
        }
        calls
    }

    fn begin(
        &mut self,
        command: Option<Command>,
        is_statement: bool,
        name: Range<usize>,
        start: usize,
    ) {
        self.open.push(self.found.len());
        self.found.push(Call {
            command,
            is_statement,
            name,
            values: start..self.end,
            is_empty: true,
            commas: Vec::new(),
        });
    }

    fn innermost(&mut self) -> Option<&mut Call> {
        self.found.get_mut(*self.open.last()?)
    }

    fn is_in_brackets(&self) -> bool {
        let last = self.open.last().and_then(|&at| self.found.get(at));
        last.is_some_and(|call| !call.is_statement)
    }

    /// Notes that the innermost call has something in it.
    fn fill(&mut self) {
        if let Some(call) = self.innermost() {
            call.is_empty = false;
        }
    }

    fn separate(&mut self, end: usize) {
        if let Some(call) = self.innermost() {
            call.commas.push(end);
        }
    }

    /// Ends the brackets that are open, if any are.
    fn close(&mut self, at: usize) {
        if self.is_in_brackets()
            && let Some(last) = self.open.pop()
        {
            self.found[last].values.end = at;
        }
    }

    /// Ends every call that is open.
    fn end(&mut self, at: usize) {
        for open in self.open.drain(..) {
            self.found[open].values.end = at;
        }
    }
}

/// The place after a command's name and the type that touches it, as in `Peek.w`.
fn skip_type(tokens: &[Token], at: usize, command: Option<Command>) -> usize {
    let kind = |at: usize| tokens.get(at).map(Token::kind);
    if !command.is_some_and(Command::takes_a_type) {
        return at + 1;
    }
    match (kind(at + 1), kind(at + 2)) {
        (Some(kinds::DOT), Some(kinds::IDENT | kinds::WORD)) => at + 3,
        (Some(kinds::DOT | kinds::DOLLAR), _) => at + 2,
        _ => at + 1,
    }
}

/// Whether a word joins two values, or comes before one. A new statement cannot start after
/// it.
fn is_joining(word: Word) -> bool {
    matches!(
        word.name(),
        "AND"
            | "OR"
            | "EOR"
            | "MOD"
            | "LSL"
            | "ASL"
            | "LSR"
            | "ASR"
            | "ROL"
            | "ROR"
            | "BitTst"
            | "BitSet"
            | "BitClr"
            | "BitChg"
            | "NOT"
            | "To"
            | "Step"
    )
}

/// Whether the kind of an object, such as `BitMap`, comes after a word.
fn takes_an_object(word: Word) -> bool {
    matches!(word.name(), "Use" | "Free" | "Addr" | "Used" | "Maximum")
}

/// Whether a word has no values, and a statement can follow it.
fn starts_a_statement(word: Word) -> bool {
    matches!(word.name(), "Then" | "Else" | "CELSE" | "CEND")
}

/// Whether a word can be a value, such as `Peek` or `On`.
fn gives_a_value(command: Command) -> bool {
    let is_own = matches!(
        command.word().name(),
        "On" | "Off" | "Pi" | "SizeOf" | "Addr" | "Maximum" | "Used"
    );
    is_own || command.is_function()
}

/// Whether there is anything to say about the values of a command.
fn says_something(command: &Command) -> bool {
    !command.forms().is_empty() || !command.help().is_empty()
}
