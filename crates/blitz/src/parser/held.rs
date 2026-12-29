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

use super::variable::Variable;
use super::{Parser, Type};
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
    /// Whether it is the address of something with the type, as in `*a.w`.
    is_pointer: bool,
}

impl TypeOf {
    /// Whether it is `.l`, and not the address of one.
    pub(super) fn is_long(&self) -> bool {
        self.name == "l" && !self.is_pointer
    }
}

/// An item of a `NEWTYPE`.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub(super) holds: Option<String>,
    pub(super) is_pointer: bool,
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
    path: Path,
    misfits: Vec<Misfit>,
    /// The names in the main program, without a `*` or a `$`.
    named: HashSet<String>,
    /// Each use of `total@`, and whether a `CNIF` could leave it out.
    places: Vec<(Range<usize>, bool)>,
}

/// What the last `USEPATH` names. Both versions put its text in place of each `\` that comes
/// first in a variable.
#[derive(Debug, Default)]
struct Path {
    /// Whether there has been one.
    is_set: bool,
    /// Whether something after it, such as a macro, could choose another path.
    is_uncertain: bool,
    /// Whether the program has a `USEPATH2` or a `USELASTPATH`, which use more than one.
    has_others: bool,
    /// Which procedure it is in, or 0 for the main program.
    procedure: usize,
    /// The variable that it starts with, unless that is an array.
    variable: Option<String>,
    holds: Option<TypeOf>,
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
            path: Path::default(),
            misfits: Vec::new(),
            named: HashSet::new(),
            places: Vec::new(),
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
    /// Notes what `USEPATH` names. Nothing is known of a path that a `CNIF` could leave out.
    pub(super) fn set_path(&mut self, variable: Option<String>, holds: Option<TypeOf>) {
        let procedure = self.open_procedure_number();
        let is_uncertain = self.in_a_choice();
        let has_others = self.holding.path.has_others;
        self.holding.path = Path {
            is_set: true,
            is_uncertain,
            has_others,
            procedure,
            variable,
            holds,
        };
    }

    /// Notes that the path from here could be another than the last `USEPATH`.
    pub(super) const fn lose_path(&mut self) {
        self.holding.path.is_uncertain = true;
    }

    /// Notes that the program uses more than one path at a time.
    pub(super) const fn use_other_paths(&mut self) {
        self.holding.path.has_others = true;
    }

    /// The type of what a `\` at the start of a variable stands for.
    pub(super) fn path_type(&mut self) -> Option<TypeOf> {
        let path = &self.holding.path;
        // Two of them stand for the path of `USEPATH2`.
        let is_second = self.peek(1) == Some(kinds::BACKSLASH);
        if path.is_uncertain || path.has_others || is_second || self.holding.is_text {
            return None;
        }
        let at = self.here();
        if !path.is_set {
            self.note_misfit(at, "there is no USEPATH before this".to_owned(), false);
            return None;
        }
        let (holds, set_in) = (path.holds.clone(), path.procedure);
        let is_known = match path.variable.clone() {
            Some(name) => {
                let before = std::mem::replace(&mut self.last_name, name.clone());
                let is_known = self.variables().contains_key(&name);
                self.last_name = before;
                is_known
            }
            None => true,
        };
        if !is_known {
            let message = "the variable of the last USEPATH is not in use here";
            self.note_misfit(at, message.to_owned(), false);
            return None;
        }
        // A procedure can have its own variable with the name.
        holds.filter(|_| set_in == self.open_procedure_number())
    }

    /// Which procedure is open, counted from 1, or 0 in the main program.
    fn open_procedure_number(&self) -> usize {
        self.procedure().map_or(0, |_| self.names.started)
    }

    /// What a value without a type holds, such as what a `Function` gives.
    pub(super) fn holds_usual(&self) -> Type {
        let usual = self.holding.usual.clone().map(|name| TypeOf {
            name,
            is_given: false,
            is_pointer: false,
        });
        self.holds(usual.as_ref(), Type::Unknown)
    }

    /// Checks that a variable is in use, as `SizeOf` needs.
    pub(super) fn check_known(&mut self) {
        let is_plain = self.at(kinds::IDENT)
            && self.peek(self.name_length()) != Some(kinds::L_PAREN)
            && !self.peek_text(0).ends_with('$');
        if is_plain {
            let at = self.here();
            let name = self.text[at.clone()].to_owned();
            self.last_name.clone_from(&name);
            if !self.variables().contains_key(&name) {
                self.note_misfit(
                    at,
                    format!("there is no variable {name} before this"),
                    false,
                );
            }
        }
    }

