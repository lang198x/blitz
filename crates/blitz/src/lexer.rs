//! Splitting a program into words, as AmiBlitz 3 and Blitz Basic 2 do.
//!
//! Source: `preproc_Tokenize` in AmiBlitz 3's `preprocessor.include.ab3` for words,
//! strings and comments, and `getelement2` in its compiler for numbers. The words of
//! Blitz Basic 2 follow its own editor instead: see [`blitz_basic`].

use std::{iter::Peekable, ops::Range, vec::IntoIter};

use lang198x_syntax::SyntaxKind;

use crate::words::blitz_basic;
use crate::{Profile, Word, instructions, kinds};

/// A piece of a program: what it is, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    kind: SyntaxKind,
    range: Range<usize>,
    word: Option<Word>,
}

impl Token {
    /// What the token is: one of [`kinds`], or a kind that every language shares.
    #[must_use]
    pub const fn kind(&self) -> SyntaxKind {
        self.kind
    }

    /// Where the token is, in bytes from the start of the text.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// The word that Blitz knows, for a [`WORD`](kinds::WORD).
    #[must_use]
    pub const fn word(&self) -> Option<Word> {
        self.word
    }
}

/// Splits a program into tokens.
///
/// The tokens cover the whole text in order, so joining them gives it back exactly. No
/// text is refused: a character without a meaning becomes an
/// [`UNKNOWN`](kinds::UNKNOWN) token.
#[must_use]
pub fn lex(text: &str, profile: Profile) -> Vec<Token> {
    let places = if profile.is_blitz_basic_2() {
        blitz_basic::places(text)
    } else {
        Vec::new()
    };
    split(text, profile, places)
}

/// Splits a program whose words are known already. AmiBlitz 3 finds its own.
pub(crate) fn split(text: &str, profile: Profile, places: Vec<(Range<usize>, Word)>) -> Vec<Token> {
    let mut lexer = Lexer {
        text,
        profile,
        at: 0,
        after_a_comment: false,
        places: places.into_iter().peekable(),
    };
    let mut tokens = Vec::new();
    while lexer.at < text.len() {
        let start = lexer.at;
        let is_size = lexer.peek(0).is_ascii_alphabetic() && comes_before_a_size(&tokens);
        let (kind, word) = if is_size {
            (lexer.take(1, kinds::IDENT), None)
        } else {
            lexer.next()
        };
        tokens.push(Token {
            kind,
            range: start..lexer.at,
            word,
        });
    }
    tokens
}

/// Whether the next letter is the size of an instruction. Blitz reads only one letter there,
/// so `MOVE.ld0,a1` is `MOVE.l d0,a1`.
fn comes_before_a_size(tokens: &[Token]) -> bool {
    let mut before = tokens.iter().rev();
    if before.next().map(Token::kind) != Some(kinds::DOT) {
        return false;
    }
    let word = before.find(|token| token.kind() != SyntaxKind::WHITESPACE);
    word.and_then(Token::word)
        .is_some_and(|word| instructions::takes_a_size(word.name()))
}

struct Lexer<'t> {
    text: &'t str,
    profile: Profile,
    at: usize,
    /// Whether this line has had a `;`. Blitz looks for no words after one, even where
    /// `:@` ends the comment.
    after_a_comment: bool,
    /// The words that Blitz Basic 2's editor finds or that its file holds, and where. Empty
    /// for AmiBlitz 3.
    places: Peekable<IntoIter<(Range<usize>, Word)>>,
}

impl<'t> Lexer<'t> {
    fn rest(&self) -> &'t str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// The byte that is `ahead` of this one, or 0 after the end.
    fn peek(&self, ahead: usize) -> u8 {
        let bytes = self.text.as_bytes();
        bytes.get(self.at + ahead).copied().unwrap_or(0)
    }

    /// Moves past every byte that `keep` accepts.
    fn skip_while(&mut self, keep: impl Fn(u8) -> bool) {
        let bytes = self.rest().bytes();
        self.at += bytes.take_while(|&byte| keep(byte)).count();
    }

