//! Finding the arrays and the types that a program makes.
//!
//! AmiBlitz 3.15.0 and Blitz Basic 2.10 have the same rules, and each was tried in both. An
//! array or a type must be made earlier in the text, wherever the program jumps. Capital
//! letters matter in their names, in Blitz Basic 2.10 too.
//!
//! A name that the program never makes is often not a mistake. A file that includes this one
//! can have it, and the compiler can load types from a resident file. So most of those are
//! only unknown. One that is made too late is a mistake wherever the file is used.
//!
//! An array that is given a value but never made is reported as a mistake too. Of the 1,335
//! programs that we checked, one does that, and it cannot work on its own.

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
};

use lang198x_syntax::DiagnosticKind;

use super::{Parser, Skip};
use crate::Profile;

/// The arrays and the types that have been made so far.
#[derive(Debug, Default)]
pub(super) struct Made {
    /// The arrays of the main program. `a`, `a$` and `*a` are three names.
    arrays: HashSet<String>,
    /// Those of them that `SHARED` in the main program gives to every procedure.
    shared: HashSet<String>,
    /// The arrays of the open procedure, with those that its own `SHARED` names.
    own: HashSet<String>,
    /// Each type, with whether a `CNIF` could leave it out.
    types: HashMap<String, bool>,
    /// Whether an item of a `NEWTYPE` is being read.
    pub(super) in_newtype: bool,
    /// What was not made when the program used it.
    missing: Vec<Missing>,
}

/// An array or a type that the program uses before it is made, if it ever is.
#[derive(Debug, Clone)]
pub(super) struct Missing {
    name: String,
    at: Range<usize>,
    thing: Thing,
    /// Whether a `CNIF` could leave out the use of it. Neither version checks what is left
    /// out.
    is_optional: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thing {
    Array {
        in_procedure: bool,
    },
    /// This looks like an array, but `Frob(1)` could be a command from a library that we do
    /// not have.
    ArrayOrCommand {
        in_procedure: bool,
    },
    /// An array in a `SHARED`.
    Shared,
    Type,
    /// The type that a pointer in a `NEWTYPE` points to. It can be made later.
    PointedTo,
}

impl Missing {
    /// Notes that this cannot be a command.
    pub(super) const fn must_be_an_array(&mut self) {
        if let Thing::ArrayOrCommand { in_procedure } = self.thing {
            self.thing = Thing::Array { in_procedure };
        }
    }
}

impl Made {
    pub(super) fn new(profile: Profile) -> Self {
        let last = (!profile.is_blitz_basic_2()).then_some("d");
        let built_in = ["b", "w", "l", "q", "f", "s"].into_iter().chain(last);
        Self {
            types: built_in.map(|name| (name.to_owned(), false)).collect(),
            ..Self::default()
        }
    }

    pub(super) fn enter_procedure(&mut self) {
        self.own.clear();
    }

    /// The main program's arrays that a name in `SHARED` can stand for. It finds `a$` for
    /// `a` too.
    fn arrays_for(&self, name: &str) -> Vec<String> {
        let name = name.trim_end_matches('$');
        let both = [name.to_owned(), format!("{name}$")];
        let mut found = both.to_vec();
        found.retain(|name| self.arrays.contains(name));
        found
    }
}

impl Parser<'_> {
    pub(super) fn define_array(&mut self, name: String) {
        if self.procedure().is_some() {
            self.made.own.insert(name);
        } else {
            self.made.arrays.insert(name);
        }
    }

    /// Reads the array whose name was read last as one of a `SHARED`. In a procedure it lets
    /// that procedure use it. In AmiBlitz 3's main program it lets every later one.
    pub(super) fn share_array(&mut self, at: Range<usize>) {
        let name = self.last_name.clone();
        let found = self.made.arrays_for(&name);
        let is_missing = found.is_empty();
        let in_procedure = self.procedure().is_some();
        let is_optional = self.in_a_choice();
        let made = &mut self.made;
        let names = if in_procedure {
            &mut made.own
        } else {
            &mut made.shared
        };
        names.extend(found);
        if is_missing {
            // One report is enough.
            names.insert(name.clone());
            made.missing.push(Missing {
                name,
                at,
                thing: Thing::Shared,
                is_optional,
            });
        }
    }

