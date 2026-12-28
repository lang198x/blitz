//! The kinds of tokens in a Blitz program.
//!
//! Whitespace, newlines and comments use the kinds that every Lang198x language
//! shares, from [`SyntaxKind`]. Everything else is numbered here.

use lang198x_syntax::SyntaxKind;

const fn kind(offset: u16) -> SyntaxKind {
    match SyntaxKind::language(SyntaxKind::FIRST_LANGUAGE + offset) {
        Some(kind) => kind,
        None => panic!("language kinds start at SyntaxKind::FIRST_LANGUAGE"),
    }
}

/// Declares each kind as a constant, numbered in order, and the table of their names,
/// so that a kind and its name cannot drift apart.
macro_rules! kinds {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        kinds!(@number 0u16; $($(#[$doc])* $name,)*);

        const NAMES: &[&str] = &[$(stringify!($name),)*];
    };
    (@number $n:expr; $(#[$doc:meta])* $name:ident, $($rest:tt)*) => {
        $(#[$doc])*
        pub const $name: SyntaxKind = kind($n);
        kinds!(@number $n + 1; $($rest)*);
    };
    (@number $n:expr;) => {};
}

kinds! {
    /// A word that this version of Blitz knows, such as `NPrint`, `AND` or `MOVE`.
    WORD,
    /// A name that the program chose, with the `$` of a string, such as `name$`.
    IDENT,
    /// A whole number, such as `42`, `$2A` or `%101010`.
    INTEGER,
    /// A number with a decimal point or an exponent.
    DECIMAL,
    /// A string with its quotes.
    STRING,
    /// A string that its line ends before its closing quote.
    UNTERMINATED_STRING,
    /// An operator made of symbols, such as `+`, `<>` or `<<`.
    OPERATOR,
    /// `` ` `` and what follows it, which stands for a value given to a macro.
    MACRO_PARAMETER,
    /// `:`, between statements, or after a label.
    COLON,
    /// `,`
    COMMA,
    /// `.`, before a type or a label.
    DOT,
    /// `#`, before a constant or a value in assembly.
    HASH,
    /// `$`, where no digits or name go with it.
    DOLLAR,
    /// `!`, before the name of a macro.
    BANG,
    /// `@`, before a variable or a character.
    AT,
    /// `?`, before a label whose address is wanted.
    QUESTION,
    /// `'`, before a label that belongs to the last full one.
    APOSTROPHE,
    /// `\`, before an item of a `NEWTYPE`.
    BACKSLASH,
    /// `(`
    L_PAREN,
    /// `)`
    R_PAREN,
    /// `[`
    L_BRACK,
    /// `]`
    R_BRACK,
    /// `{`
    L_BRACE,
    /// `}`
    R_BRACE,
    /// A character that has none of these meanings.
    UNKNOWN,
}

/// Returns the name of a kind, such as `"WORD"`, or `None` for a number that is not a
/// Blitz kind.
#[must_use]
pub fn name(kind: SyntaxKind) -> Option<&'static str> {
    if let Some(name) = kind.shared_name() {
        return Some(name);
    }
    let index = kind.get().checked_sub(SyntaxKind::FIRST_LANGUAGE)?;
    NAMES.get(usize::from(index)).copied()
}