    fn next(&mut self) -> (SyntaxKind, Option<Word>) {
        let first = self.peek(0);
        if first.is_ascii_alphabetic() || first == b'_' {
            return self.name();
        }
        let kind = match first {
            b'\n' => {
                self.after_a_comment = false;
                self.take(1, SyntaxKind::NEWLINE)
            }
            b'\r' if self.peek(1) == b'\n' => {
                self.after_a_comment = false;
                self.take(2, SyntaxKind::NEWLINE)
            }
            b';' => {
                self.after_a_comment = true;
                let rest = self.rest();
                let line = rest.find('\n').unwrap_or(rest.len());
                // In AmiBlitz 3 `:@` ends a comment too, so that older versions skip what
                // follows it.
                let early = rest[..line].find(":@");
                let early = early.filter(|_| !self.profile.is_blitz_basic_2());
                self.at += early.unwrap_or(line);
                // The `\r` of a line ending belongs to the newline.
                if self.peek(0) == b'\n' && self.text.as_bytes()[self.at - 1] == b'\r' {
                    self.at -= 1;
                }
                SyntaxKind::COMMENT
            }
            b'"' => self.string(),
            b'0'..=b'9' => self.decimal(),
            b'.' if self.peek(1).is_ascii_digit() && !self.follows_a_name() => self.decimal(),
            b'$' if self.peek(1).is_ascii_hexdigit() && !self.is_a_place(self.at + 1) => {
                self.at += 1;
                self.skip_while(|byte| byte.is_ascii_hexdigit());
                kinds::INTEGER
            }
            b'%' if matches!(self.peek(1), b'0' | b'1') => {
                self.at += 1;
                self.skip_while(|byte| matches!(byte, b'0' | b'1'));
                kinds::INTEGER
            }
            b'`' if (self.peek(1).is_ascii_alphanumeric() || self.peek(1) == b'@')
                && !self.is_a_place(self.at + 1) =>
            {
                self.take(2, kinds::MACRO_PARAMETER)
            }
            b' ' => self.space(),
            byte if is_dropped(byte) => self.space(),
            _ => self.symbol(),
        };
        (kind, None)
    }

    fn take(&mut self, length: usize, kind: SyntaxKind) -> SyntaxKind {
        self.at += length;
        kind
    }

    fn space(&mut self) -> SyntaxKind {
        while self.peek(0) == b' ' || is_dropped(self.peek(0)) {
            if self.rest().starts_with("\r\n") {
                break;
            }
            self.at += 1;
        }
        SyntaxKind::WHITESPACE
    }

    fn symbol(&mut self) -> SyntaxKind {
        const PAIRS: [&str; 8] = ["<<", ">>", "<>", "><", "<=", "=<", ">=", "=>"];
        if PAIRS.iter().any(|pair| self.rest().starts_with(pair)) {
            return self.take(2, kinds::OPERATOR);
        }
        if self.rest().starts_with("@@") {
            return self.take(2, kinds::CONTINUATION);
        }
        let Some(first) = self.rest().chars().next() else {
            return kinds::UNKNOWN;
        };
        let kind = match first {
            '+' | '-' | '*' | '/' | '^' | '&' | '|' | '=' | '<' | '>' => kinds::OPERATOR,
            ':' => kinds::COLON,
            ',' => kinds::COMMA,
            '.' => kinds::DOT,
            '#' => kinds::HASH,
            '$' => kinds::DOLLAR,
            '!' => kinds::BANG,
            '@' => kinds::AT,
            '?' => kinds::QUESTION,
            '\'' => kinds::APOSTROPHE,
            '\\' => kinds::BACKSLASH,
            '(' => kinds::L_PAREN,
            ')' => kinds::R_PAREN,
            '[' => kinds::L_BRACK,
            ']' => kinds::R_BRACK,
            '{' => kinds::L_BRACE,
            '}' => kinds::R_BRACE,
            _ => kinds::UNKNOWN,
        };
        self.take(first.len_utf8(), kind)
    }

    /// A string ends at its next quote, or with its line.
    fn string(&mut self) -> SyntaxKind {
        self.at += 1;
        self.skip_while(|byte| !matches!(byte, b'"' | b'\n'));
        if self.peek(0) == b'"' {
            return self.take(1, kinds::STRING);
        }
        if self.peek(0) == b'\n' && self.text.as_bytes()[self.at - 1] == b'\r' {
            self.at -= 1;
        }
        kinds::UNTERMINATED_STRING
    }