    /// Whether the array whose name was read last is still to be made.
    pub(super) fn missing_array(&self, at: Range<usize>) -> Option<Missing> {
        let name = &self.last_name;
        let in_procedure = self.procedure().is_some();
        let is_made = if in_procedure {
            self.made.own.contains(name) || self.made.shared.contains(name)
        } else {
            self.made.arrays.contains(name)
        };
        (!is_made).then(|| Missing {
            name: name.clone(),
            at,
            thing: if name.starts_with('*') {
                Thing::Array { in_procedure }
            } else {
                Thing::ArrayOrCommand { in_procedure }
            },
            is_optional: self.in_a_choice(),
        })
    }

    /// Notes something that is missing. The end of the program says what is wrong with it.
    pub(super) fn note_missing(&mut self, missing: Missing) {
        self.made.missing.push(missing);
    }

    /// Reads the path of a `USEPATH`. Both versions keep it as text, and only check it where
    /// it is used.
    pub(super) fn path(&mut self) -> Result<(), Skip> {
        let before = self.made.missing.len();
        let result = self.expression();
        self.made.missing.truncate(before);
        result.map(|_| ())
    }

    /// Notes a type. Both versions refuse to make one twice.
    pub(super) fn define_type(&mut self, at: &Range<usize>) {
        let optional = self.in_a_choice();
        let name = self.text[at.clone()].to_owned();
        let before = self.made.types.insert(name, optional);
        if before.is_some_and(|before| !before && !optional) {
            self.invalid(at, "this type is already in use");
        }
    }

    /// Checks that a type is made before its use.
    pub(super) fn check_type(&mut self, at: Range<usize>, is_pointer: bool) {
        let name = &self.text[at.clone()];
        if !self.made.types.contains_key(name) {
            self.made.missing.push(Missing {
                name: name.to_owned(),
                at,
                thing: if is_pointer && self.made.in_newtype {
                    Thing::PointedTo
                } else {
                    Thing::Type
                },
                is_optional: self.in_a_choice(),
            });
        }
    }

    /// Reports the arrays and the types that were not made in time.
    pub(super) fn end_arrays_and_types(&mut self) {
        let mut unknown = HashSet::new();
        for missing in std::mem::take(&mut self.made.missing) {
            let Missing {
                name,
                at,
                thing,
                is_optional,
            } = missing;
            let (kind, message) = match thing {
                Thing::PointedTo if self.made.types.contains_key(&name) => continue,
                Thing::Type | Thing::PointedTo => self.missing_type(&name),
                Thing::Shared => {
                    let kind = if self.made.arrays_for(&name).is_empty() {
                        DiagnosticKind::Unknown
                    } else {
                        self.names.missing()
                    };
                    (kind, format!("there is no Dim {name}() before this"))
                }
                Thing::Array { in_procedure } | Thing::ArrayOrCommand { in_procedure } => {
                    let is_made = self.made.arrays.contains(&name);
                    if is_made && in_procedure {
                        let message = format!("this procedure needs SHARED {name}()");
                        (self.names.missing(), message)
                    } else if !is_made && matches!(thing, Thing::ArrayOrCommand { .. }) {
                        let message = format!("{name} is not an array or a command that we know");
                        (DiagnosticKind::Unknown, message)
                    } else {
                        let message = format!("there is no Dim {name}() before this");
                        (self.names.missing(), message)
                    }
                }
            };
            let kind = if is_optional {
                DiagnosticKind::Unknown
            } else {
                kind
            };
            // One report of each unknown name is enough.
            let is_new = kind != DiagnosticKind::Unknown || {
                let is_type = matches!(thing, Thing::Type | Thing::PointedTo);
                unknown.insert((name, is_type))
            };
            if is_new {
                self.report(kind, &at, message);
            }
        }
    }

    fn missing_type(&self, name: &str) -> (DiagnosticKind, String) {
        let made = self.made.types.get(name);
        // Even if a resident file has it, making it again is a mistake.
        let kind = if made.is_some_and(|optional| !optional) {
            DiagnosticKind::Invalid
        } else {
            DiagnosticKind::Unknown
        };
        let small = name.to_ascii_lowercase();
        let message = if made.is_none() && name.len() == 1 && self.made.types.contains_key(&small) {
            format!("there is no type .{name} here, only .{small}")
        } else {
            format!("there is no NEWTYPE .{name} before this")
        };
        (kind, message)
    }
}