    /// What a variable, an array or an item of this type holds. It is `otherwise` if the type
    /// is not known.
    pub(super) fn holds(&self, type_of: Option<&TypeOf>, otherwise: Type) -> Type {
        let Some(found) = type_of else {
            return otherwise;
        };
        if found.is_pointer {
            // This is an address, whatever its type.
            return Type::Unknown;
        }
        let holds = match found.name.as_str() {
            "l" if self.is_blitz_basic_2() => Type::Long,
            "b" | "w" | "l" | "q" => Type::Number,
            "f" | "d" => Type::Fraction,
            "s" => Type::Text,
            name if self.has_type(name) => Type::Record,
            _ => Type::Unknown,
        };
        match holds {
            _ if found.is_given => holds,
            Type::Number | Type::Fraction => Type::Assumed,
            _ => Type::Unknown,
        }
    }

    /// Checks the two variables of `Exchange`, which must have the same type.
    pub(super) fn check_exchange(&mut self, first: &Variable, second: &Variable, at: Range<usize>) {
        if first.holds == Type::Record || second.holds == Type::Record {
            let message = "Exchange takes the items of a NEWTYPE, and not all of it";
            return self.note_misfit(at, message.to_owned(), true);
        }
        let (Some(one), Some(other)) = (&first.type_of, &second.type_of) else {
            return self.check_assigned(first.holds, second.holds, &at);
        };
        let is_same =
            one.is_pointer == other.is_pointer && (one.is_pointer || one.name == other.name);
        if !is_same {
            let is_certain = one.is_given && other.is_given;
            let message = "Exchange needs two variables of the same type";
            self.note_misfit(at, message.to_owned(), is_certain);
        }
    }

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
        self.note_name(true);
        self.use_variable(at);
    }

    /// Notes the name that was read last, if it is one of the main program's.
    pub(super) fn note_name(&mut self, is_shared: bool) {
        if is_shared || self.procedure().is_none() {
            let name = self.last_name.trim_start_matches('*').trim_end_matches('$');
            let name = name.to_owned();
            self.holding.named.insert(name);
        }
    }

    /// Notes a use of `total@`. The program can make the variable after it.
    pub(super) fn note_place(&mut self, at: Range<usize>) {
        let is_optional = self.in_a_choice();
        self.holding.places.push((at, is_optional));
    }

    fn end_places(&mut self) {
        for (at, is_optional) in std::mem::take(&mut self.holding.places) {
            let name = &self.text[at.clone()];
            if !self.holding.named.contains(name) {
                let message = format!("the main program has no variable {name}");
                let missing = self.names.missing();
                let kind = if is_optional {
                    DiagnosticKind::Unknown
                } else {
                    missing
                };
                self.report(kind, &at, message);
            }
        }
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
        Some(TypeOf {
            name,
            is_given,
            is_pointer: self.last_name.starts_with('*'),
        })
    }

    /// Checks a use of the variable whose name was read last, and says what it holds.
    pub(super) fn use_variable(&mut self, at: Range<usize>) -> Option<TypeOf> {
        // `a$` always holds a string.
        if self.last_name.ends_with('$') {
            return None;
        }
        let name = self.last_name.clone();
        if self.holding.is_text {
            return self.variables().get(&name)?.holds.clone();
        }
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
                is_pointer: self.last_name.starts_with('*'),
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
            self.note_sizes(at.clone(), old, new);
        }
        let mut held = before.clone();
        let name = format!("{}()", self.last_name);
        self.check_type_of(&name, &mut held, at);
        Held {
            holds: held.holds,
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
        let TypeOf { name, is_given, .. } = holds?;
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
        Some(TypeOf {
            name,
            is_given,
            is_pointer: found.is_pointer,
        })
    }

    /// Checks the item in `SizeOf.t\x`.
    pub(super) fn use_item_of(&mut self, name: &Range<usize>, item: Range<usize>) {
        let name = self.text[name.clone()].to_owned();
        let holds = TypeOf {
            name,
            is_given: true,
            is_pointer: false,
        };
        self.use_item(Some(holds), item, false);
    }

    pub(super) fn note_misfit(&mut self, at: Range<usize>, message: String, is_certain: bool) {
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
        self.end_places();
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