    /// A number in tens. Its point is part of it unless a name follows, because `4.l`
    /// is a number and a size.
    fn decimal(&mut self) -> SyntaxKind {
        let mut kind = kinds::INTEGER;
        self.skip_while(|byte| byte.is_ascii_digit());
        let after = self.peek(1);
        if self.peek(0) == b'.' && !(after.is_ascii_alphabetic() || matches!(after, b'_' | b'.')) {
            self.at += 1;
            self.skip_while(|byte| byte.is_ascii_digit());
            kind = kinds::DECIMAL;
        }
        let sign = usize::from(matches!(self.peek(1), b'+' | b'-'));
        if matches!(self.peek(0), b'e' | b'E') && self.peek(1 + sign).is_ascii_digit() {
            self.at += 1 + sign;
            self.skip_while(|byte| byte.is_ascii_digit());
            kind = kinds::DECIMAL;
        }
        kind
    }

    /// Whether a name, a macro's value or a closing bracket ends just before this.
    fn follows_a_name(&self) -> bool {
        self.before()
            .is_some_and(|byte| is_name(byte) || matches!(byte, b'$' | b'@' | b')' | b'}' | b']'))
    }

    fn before(&self) -> Option<u8> {
        let at = self.at.checked_sub(1)?;
        self.text.as_bytes().get(at).copied()
    }

    /// A word that Blitz knows, or a name that the program chose.
    ///
    /// Blitz looks a word up each time it could end. `#` and `$` can end one, and can be
    /// part of one, as in `Left$`. A `$` is tried as part of the word first.
    fn name(&mut self) -> (SyntaxKind, Option<Word>) {
        if self.profile.is_blitz_basic_2() {
            return self.name_or_place();
        }
        if self.peek(0) != b'_' && !self.after_a_comment && self.can_start_a_word() {
            let mut length = 0;
            loop {
                length += self.rest()[length..]
                    .bytes()
                    .take_while(|&byte| is_name(byte))
                    .count();
                let next = self.peek(length);
                let with_dollar = if next == b'$' { length + 1 } else { length };
                for end in [with_dollar, length] {
                    if let Some(word) = self.profile.word(&self.rest()[..end]) {
                        self.at += end;
                        return (kinds::WORD, Some(word));
                    }
                }
                if !matches!(next, b'#' | b'$') {
                    break;
                }
                length += 1;
            }
        }
        self.skip_while(is_name);
        if self.peek(0) == b'$' {
            self.at += 1;
        }
        (kinds::IDENT, None)
    }

    /// Whether Blitz Basic 2's editor finds a word at `start`, which is not behind us.
    fn is_a_place(&mut self, start: usize) -> bool {
        // A place can be inside a string or a comment, which this has passed.
        while self.places.next_if(|(at, _)| at.start < self.at).is_some() {}
        self.places.peek().is_some_and(|(at, _)| at.start == start)
    }

    /// A word where Blitz Basic 2's editor finds one, or a name that ends before the next.
    fn name_or_place(&mut self) -> (SyntaxKind, Option<Word>) {
        if self.is_a_place(self.at)
            && let Some((range, word)) = self.places.next()
        {
            self.at = range.end;
            return (kinds::WORD, Some(word));
        }
        let next = self.places.peek().map_or(usize::MAX, |(at, _)| at.start);
        let room = next - self.at;
        let length = self.rest().bytes().take(room);
        self.at += length.take_while(|&byte| is_name(byte)).count();
        if self.at < next && self.peek(0) == b'$' {
            self.at += 1;
        }
        (kinds::IDENT, None)
    }

    /// Whether AmiBlitz 3 would look for one of its words here. It does not after a digit, a
    /// name, or a symbol that says that a name comes next.
    fn can_start_a_word(&self) -> bool {
        self.before().is_none_or(|byte| {
            !(is_name(byte) || matches!(byte, b'#' | b'$' | b'\'' | b'.' | b'@' | b'\\'))
        })
    }
}

const fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether Blitz leaves a character out of a program. A tab becomes a space.
const fn is_dropped(byte: u8) -> bool {
    byte.is_ascii_control() && !matches!(byte, 0 | b'\n')
}
