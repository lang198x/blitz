//! Building a syntax tree, as AmiBlitz 3 reads a program.
//!
//! The rules come from `compile_term` in AmiBlitz 3's compiler, and each was tried in
//! AmiBlitz 3.15.0. Blitz Basic 2.10 has nearly the same grammar. What it does differently
//! was tried in Blitz Basic 2.10, and stands beside each rule. The parser reads the parts
//! listed in the crate's documentation. It reports every other statement as unsupported, and
//! goes on after it.

use std::{error::Error, fmt, ops::Range};

use lang198x_syntax::{
    BuildError, Checkpoint, Diagnostic, DiagnosticKind, DiagnosticOutsideText, Parse, SyntaxKind,
    TextRange, TextSize, TreeBuilder,
};

use crate::{Profile, Token, Word, kinds, lex};

use arrays_and_types::Made;
use blocks::{Blocks, Choice};
use held::Holding;
use names::Names;

mod arrays_and_types;
mod assembly;
mod blocks;
mod command;
mod declaration;
mod expression;
mod held;
mod names;
mod numbers;
mod statement;
mod structure;
mod variable;

/// How deeply expressions can nest. The limit keeps the parser well inside a thread's
/// stack.
const MAX_DEPTH: usize = 128;

/// Reads a program into a syntax tree, with what is wrong and what is not supported.
///
/// The tree holds the whole text, whatever is in it. The profile chooses the rules:
/// AmiBlitz 3 and Blitz Basic 2.10 each refuse some programs that the other takes.
///
/// ```
/// use lang198x_blitz::{Profile, parse};
///
/// let found = parse("score.l = lives*100\n", Profile::AMIBLITZ_3_15_0)?;
/// assert!(found.diagnostics().is_empty());
/// # Ok::<(), lang198x_blitz::ParseError>(())
/// ```
///
/// # Errors
///
/// Returns an error if the text is 4 GiB or longer.
pub fn parse(text: &str, profile: Profile) -> Result<Parse, ParseError> {
    read(text, profile, lex(text, profile))
}

/// Reads a program that is split into tokens already.
pub(crate) fn read(text: &str, profile: Profile, tokens: Vec<Token>) -> Result<Parse, ParseError> {
    let mut parser = Parser {
        text,
        ignored: ignored(&tokens, !profile.is_blitz_basic_2()),
        names: Names::new(&tokens),
        made: Made::new(profile),
        holding: Holding::default(),
        last_name: String::new(),
        last_type: None,
        tokens,
        next: 0,
        tree: TreeBuilder::new(text),
        diagnostics: Vec::new(),
        depth: 0,
        constants: Constants::NotNeeded,
        blocks: Blocks::default(),
        choices: Vec::new(),
        uneven_choice: false,
        profile,
    };
    parser.tree.start_node(kinds::SOURCE_FILE);
    parser.statements();
    parser.end_blocks();
    parser.end_names();
    parser.end_arrays_and_types();
    parser.end_misfits();
    parser.spaces();
    parser.tree.finish_node();
    let tree = parser.tree.finish().map_err(ParseError::Build)?;
    // The checks at the end of the program report places before it.
    parser.diagnostics.sort_by_key(|one| one.range().start());
    Parse::new(tree, parser.diagnostics).map_err(ParseError::Diagnostic)
}

/// Why a program could not become a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseError {
    /// The tree could not be built.
    Build(BuildError),
    /// A diagnostic did not fit the text.
    Diagnostic(DiagnosticOutsideText),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Build(error) => error.fmt(f),
            Self::Diagnostic(error) => error.fmt(f),
        }
    }
}

impl Error for ParseError {}

/// Something did not fit, and has a diagnostic. The rest of the statement is skipped.
#[derive(Debug, Clone, Copy)]
struct Skip;

/// What a value holds, as far as the parser can tell from the program's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    /// A number, which could be a whole one.
    Number,
    /// A number of type `.f` or `.d`. An operator that works on bits does not take one.
    Fraction,
    /// A number of type `.l` in Blitz Basic 2, which can be given a string's address.
    Long,
    /// Whether two values compare as they should.
    Truth,
    Text,
    /// A number, unless a file that includes this one gives the variable another type.
    Assumed,
    /// All of a `NEWTYPE`, and not one of its items.
    Record,
    /// Anything. Nothing is checked.
    Unknown,
}

