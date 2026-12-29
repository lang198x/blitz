//! The Blitz Basic family for Lang198x.
//!
//! [`lex`] splits a program into words as AmiBlitz 3 or Blitz Basic 2.10 does, without
//! losing any of its text. [`Profile::word`] says whether that version knows a word.
//!
//! ```
//! use lang198x_blitz::{Profile, kinds, lex};
//!
//! let profile = Profile::AMIBLITZ_3_15_0;
//! let tokens = lex("NPrint total.w ; the score\n", profile);
//! assert_eq!(tokens[0].kind(), kinds::WORD);
//! assert_eq!(tokens[2].kind(), kinds::IDENT);
//!
//! // Capital letters matter in AmiBlitz 3: `nprint` is a name, and not a command.
//! assert!(profile.word("NPrint").is_some());
//! assert!(profile.word("nprint").is_none());
//! assert!(Profile::BLITZ_BASIC_2_10.word("nprint").is_some());
//! ```
//!
//! [`parse`] builds a syntax tree, and says what is wrong and what is not read yet. For both
//! versions it reads expressions, assignments, variables, constants, `DEFTYPE`, `Dim`, `NEWTYPE`,
//! blocks, labels, jumps, procedures, macros, conditional compiling, commands, functions and
//! 68000 assembly.
//! [`ast`] has a typed view of each. Blocks can overlap in Blitz, so the tree has no node for a whole block:
//! each `If`, `Next` or `End Select` is a statement of its own.
//!
//! [`Profile::command`] says what a command takes and gives. [`value_at`] says which command
//! and which value a place in the text is in, for an editor's hints.
//!
//! [`SavedProgram`] reads a program that Blitz Basic 2 saved with a number for each command,
//! and says where each place in its listing is in the file.
//!
//! Any other source arrives as text. Blitz reads bytes, so decode a file with
//! [`lang198x_syntax::decode`] and [`Latin1`](lang198x_syntax::CharSet::Latin1) first.

pub mod ast;
mod commands;
mod instructions;
pub mod kinds;
mod lexer;
mod parser;
mod profile;
mod saved;
mod value_at;
mod words;

pub use commands::{Command, Form, Value, ValueType};
pub use lexer::{Token, lex};
pub use parser::{ParseError, parse};
pub use profile::Profile;
pub use saved::SavedProgram;
pub use value_at::{ValueAt, value_at};
pub use words::Word;
