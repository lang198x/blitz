//! Programs as Blitz Basic 2 saves them, with a number in place of each command.

use std::ops::Range;

use format198x_commodore_amiga_blitz::{LineEnd, Program, TokenKind, Version};
use lang198x_syntax::{Parse, TextSize};

use crate::words::{Word, blitz_basic};
use crate::{ParseError, Profile, Token, lexer, parser};

/// A program that Blitz Basic 2 saved, listed as version 2.10 shows it.
///
/// The file says which words are commands, and the program is read that way. So a name such
/// as `date$` stays a name, though typing it in version 2.10 gives a command. We tried this
/// in version 2.10, and its compiler does the same.
///
/// A command that version 2.10 has no name for is listed as its number, such as `?$9B01?`,
/// and [`parse`](Self::parse) reports it as unknown.
///
/// A file without any commands is plain text. Its words are found as the editor finds them.
///
/// ```
/// use lang198x_blitz::SavedProgram;
///
/// let program = SavedProgram::new(b"date$=\"x\"\0\x80\x0B a=1 \x80\x21 \x80\x02 1\0");
/// assert_eq!(program.text(), "date$=\"x\"\nIf a=1 Then End 1\n");
///
/// let found = program.parse()?;
/// let [problem] = found.diagnostics() else { panic!() };
/// // The `1` that `End` cannot have is byte 23 of the file.
/// assert_eq!(program.file_offset(problem.range().start()), Some(23));
/// # Ok::<(), lang198x_blitz::ParseError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedProgram {
    text: String,
    pieces: Vec<Piece>,
    /// The words that the file holds, or `None` for plain text.
    words: Option<Vec<(Range<usize>, Word)>>,
    /// How long the file is.
    length: usize,
}

/// Part of the listing, and where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    text: usize,
    file: usize,
    /// Whether the listing has the same bytes as the file.
    is_same: bool,
}

impl SavedProgram {
    /// Lists the program in `bytes`, a whole file.
    ///
    /// The file has no mark to say what it is, so any bytes make a program.
    #[must_use]
    pub fn new(bytes: &[u8]) -> Self {
        let mut text = String::new();
        let mut pieces = Vec::new();
        let mut words = Vec::new();
        for line in Program::new(bytes).lines() {
            let listing = line.list(Version::BlitzBasic2_10);
            for (token, piece) in line.tokens().zip(listing.pieces()) {
                let start = text.len();
                pieces.push(Piece {
                    text: start,
                    file: token.offset(),
                    is_same: token.kind() == TokenKind::Text,
                });
                text.extend(piece.text().iter().map(|&byte| char::from(byte)));
                if let TokenKind::Command(number) = token.kind()
                    && let Some(word) = blitz_basic::numbered(number)
                {
                    words.push((start..text.len(), word));
                }
            }
            if line.end() != LineEnd::EndOfFile {
                pieces.push(Piece {
                    text: text.len(),
                    file: line.offset() + line.bytes().len(),
                    is_same: false,
                });
                text.push('\n');
            }
        }
        Self {
            text,
            pieces,
            words: (!bytes.is_ascii()).then_some(words),
            length: bytes.len(),
        }
    }

    /// The listing. Each line ends with a newline.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The listing's tokens, with the words that the file holds.
    #[must_use]
    pub fn tokens(&self) -> Vec<Token> {
        let words = self.words.clone();
        let words = words.unwrap_or_else(|| blitz_basic::places(&self.text));
        lexer::split(&self.text, Profile::BLITZ_BASIC_2_10, words)
    }

    /// Reads the program into a syntax tree of its listing, as [`parse`](crate::parse) does.
    ///
    /// # Errors
    ///
    /// Returns an error if the listing is 4 GiB or longer.
    pub fn parse(&self) -> Result<Parse, ParseError> {
        parser::read(&self.text, Profile::BLITZ_BASIC_2_10, self.tokens())
    }

    /// Where a place in the listing is in the file, in bytes from the start.
    ///
    /// A place inside a command's name gives the command's first byte. It is `None` after
    /// the end of the listing.
    #[must_use]
    pub fn file_offset(&self, at: TextSize) -> Option<usize> {
        let at = usize::try_from(at.get()).ok()?;
        if at >= self.text.len() {
            return (at == self.text.len()).then_some(self.length);
        }
        let next = self.pieces.partition_point(|piece| piece.text <= at);
        let piece = self.pieces.get(next.checked_sub(1)?)?;
        let into = if piece.is_same { at - piece.text } else { 0 };
        Some(piece.file + into)
    }
}