impl Type {
    /// What a sum of this and another number is.
    const fn with(self, other: Self) -> Self {
        match (self, other) {
            (Self::Fraction, _) | (_, Self::Fraction) => Self::Fraction,
            _ => Self::Number,
        }
    }

    const fn is_number(self) -> bool {
        matches!(
            self,
            Self::Number | Self::Fraction | Self::Long | Self::Truth
        )
    }
}

/// Which values an expression can have in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Constants {
    /// Any value that the program can work out.
    NotNeeded,
    /// Only what the compiler can work out: whole numbers and constants.
    Needed,
    /// What the assembler can work out for an operand. A name is a label or a constant.
    Assembly,
    /// The same for `Dc`, with whether its numbers can have a point.
    Data { has_point: bool },
}

struct Parser<'t> {
    text: &'t str,
    profile: Profile,
    tokens: Vec<Token>,
    /// For each token, whether it means nothing to the statement around it.
    ignored: Vec<bool>,
    /// The next token to go into the tree.
    next: usize,
    tree: TreeBuilder<'t>,
    diagnostics: Vec<Diagnostic>,
    depth: usize,
    /// Which values can be used here.
    constants: Constants,
    names: Names,
    made: Made,
    holding: Holding,
    /// The last name that was read with its type, with its `*` and without its type.
    last_name: String,
    /// The type that the program gave with it.
    last_type: Option<String>,
    blocks: Blocks,
    /// Each `CNIF` that is open.
    choices: Vec<Choice>,
    /// Whether the parts of a `CNIF` left different blocks open.
    uneven_choice: bool,
}

impl<'t> Parser<'t> {
    /// The place of the token that is `skip` after the next one, without those that mean
    /// nothing.
    fn ahead(&self, skip: usize) -> usize {
        let mut places = (self.next..self.tokens.len()).filter(|&at| !self.ignored[at]);
        places.nth(skip).unwrap_or(self.tokens.len())
    }

    /// The kind of the token that is `skip` after the next one, or `None` after the end.
    fn peek(&self, skip: usize) -> Option<SyntaxKind> {
        self.tokens.get(self.ahead(skip)).map(Token::kind)
    }

