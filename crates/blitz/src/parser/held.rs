//! What each variable, array and item holds.
//!
//! AmiBlitz 3.15.0 and Blitz Basic 2.10 have the same rules, and each was tried in both. The
//! first use of a name in the text fixes its type, wherever the program jumps. One without a
//! type has the type of the last `DEFTYPE`, or `.q`. A procedure has names of its own.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use lang198x_syntax::DiagnosticKind;

use super::Parser;
use crate::kinds;

/// What is known of a variable or an array.
#[derive(Debug, Clone, Default)]
pub(super) struct Held {
    /// The type, or `None` if a `CNIF` or a mistake makes it uncertain.
    holds: Option<TypeOf>,
    /// How many sizes an array has.
    sizes: Option<usize>,
    /// Whether an array is a list.
    is_list: Option<bool>,
}

/// The type of a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TypeOf {
    name: String,
    /// Whether the program gives it with the name. If not, a file that includes this one
    /// could give it another: AmiBlitz 3's main program can share a variable with every
    /// procedure.
    is_given: bool,
}

/// An item of a `NEWTYPE`.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub(super) holds: Option<String>,
    /// Whether it has a count, as in `x.w[3]`.
    pub(super) has_count: bool,
}

/// The items of a `NEWTYPE`, or `None` if they are not all known.
pub(super) type Items = Option<HashMap<String, Item>>;

/// A use of a name that does not fit what the name is.
#[derive(Debug, Clone)]
pub(super) struct Misfit {
    at: Range<usize>,
    message: String,
    is_certain: bool,
    is_optional: bool,
}

/// The variables of the main program or of a procedure.
type Variables = HashMap<String, Held>;

#[derive(Debug)]
pub(super) struct Holding {
    main: Variables,
    /// The variables of the open procedure.
    own: Variables,
    /// The main program's variables that the open procedure uses, from its `SHARED`.
    borrowed: Vec<String>,
    /// Those that a `SHARED` in AmiBlitz 3's main program gives to every procedure.
    shared: Vec<String>,
    /// The type of a name without one, or `None` if a `CNIF` could change it.
    usual: Option<String>,
    /// Whether what is read is only text, as after `USEPATH`.
    pub(super) is_text: bool,
    misfits: Vec<Misfit>,
}

impl Default for Holding {
    fn default() -> Self {
        Self {
            main: Variables::new(),
            own: Variables::new(),
            borrowed: Vec::new(),
            shared: Vec::new(),
            usual: Some("q".to_owned()),
            is_text: false,
            misfits: Vec::new(),
        }
    }
}

impl Holding {
    pub(super) fn enter_procedure(&mut self) {
        self.own.clear();
        self.borrowed.clear();
    }
}