    /// The text of the token that is `skip` after the next one. A word that Blitz knows is
    /// spelled as Blitz spells it.
    fn peek_text(&self, skip: usize) -> &'t str {
        let token = self.tokens.get(self.ahead(skip));
        token.map_or("", |token| self.spelled(token))
    }

    fn spelled(&self, token: &Token) -> &'t str {
        match token.word().map(Word::name) {
            Some("Runerrson") => "RunErrsOn",
            Some("Runerrsoff") => "RunErrsOff",
            Some(name) => name,
            None => &self.text[token.range()],
        }
    }

    const fn is_blitz_basic_2(&self) -> bool {
        self.profile.is_blitz_basic_2()
    }

    /// Refuses the next token if the program is for Blitz Basic 2.
    fn not_in_blitz_basic_2(&mut self, message: &str) -> Result<(), Skip> {
        if self.is_blitz_basic_2() {
            return Err(self.unexpected(message));
        }
        Ok(())
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.peek(0) == Some(kind)
    }

    /// Whether a certain word or operator is `skip` after the next token.
    fn is(&self, skip: usize, kind: SyntaxKind, text: &str) -> bool {
        self.peek(skip) == Some(kind) && self.peek_text(skip) == text
    }

    fn at_word(&self, word: &str) -> bool {
        self.is(0, kinds::WORD, word)
    }

    fn at_operator(&self, operator: &str) -> bool {
        self.is(0, kinds::OPERATOR, operator)
    }

    /// Whether the next token is `kind`, and touches the token before it.
    fn touches(&self, kind: SyntaxKind) -> bool {
        let next = self.tokens.get(self.next);
        next.is_some_and(|token| token.kind() == kind)
    }

    /// Where the next token is. At the end, where the text ends.
    fn here(&self) -> Range<usize> {
        let end = self.text.len();
        let token = self.tokens.get(self.ahead(0));
        token.map_or(end..end, Token::range)
    }

    fn one(&mut self) {
        if let Some(token) = self.tokens.get(self.next) {
            self.tree.token(token.kind(), size(token.range().len()));
            self.next += 1;
        }
    }

    fn spaces(&mut self) {
        for _ in self.next..self.ahead(0) {
            self.one();
        }
    }

    /// Puts the next token in the tree.
    fn bump(&mut self) {
        self.spaces();
        self.one();
    }

    /// Takes the next token if it is of this kind.
    fn eat(&mut self, kind: SyntaxKind) -> bool {
        let found = self.at(kind);
        if found {
            self.bump();
        }
        found
    }

    fn expect(&mut self, kind: SyntaxKind, message: &str) -> Result<(), Skip> {
        if self.eat(kind) {
            Ok(())
        } else {
            Err(self.unexpected(message))
        }
    }

    fn start(&mut self, kind: SyntaxKind) {
        self.spaces();
        self.tree.start_node(kind);
    }

    fn checkpoint(&mut self) -> Checkpoint {
        self.spaces();
        self.tree.checkpoint()
    }

    /// Puts what `inside` reads in a node.
    fn node<T>(&mut self, kind: SyntaxKind, inside: impl FnOnce(&mut Self) -> T) -> T {
        self.start(kind);
        let result = inside(self);
        self.tree.finish_node();
        result
    }

    /// Puts everything since `start`, and what `inside` reads, in a node.
    fn node_at<T>(
        &mut self,
        start: Checkpoint,
        kind: SyntaxKind,
        inside: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.tree.start_node_at(start, kind);
        let result = inside(self);
        self.tree.finish_node();
        result
    }

    /// Runs `inside` one level deeper, unless that is too deep.
    fn deeper<T>(&mut self, inside: impl FnOnce(&mut Self) -> Result<T, Skip>) -> Result<T, Skip> {
        if self.depth == MAX_DEPTH {
            let here = self.here();
            self.report(
                DiagnosticKind::Unsupported,
                &here,
                "this is nested too deeply",
            );
            return Err(Skip);
        }
        self.depth += 1;
        let result = inside(self);
        self.depth -= 1;
        result
    }

    fn report(&mut self, kind: DiagnosticKind, at: &Range<usize>, message: impl Into<String>) {
        let start = size(at.start);
        let range = TextRange::new(start, size(at.end)).unwrap_or(TextRange::empty(start));
        self.diagnostics.push(Diagnostic::new(kind, range, message));
    }

    /// Reports that AmiBlitz 3 refuses what is at `at`.
    fn invalid(&mut self, at: &Range<usize>, message: &str) {
        self.report(DiagnosticKind::Invalid, at, message);
    }

    /// Reports that the next token does not fit.
    fn unexpected(&mut self, message: &str) -> Skip {
        let here = self.here();
        self.invalid(&here, message);
        Skip
    }
}

/// Finds the tokens that mean nothing to a statement: spaces, comments, and what `@@`
/// leaves out. That is the rest of its line, and any lines after it that hold only a
/// comment. Blitz Basic 2 cannot join lines, so `can_join` is false for it.
pub(crate) fn ignored(tokens: &[Token], can_join: bool) -> Vec<bool> {
    let mut joined = false;
    let mut result: Vec<bool> = Vec::with_capacity(tokens.len());
    let mut after_a_join = false;
    for (at, token) in tokens.iter().enumerate() {
        let kind = token.kind();
        let is_space = matches!(kind, SyntaxKind::WHITESPACE | SyntaxKind::COMMENT);
        joined |= can_join && kind == kinds::CONTINUATION;
        if kind == SyntaxKind::NEWLINE {
            let had_a_comment = at
                .checked_sub(1)
                .is_some_and(|last| tokens[last].kind() == SyntaxKind::COMMENT);
            after_a_join = joined || after_a_join && had_a_comment;
            result.push(after_a_join);
            joined = false;
            continue;
        }
        after_a_join &= is_space;
        result.push(joined || is_space);
    }
    result
}

/// A length or a place. One that does not fit makes the builder refuse the text.
fn size(length: usize) -> TextSize {
    TextSize::new(u32::try_from(length).unwrap_or(u32::MAX))
}