impl Parser<'_> {
    /// Sets the type of each new name that has none.
    pub(super) fn set_usual_type(&mut self, at: &Range<usize>) {
        let name = self.text[at.clone()].to_owned();
        self.holding.usual = (!self.in_a_choice()).then_some(name);
    }

    /// Notes the variable whose name was read last in a `SHARED`.
    pub(super) fn share_variable(&mut self, at: Range<usize>) {
        let names = if self.procedure().is_some() {
            &mut self.holding.borrowed
        } else {
            &mut self.holding.shared
        };
        names.push(self.last_name.clone());
        self.use_variable(at);
    }

    /// Notes that a `DEFTYPE` names the variable whose name was read last. It does nothing to
    /// one that has a type already.
    pub(super) fn set_type(&mut self, at: &Range<usize>) {
        self.last_type = Some(self.text[at.clone()].to_owned());
        self.start_variable();
    }

    /// Notes the type of a variable in a statement that is not read yet, such as
    /// `PutReg d0,a.l`.
    pub(super) fn note_type(&mut self) {
        let is_pointer = self.at_operator("*");
        let start = usize::from(is_pointer);
        let has_type = self.peek(start) == Some(kinds::IDENT)
            && self.peek(start + 1) == Some(kinds::DOT)
            && self.peek(start + 2) == Some(kinds::IDENT);
        if has_type {
            let pointer = if is_pointer { "*" } else { "" };
            let name = format!("{pointer}{}", self.peek_text(start));
            // The name after a `*` was noted with it.
            if is_pointer || !self.is_after_a_star() {
                self.last_name = name;
                self.last_type = Some(self.peek_text(start + 2).to_owned());
                self.start_variable();
            }
        }
    }

    fn is_after_a_star(&self) -> bool {
        let before = self.next.checked_sub(1).and_then(|at| self.tokens.get(at));
        before.is_some_and(|token| &self.text[token.range()] == "*")
    }

    /// Notes the variable whose name was read last, if this is its first use.
    fn start_variable(&mut self) {
        let name = self.last_name.clone();
        if !self.variables().contains_key(&name) {
            let holds = self.new_type();
            let held = Held {
                holds,
                ..Held::default()
            };
            self.variables().insert(name, held);
        }
    }

    /// The variables that the name read last belongs to.
    fn variables(&mut self) -> &mut Variables {
        let is_own = self.procedure().is_some();
        let holding = &mut self.holding;
        let name = &self.last_name;
        if is_own && !holding.borrowed.contains(name) && !holding.shared.contains(name) {
            &mut holding.own
        } else {
            &mut holding.main
        }
    }

    /// The type that the name read last gets, if this is its first use.
    fn new_type(&self) -> Option<TypeOf> {
        if self.in_a_choice() {
            return None;
        }
        let is_given = self.last_type.is_some();
        let name = self
            .last_type
            .clone()
            .or_else(|| self.holding.usual.clone())?;
        Some(TypeOf { name, is_given })
    }

    /// Checks a use of the variable whose name was read last, and says what it holds.
    pub(super) fn use_variable(&mut self, at: Range<usize>) -> Option<TypeOf> {
        // `a$` always holds a string.
        if self.holding.is_text || self.last_name.ends_with('$') {
            return None;
        }
        let name = self.last_name.clone();
        let mut held = self.variables().get(&name).cloned().unwrap_or(Held {
            holds: self.new_type(),
            ..Held::default()
        });
        self.check_type_of(&name, &mut held, at);
        let holds = held.holds.clone();
        self.variables().insert(name, held);
        holds
    }

    /// Checks the type that the program gives with a name that has one already.
    fn check_type_of(&mut self, name: &str, held: &mut Held, at: Range<usize>) {
        let Some(given) = self.last_type.clone() else {
            return;
        };
        match &held.holds {
            Some(before) if before.name != given => {
                let is_certain = before.is_given;
                let message = if is_certain {
                    format!("{name} has the type .{}, and not .{given}", before.name)
                } else {
                    format!(
                        "{name} is used without a type before this, so it could not be .{given}"
                    )
                };
                self.note_misfit(at, message, is_certain);
                if is_certain {
                    return;
                }
            }
            _ => {}
        }
        if !self.in_a_choice() {
            held.holds = Some(TypeOf {
                name: given,
                is_given: true,
            });
        }
    }

    /// What is known of a new array, whose name was read last. `sizes` is `None` if they have
    /// a mistake.
    pub(super) fn new_array(
        &mut self,
        before: Option<&Held>,
        sizes: Option<usize>,
        is_list: bool,
        at: Range<usize>,
    ) -> Held {
        if is_list && sizes.is_some_and(|sizes| sizes != 1) {
            self.note_misfit(at.clone(), "a list has one size".to_owned(), true);
        }
        let known = !self.in_a_choice();
        let Some(before) = before else {
            return Held {
                holds: self.new_type(),
                sizes: sizes.filter(|_| known),
                is_list: known.then_some(is_list),
            };
        };
        if let (Some(old), Some(new)) = (before.sizes, sizes)
            && old != new
        {
            self.note_sizes(at, old, new);
        }
        // A new type is allowed, but what the array holds then is not clear.
        let is_same = |old: &TypeOf| {
            let given = self.last_type.as_ref();
            given.is_none_or(|given| *given == old.name)
        };
        Held {
            holds: before.holds.clone().filter(is_same),
            sizes: before.sizes.or(sizes.filter(|_| known)),
            is_list: before.is_list.filter(|&before| before == is_list),
        }
    }

    /// Checks the type in a use of the array whose name was read last, and says what each
    /// item of it holds.
    pub(super) fn use_array(&mut self, held: &Held, at: Range<usize>) -> Option<TypeOf> {
        let mut held = held.clone();
        let name = format!("{}()", self.last_name);
        self.check_type_of(&name, &mut held, at);
        held.holds
    }

    /// Checks how many places a use of an array gives.
    pub(super) fn check_places(&mut self, held: &Held, places: usize, at: Range<usize>) {
        if let Some(sizes) = held.sizes
            && sizes != places
        {
            self.note_sizes(at, sizes, places);
        }
    }

    /// Checks that an array with empty brackets is a list. A command such as `Sort` can take
    /// any array like this, so this is only for the other uses.
    pub(super) fn check_list(&mut self, held: &Held, at: Range<usize>) {
        if held.is_list == Some(false) {
            let message = "this array is not a list, so it needs a place";
            self.note_misfit(at, message.to_owned(), true);
        }
    }

    fn note_sizes(&mut self, at: Range<usize>, old: usize, new: usize) {
        let sizes = if old == 1 { "size" } else { "sizes" };
        let message = format!("this array has {old} {sizes}, and not {new}");
        self.note_misfit(at, message, true);
    }

    /// Checks the item after a `\`, and says what it holds.
    pub(super) fn use_item(
        &mut self,
        holds: Option<TypeOf>,
        at: Range<usize>,
        has_place: bool,
    ) -> Option<TypeOf> {
        let TypeOf { name, is_given } = holds?;
        let item = &self.text[at.clone()];
        let found = match self.find_item(&name, item)? {
            Ok(found) => found,
            Err(message) => {
                let message = if is_given {
                    message
                } else {
                    "nothing before this gives a type that has items".to_owned()
                };
                self.note_misfit(at, message, is_given);
                return None;
            }
        };
        if has_place && !found.has_count {
            let message = format!("{item} is one item, so it cannot have a place in [ ]");
            self.note_misfit(at, message, is_given);
        }
        let name = found.holds?;
        Some(TypeOf { name, is_given })
    }

    /// Checks the item in `SizeOf.t\x`.
    pub(super) fn use_item_of(&mut self, name: &Range<usize>, item: Range<usize>) {
        let name = self.text[name.clone()].to_owned();
        let holds = TypeOf {
            name,
            is_given: true,
        };
        self.use_item(Some(holds), item, false);
    }

    fn note_misfit(&mut self, at: Range<usize>, message: String, is_certain: bool) {
        if self.holding.is_text {
            return;
        }
        let is_optional = self.in_a_choice();
        self.holding.misfits.push(Misfit {
            at,
            message,
            is_certain,
            is_optional,
        });
    }

    /// Reports each use that does not fit.
    pub(super) fn end_misfits(&mut self) {
        let mut unknown = HashSet::new();
        for misfit in std::mem::take(&mut self.holding.misfits) {
            // A part that a `CNIF` leaves out is not checked.
            let kind = if misfit.is_optional {
                DiagnosticKind::Unknown
            } else if misfit.is_certain {
                DiagnosticKind::Invalid
            } else {
                DiagnosticKind::Unknown
            };
            // One report of each unknown name is enough.
            let name = self.text[misfit.at.clone()].to_owned();
            if kind == DiagnosticKind::Invalid || unknown.insert((name, misfit.message.clone())) {
                self.report(kind, &misfit.at, misfit.message);
            }
        }
    }
}
